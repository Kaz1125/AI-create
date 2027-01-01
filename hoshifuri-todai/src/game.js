// 画面と操作。抽選は Core に任せる
const $ = id => document.getElementById(id);
const { S, N, BET, BONUS, TIDES } = Core;
const KEY = "hoshifuri-todai:v1", FIRST = 150;
const calm = matchMedia("(prefers-reduced-motion:reduce)").matches;
const newRun = tide => ({
  tide, real: tide < 0 ? Math.floor(Math.random() * TIDES.length) : tide,
  medals: FIRST, st: Core.fresh(), lamp: 0, replay: false, pos: [2, 6, 3],
  total: 0, since: 0, star: 0, boat: 0, diff: 0, line: [0], every: 1,
});
let opt = { vol: 60, mute: false, speed: "1", assist: true }, run = newRun(-1);
try { const d = JSON.parse(localStorage.getItem(KEY)); if (d) { opt = { ...opt, ...d.opt }; run = { ...run, ...d.run }; } } catch { /* 保存が使えない環境では毎回最初から */ }
const save = () => { try { localStorage.setItem(KEY, JSON.stringify({ opt, run })); } catch { /* 同上 */ } };

// phase: idle → spin(3つ止まるまで) → idle
const G = { phase: "idle", draw: null, when: null, p: [-1, -1, -1], order: 0, wins: [], winAt: 0, auto: false, autoAt: 0, readyAt: 0, pay: 0, paid: 0 };
const reels = run.pos.map(x => ({ x, v: 0, target: null, moving: false, settled: 0 }));

// ---- 進行 ----
function say(t) { $("msg").textContent = t; }
function light(k) {
  if (run.lamp) return;
  run.lamp = k; paint(); Sound.play("lamp", k === 2);
  if (G.auto) setAuto(false);
}
function lever() {
  const now = performance.now();
  if (G.phase !== "idle" || now < G.readyAt) return;
  if (!run.replay && run.medals < BET) return broke();
  Sound.play("lever");
  if (run.st.bonus && !Sound.playing) Sound.music(run.st.bonus.sym === S.STAR ? "star" : "boat");   // 再開したとき
  $("lever").classList.add("down"); setTimeout(() => $("lever").classList.remove("down"), 160);
  if (run.replay) run.replay = false; else { run.medals -= BET; run.diff -= BET; }
  const was = run.st.carry;
  G.draw = Core.draw(TIDES[run.real], run.st, Math.random);
  G.when = null;
  if (G.draw.hit !== null) {
    run.st.carry = G.draw.hit;
    const x = Math.random(); G.when = x < 0.25 ? "lever" : x < 0.35 ? "first" : "last";
  }
  G.fresh = was === null;      // このゲームで当たったばかりなら、アシストはまだ働かない
  if (!run.st.bonus) { run.total++; run.since++; }
  G.p = [-1, -1, -1]; G.order = 0; G.wins = []; G.pay = G.paid = 0; G.phase = "spin";
  reels.forEach((r, i) => { r.v = -i * 2; r.moving = true; r.target = null; });
  say(""); $("banner").className = "";
  if (G.when === "lever") setTimeout(() => light(lampKind()), 120);
  paint();
}
const lampKind = () => run.st.carry === S.STAR && Math.random() < 0.15 ? 2 : 1;
const topSpeed = () => 20 / 0.78 * +opt.speed;     // コマ/秒
const canStop = i => G.phase === "spin" && reels[i].target === null && reels.every(r => !r.moving || r.target !== null || r.v >= topSpeed() * 0.98);

