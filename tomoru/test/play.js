// 実際のブラウザで遊んで確かめる。4つの部分を同時に動かす。node test/play.js [画像の保存先]
const { chromium } = require("playwright"), path = require("path"), assert = require("assert");
const shots = process.argv[2], url = "file://" + path.join(__dirname, "../dist/トモル.html");
const shot = (p, n) => shots && p.screenshot({ path: `${shots}/${n}.png` });
async function run1(part) {
  const br = await chromium.launch(), errs = [];
  const p = await br.newPage({ viewport: { width: 1280, height: 720 } });
  p.on("pageerror", e => errs.push(e.message)); p.on("console", m => m.type() === "error" && errs.push(m.text()));
  await p.goto(url); await p.waitForTimeout(300); await shot(p, "1-idle");
  if (errs.length) throw Error(errs.join());
  const idle = () => p.waitForFunction(() => G.phase === "idle" && performance.now() > G.readyAt);
  const ready = i => p.waitForFunction(i => canStop(i), i);
  const game = async () => { await idle(); await p.keyboard.press("Space"); for (let i = 0; i < 3; i++) { await ready(i); await p.keyboard.press("Space"); } await idle(); };
  const force = (small, hit) => p.evaluate(([s, h]) => { Core._d ??= Core.draw; Core.draw = () => ({ small: s, hit: h }); }, [small, hit]);
  const get = f => p.evaluate(f);

  let m; await p.evaluate(() => { opt.assist = true; });
  if (part === "役") {
  await force(3, null); m = await get(() => run.medals); await game(); assert.equal(await get(() => run.medals), m + 3, "ブドウの払い出し");
  await force(2, null); m = await get(() => run.medals); await game(); assert.equal(await get(() => run.replay), true); await force(null, null); await game(); assert.equal(await get(() => run.medals), m - 3, "リプレイの次は無料");
  // マウスで、右から止める
  await force(4, null); m = await get(() => run.medals); await idle(); await p.click("#lever"); for (const i of [2, 1, 0]) { await ready(i); await p.evaluate(i => { const sv = Core.solver({ 4: 1 }), a = Array.from({ length: 20 }, (_, x) => sv.best(G.p, i, x).v), m = Math.max(...a); reels[i].x = a.indexOf(m) + 0.5; $("s" + i).dispatchEvent(new PointerEvent("pointerdown")); }, i); } await idle(); assert.equal(await get(() => run.medals), m + 9, "レモンの払い出し");
  await p.keyboard.press("Space"); await ready(0); await p.keyboard.press("Space"); await p.waitForTimeout(80); await shot(p, "1-spin");
  }
  if (part === "リーチ") {
    await p.evaluate(() => { Math.random = () => 0.95; }); await force(null, 0); await idle(); await p.keyboard.press("Space");
    for (const i of [0, 1]) { await ready(i); await p.evaluate(i => { const sv = Core.solver({ 0: 1 }, true), a = Array.from({ length: 20 }, (_, x) => sv.best(G.p, i, x).v), m = Math.max(...a); reels[i].x = a.indexOf(m) + 0.5; stop(i); }, i); }
    assert(await get(() => G.reach.length > 0), "リーチになる"); await p.waitForTimeout(250); await shot(p, "1-reach");
    // 最後は7が届かない所で止める → はずれ。ランプは次のレバーでつく
    await ready(2); await p.evaluate(() => { const sv = Core.solver({ 0: 1 }, true); for (let x = 0; x < 20; x++) { const q = G.p.slice(); q[2] = Core.mod(x - sv.best(G.p, 2, x).slip); if (!Core.wins(q).length) { reels[2].x = x + 0.5; break; } } stop(2); });
    await idle(); assert.equal(await get(() => run.lamp), 0); assert.equal(await get(() => run.st.carry), 0);
    await force(null, null); await p.keyboard.press("Space"); await p.waitForFunction(() => run.lamp > 0, null, { timeout: 3000 });
  }
  // 当たり → ランプ → アシストでそろう → 消化 → 終了
  for (const [sym, games, name] of [[0, 18, "7"], [1, 7, "BAR"]].filter(x => x[2] === part)) {
    await p.evaluate(() => { Math._r ??= Math.random; Math.random = () => 0.8; });
    await force(null, sym); await game();
    if (!await get(() => run.st.bonus)) {
      assert.equal(await get(() => run.lamp), 1); await p.waitForTimeout(700); await shot(p, `2-lamp-${name}`);
      await force(null, null); await game();
    }
    assert.equal(await get(() => run.st.bonus.sym), sym, "アシストでそろう"); await p.waitForTimeout(300); await shot(p, `3-bonus-${name}`);
    await p.evaluate(() => { Core.draw = Core._d; Math.random = Math._r; });
    await p.evaluate(() => { opt.speed = "3"; }); m = await get(() => run.medals); for (let i = 0; i < games; i++) { assert(await get(() => !!run.st.bonus)); await game(); }
    await p.evaluate(() => { opt.speed = "1"; });
    assert.equal(await get(() => run.medals), m + games * 12); assert.equal(await get(() => run.st.bonus), null); assert.equal(await get(() => run.lamp), 0);
  }
  if (part === "画面") {
  await force(3, null); await game();
  // 保存と再開
  const a = await get(() => JSON.stringify(run)); await p.reload(); await p.waitForTimeout(300); assert.equal(await get(() => JSON.stringify(run)), a, "続きから");
  // メダル切れ
  await p.evaluate(() => { run.medals = 2; run.replay = false; }); await p.keyboard.press("Space"); await p.click("#bPick"); assert.equal(await get(() => run.medals), 152);
  // オートは、あかりがつくと止まる
  await p.keyboard.press("a"); await p.waitForFunction(() => run.total > 4 && G.auto, null, { timeout: 60000 }); await p.evaluate(() => { Math.random = () => 0.1; Core.draw = (d => (...x) => ({ small: null, hit: x[1].carry === null ? 0 : null }))(); });
  await p.waitForFunction(() => run.lamp > 0 && !G.auto, null, { timeout: 15000 });
  while (await get(() => G.phase === "spin")) { await p.keyboard.press("Space"); await p.waitForTimeout(100); }   // オートが止まったので残りは手で
  await idle(); await p.click("#bHelp"); await shot(p, "4-help"); await p.keyboard.press("Escape"); await p.click("#bSet"); await shot(p, "5-settings"); await p.click("#bNew"); assert.equal(await get(() => run.total), 0);
  for (const [w, h] of [[1366, 620], [720, 800], [390, 844], [1920, 1080]]) { await p.setViewportSize({ width: w, height: h }); await p.waitForTimeout(200); assert(await get(() => document.documentElement.scrollWidth <= innerWidth), w + "px で横にはみ出す"); if (shots) await p.screenshot({ path: `${shots}/6-${w}.png`, fullPage: true }); }
  // 音が実際に鳴る波形になっているか
  const peak = await p.evaluate(async () => { Sound.set(1, false); Sound.play("lamp", true); const an = Sound.ctx.createAnalyser(); an.fftSize = 32768; Sound.out.connect(an); await new Promise(r => setTimeout(r, 600)); const d = new Float32Array(an.fftSize); an.getFloatTimeDomainData(d); return Math.max(...d.map(Math.abs)); });
  console.log("音の最大振幅", peak.toFixed(2)); assert(peak > 0.05 && peak < 1.5);
  }
  assert.deepEqual(errs, []); console.log(part, "OK"); await br.close();
}
const only = process.argv[3];
Promise.all(["役", "リーチ", "7", "BAR", "画面"].filter(x => !only || x === only).map(run1)).catch(e => { console.error(e); process.exit(1); });