function stop(i) {
  if (!canStop(i)) return;
  const r = reels[i], want = Core.wantOf(run.st, G.draw.small), sv = Core.solver(want), press = Math.floor(r.x);
  let wait = 0, b = sv.best(G.p, i, Core.mod(press));
  // アシスト: あかりがついていれば、一番そろえやすい位置が来るまで待って止める
  if ((opt.assist || G.auto) && run.lamp && !G.fresh && run.st.carry !== null && G.draw.small === null)
    for (let k = 1; k < N; k++) { const c = sv.best(G.p, i, Core.mod(press - k)); if (c.v > b.v + 1e-9) { b = c; wait = k; } }
  r.target = press - wait - b.slip;
  G.p[i] = Core.mod(r.target); G.order++;
  Sound.play("stop", i);
  const el = $("s" + i); el.classList.add("hit"); setTimeout(() => el.classList.remove("hit"), 130);
  if (G.when === "first" && G.order === 1) light(lampKind());
  paint();
}
function finish() {
  run.pos = G.p.slice();
  const hadBonus = !!run.st.bonus, r = Core.settle(run.st, G.p);
  G.phase = "idle"; G.wins = r.wins; G.winAt = performance.now(); G.readyAt = G.winAt + 150;
  run.replay = r.replay; run.medals += r.pay; run.diff += r.pay; G.pay = r.pay;
  if (G.when === "last" && run.st.carry !== null) light(lampKind());
  if (r.start !== null) {
    const star = r.start === S.STAR; run.lamp ||= 1; run[star ? "star" : "boat"]++; run.since = 0;
    banner(BONUS[r.start].name); Sound.play("start"); Sound.music(star ? "star" : "boat"); G.readyAt += 1100;
    say(`${BONUS[r.start].name}、スタート。${BONUS[r.start].games}ゲーム続きます`);
  } else if (r.end) {
    run.lamp = 0; Sound.music(null); Sound.play("end"); banner(`+${r.end.got}枚`); G.readyAt += 900;
    say(`${BONUS[r.end.sym].name}が終わりました。${r.end.got}枚増えました`);
  } else if (hadBonus) Sound.play("coin");
  else if (r.replay) { Sound.play("wave"); say("波がそろいました。もう1回、メダルなしで回せます"); }
  else if (r.pay) { Sound.play(r.sym === S.CRAB ? "crab" : "fish"); say(`${r.sym === S.CRAB ? "カニ" : "小魚"}がそろって${r.pay}枚`); }
  else if (run.lamp) say("あかりがともっています。流れ星か小舟をそろえましょう");
  if (run.lamp && run.st.carry !== null && (r.replay || r.pay)) say("あかりがともっています。流れ星か小舟をそろえましょう");
  if (!run.st.bonus || run.total % 2) plot();
  save(); paint();
}
function plot() {
  const n = (run.tick = (run.tick || 0) + 1);
  if (n % run.every) return;
  run.line.push(run.diff);
  if (run.line.length > 500) { run.line = run.line.filter((_, i) => i % 2 === 0); run.every *= 2; }
}
let bannerT;
function banner(t) { const e = $("banner"); e.innerHTML = "<span></span>"; e.firstChild.textContent = t; e.className = "show"; clearTimeout(bannerT); bannerT = setTimeout(() => e.className = "", 1500); }
function broke() {
  setAuto(false);
  $("msg").innerHTML = `<button id="bPick">浜辺でメダルを${FIRST}枚拾う</button>`;
  $("bPick").onclick = () => { run.medals += FIRST; Sound.play("coin"); say("メダルを拾いました"); save(); paint(); };
}
function setAuto(on) { G.auto = on; G.autoAt = performance.now() + 250; $("bAuto").setAttribute("aria-pressed", on); $("bAuto").textContent = on ? "オート中" : "オート"; }
function step() { if (G.phase === "idle") lever(); else { const i = reels.findIndex((r, k) => r.target === null && r.moving && canStop(k)); if (i >= 0) stop(i); } }

// ---- 表示 ----
function paint() {
  const b = run.st.bonus, c = document.body.classList;
  c.toggle("lit", run.lamp > 0); c.toggle("rainbow", run.lamp === 2);
  c.toggle("star", b?.sym === S.STAR); c.toggle("boat", b?.sym === S.BOAT);
  $("sign").textContent = b ? "ボーナス中" : run.lamp ? "灯がともった" : "消灯中";
  $("medal").textContent = run.medals; $("pay").textContent = G.pay;
  $("bonusBox").classList.toggle("on", !!b);
  $("bonusName").textContent = b ? (b.sym === S.STAR ? "流星 残り" : "小舟 残り") : "ボーナス";
  $("bonusLeft").textContent = b ? b.left : "なし";
  $("lever").classList.toggle("ready", G.phase === "idle");
  $("dSince").textContent = run.since; $("dTotal").textContent = run.total;
  for (const [id, n] of [["dStar", run.star], ["dBoat", run.boat]]) { $(id).textContent = n + "回"; const s = document.createElement("small"); s.textContent = n ? "1/" + Math.round(run.total / n) : "1/−"; $(id).append(s); }
  $("dDiff").textContent = (run.diff > 0 ? "+" : "") + run.diff;
  graph();
}
function fit(cv) { const d = Math.min(devicePixelRatio || 1, 2), w = Math.round(cv.clientWidth * d), h = Math.round(cv.clientHeight * d); if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; } return [cv.getContext("2d"), w, h, d]; }
function graph() {
  const [g, w, h, d] = fit($("graph")), a = [...run.line, run.diff], m = Math.max(150, ...a.map(Math.abs)) * 1.1, n = Math.max(60, a.length - 1);
  const X = i => i / n * w, Y = v => h / 2 - v / m * h / 2;
  g.clearRect(0, 0, w, h); g.fillStyle = "#123f48"; g.fillRect(0, 0, w, h);
  g.strokeStyle = "#5d9a94"; g.lineWidth = d; g.beginPath(); g.moveTo(0, h / 2); g.lineTo(w, h / 2); g.stroke();
  g.strokeStyle = "#ff8a6b"; g.lineWidth = 2.5 * d; g.lineJoin = "round"; g.beginPath(); a.forEach((v, i) => g.lineTo(X(i), Y(v))); g.stroke();
}
const imgs = ART.map(src => { const i = new Image(); i.src = src; return i; });
function drawReels(now) {
  const [g, w, h] = fit($("reels")), gap = w * 0.018, rw = (w - gap * 2) / 3, ch = h / 3;
  g.clearRect(0, 0, w, h);
  const glow = G.phase === "idle" && G.wins.length, line = glow ? Core.LINES[G.wins[0].line] : null;
  reels.forEach((r, i) => {
    const x0 = i * (rw + gap), base = Math.floor(r.x), off = r.x - base, fast = r.moving && r.v > 12;
    g.save(); g.beginPath(); g.roundRect(x0, 0, rw, h, 10); g.clip();
    g.fillStyle = "#fffaf0"; g.fillRect(x0, 0, rw, h);
    // 画面の段 row に見えるコマは base+row-1。off ぶんだけ上にずれている
    for (let k = -1; k <= 4; k++) {
      const s = Core.STRIPS[i][Core.mod(base + k - 1)], y = (k - off) * ch, im = imgs[s];
      if (!im.complete || !im.naturalWidth) continue;
      const hit = line && line[i] === k && off < 0.01, z = hit && !calm ? 1 + 0.07 * Math.sin((now - G.winAt) / 130) : 1;
      const iw = Math.min(rw * 0.84, ch * 1.2) * z, ih = iw * 0.75, x = x0 + (rw - iw) / 2, yy = y + (ch - ih) / 2;
      if (hit) { g.fillStyle = "#ffe98a"; g.fillRect(x0, y, rw, ch); }
      if (fast) { g.globalAlpha = 0.3; g.drawImage(im, x, yy - ch * 0.16, iw, ih); g.drawImage(im, x, yy + ch * 0.16, iw, ih); g.globalAlpha = 0.6; }
      g.drawImage(im, x, yy, iw, ih); g.globalAlpha = 1;
    }
    // 円筒に見せる上下の影
    const s = g.createLinearGradient(0, 0, 0, h); s.addColorStop(0, "rgba(59,36,29,.42)"); s.addColorStop(0.2, "rgba(59,36,29,0)"); s.addColorStop(0.8, "rgba(59,36,29,0)"); s.addColorStop(1, "rgba(59,36,29,.42)");
    g.fillStyle = s; g.fillRect(x0, 0, rw, h); g.restore();
  });
  if (line) { g.strokeStyle = "#d6432f"; g.lineWidth = h * 0.014; g.lineCap = "round"; g.beginPath(); line.forEach((row, i) => g.lineTo(i * (rw + gap) + rw / 2, (row + 0.5) * ch)); g.stroke(); }
}
let last = 0;
function frame(now) {
  const dt = Math.min(0.05, (now - last) / 1000 || 0); last = now;
  for (const r of reels) {
    if (!r.moving) continue;
    r.v = Math.min(topSpeed(), r.v + dt * 70);
    if (r.v > 0) r.x -= r.v * dt;
    if (r.target !== null && r.x <= r.target) { r.x = Core.mod(r.target); r.moving = false; r.v = 0; }
  }
  if (G.phase === "spin") {
    if (reels.every(r => !r.moving)) finish();
    for (let i = 0; i < 3; i++) $("s" + i).classList.toggle("on", canStop(i));
  }
  // オート
  if (G.auto && now > G.autoAt && !document.querySelector("dialog[open]")) {
    const before = G.phase + G.order; step();
    if (G.phase + G.order !== before) G.autoAt = now + 170;
  }
  drawReels(now); requestAnimationFrame(frame);
}

// ---- 操作 ----
$("lever").onclick = lever;
// 止める操作は、離した時ではなく押した瞬間に受け付ける
[0, 1, 2].forEach(i => { const b = $("s" + i); b.onpointerdown = () => stop(i); b.onclick = e => { if (e.detail === 0) stop(i); }; });
["lever", "s0", "s1", "s2"].forEach(id => $(id).onmousedown = e => e.preventDefault());   // クリックで枠線を残さない
const KEYS = { ArrowLeft: 0, ArrowDown: 1, ArrowRight: 2 };
addEventListener("keydown", e => {
  if (document.querySelector("dialog[open]") || e.ctrlKey || e.metaKey || e.altKey) return;
  if (e.code === "Space") { e.preventDefault(); if (!e.repeat) step(); }
  else if (e.key in KEYS) { e.preventDefault(); if (!e.repeat) stop(KEYS[e.key]); }
  else if (e.repeat) return;
  else if (e.code === "KeyA") setAuto(!G.auto);
  else if (e.code === "KeyM") $("bMute").click();
});
addEventListener("keyup", e => { if (e.code === "Space" && !document.querySelector("dialog[open]")) e.preventDefault(); });
$("bAuto").onclick = () => setAuto(!G.auto);
const applySound = () => { Sound.set(opt.vol / 100, opt.mute); $("bMute").textContent = opt.mute ? "音なし" : "音あり"; $("bMute").setAttribute("aria-pressed", !opt.mute); };
$("bMute").onclick = () => { opt.mute = !opt.mute; applySound(); save(); };
$("bHelp").onclick = () => $("help").showModal();
$("bSet").onclick = () => { $("tide").value = run.tide; $("settings").showModal(); };
$("vol").value = opt.vol; $("speed").value = opt.speed; $("assist").checked = opt.assist;
$("vol").oninput = e => { opt.vol = +e.target.value; applySound(); };
$("vol").onchange = () => { Sound.play("fish"); save(); };
$("speed").onchange = e => { opt.speed = e.target.value; save(); };
$("assist").onchange = e => { opt.assist = e.target.checked; save(); };
$("tide").innerHTML = `<option value="-1">おまかせ(ひみつ)</option>` + TIDES.map((t, i) => `<option value="${i}">${t.name}</option>`).join("");
$("bNew").onclick = () => {
  if (G.phase !== "idle") { $("settings").close(); return say("リールが止まってから、もう一度選んでください"); }
  const old = run.tide < 0 && run.total ? `さっきは「${TIDES[run.real].name}」でした。` : "";
  const pos = run.pos; run = { ...newRun(+$("tide").value), pos };
  setAuto(false); Sound.music(null); G.wins = []; G.pay = 0; save(); paint(); $("settings").close(); say(old + "新しく始めます");
};
document.addEventListener("visibilitychange", () => Sound.hide(document.hidden));
addEventListener("resize", graph);

// ---- 遊び方の表 ----
$("payTable").innerHTML = [
  [S.STAR, "流れ星", `流星ボーナス ${BONUS[S.STAR].games}ゲーム`, `+${BONUS[S.STAR].games * (Core.BONUS_PAY - BET)}枚`],
  [S.BOAT, "小舟", `小舟ボーナス ${BONUS[S.BOAT].games}ゲーム`, `+${BONUS[S.BOAT].games * (Core.BONUS_PAY - BET)}枚`],
  [S.CRAB, "カニ", "ときどき、いっしょに当たりが隠れています", `${Core.PAY[S.CRAB]}枚`],
  [S.FISH, "小魚", `ボーナス中は${Core.BONUS_PAY}枚`, `${Core.PAY[S.FISH]}枚`],
  [S.WAVE, "波", "次のゲームはメダルなしで回せます", "もう1回"],
  [S.SHELL, "貝", "そろっても何も起きません", "はずれ"],
].map(([s, n, d, p]) => `<div class="row"><img src="${ART[s]}" alt=""><div><b>${n}</b><small>${d}</small></div><b>${p}</b></div>`).join("");
$("tideTable").innerHTML = `<table><tr><th>潮</th><th>流星</th><th>小舟</th><th>出玉率の目安</th></tr>${TIDES.map(t => `<tr><td>${t.name}</td><td>1/${t.star}</td><td>1/${t.boat}</td><td>約${t.rate}%</td></tr>`).join("")}</table>`;
{ // 背景の星と流れ星(位置は固定の計算で決める)
  let k = 7; const q = () => (k = k * 16807 % 2147483647) / 2147483647;
  $("stars").innerHTML = Array.from({ length: 90 }, () => `<circle cx="${q() * 1600 | 0}" cy="${q() * 470 | 0}" r="${(1 + q() * 2.4).toFixed(1)}" opacity="${(0.35 + q() * 0.6).toFixed(2)}"/>`).join("");
  $("meteors").innerHTML = Array.from({ length: 9 }, (_, i) => { const x = 120 + i * 165, y = 60 + q() * 260; return `<path d="M${x} ${y | 0}l190-92-184 100z" style="animation-delay:${(q() * 3).toFixed(2)}s"/>`; }).join("");
}
applySound();
say(run.total ? "おかえりなさい。続きから遊べます" : "レバーを押すか、Spaceキーで回します");
paint(); document.fonts?.ready.then(paint); requestAnimationFrame(frame);
