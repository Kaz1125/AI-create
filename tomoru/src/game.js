// 画面と操作。抽選は Core に任せる
const $ = id => document.getElementById(id);
const { S, N, BET, BONUS, LEVELS } = Core;
const KEY = "tomoru:v2", FIRST = 150;
const calm = matchMedia("(prefers-reduced-motion:reduce)").matches;
const newRun = level => ({
  level, real: level < 0 ? Math.floor(Math.random() * LEVELS.length) : level,
  medals: FIRST, st: Core.fresh(), lamp: 0, late: false, replay: false, pos: [0, 10, 11],
  total: 0, since: 0, seven: 0, bar: 0, diff: 0, line: [0], every: 1,
});
let opt = { vol: 60, mute: false, speed: "1", assist: false }, run = newRun(-1);
try { const d = JSON.parse(localStorage.getItem(KEY)); if (d) { opt = { ...opt, ...d.opt }; run = { ...run, ...d.run }; } } catch { /* 保存が使えない環境では毎回最初から */ }
const save = () => { try { localStorage.setItem(KEY, JSON.stringify({ opt, run })); } catch { /* 同上 */ } };

// phase: idle → spin(3つ止まるまで) → idle
const G = { phase: "idle", draw: null, when: null, p: [-1, -1, -1], order: 0, wins: [], reach: [], winAt: 0, auto: false, autoAt: 0, readyAt: 0, pay: 0, paid: 0 };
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
  if (run.st.bonus && !Sound.playing) Sound.music(run.st.bonus.sym === S.SEVEN ? "seven" : "bar");   // 再開したとき
  $("lever").classList.add("down"); setTimeout(() => $("lever").classList.remove("down"), 160);
  if (run.replay) run.replay = false; else { run.medals -= BET; run.diff -= BET; }
  const was = run.st.carry;
  G.draw = Core.draw(LEVELS[run.real], run.st, Math.random);
  G.when = null;
  if (G.draw.hit !== null) {
    run.st.carry = G.draw.hit;
    const x = Math.random(); G.when = x < 0.25 ? "lever" : x < 0.35 ? "first" : x < 0.9 ? "last" : "next";
  }
  G.fresh = was === null;      // このゲームで当たったばかりなら、アシストはまだ働かない
  if (!run.st.bonus) { run.total++; run.since++; }
  G.p = [-1, -1, -1]; G.order = 0; G.wins = []; G.reach = []; G.pay = G.paid = 0; G.phase = "spin";
  reels.forEach((r, i) => { r.v = -i * 2; r.moving = true; r.target = null; });
  say(""); $("banner").className = "";
  if (run.late) { run.late = false; G.when = "lever"; }   // 前のゲームで当たっていたぶんを、ここで知らせる
  if (G.when === "next") run.late = true;
  if (G.when === "lever") setTimeout(() => light(lampKind()), 120);
  paint();
}
const lampKind = () => run.st.carry === S.SEVEN && Math.random() < 0.15 ? 2 : 1;
const topSpeed = () => 20 / 0.78 * +opt.speed;     // コマ/秒
const canStop = i => G.phase === "spin" && reels[i].target === null && reels.every(r => !r.moving || r.target !== null || r.v >= topSpeed() * 0.98);

function stop(i) {
  if (!canStop(i)) return;
  const r = reels[i], want = Core.wantOf(run.st, G.draw.small), sv = Core.solver(want, run.st.carry !== null), press = Math.floor(r.x);
  let wait = 0, b = sv.best(G.p, i, Core.mod(press));
  // アシスト: あかりがついていれば、一番そろえやすい位置が来るまで待って止める
  if ((opt.assist || G.auto) && run.lamp && !G.fresh && run.st.carry !== null && G.draw.small === null)
    for (let k = 1; k < N; k++) { const c = sv.best(G.p, i, Core.mod(press - k)); if (c.v > b.v + 1e-9) { b = c; wait = k; } }
  r.target = press - wait - b.slip;
  G.p[i] = Core.mod(r.target); G.order++;
  Sound.play("stop", i);
  if (!run.st.bonus) {
    G.reach = Core.reach(G.p);
    if (G.reach.length) { Sound.play("reach"); G.reachAt = performance.now(); say(`リーチ！ ${"左中右"[G.p.indexOf(-1)]}に「${G.reach.map(x => x.sym ? "BAR" : "7").filter((x, k, a) => a.indexOf(x) === k).join("」か「")}」をねらって`); }
  }
  const el = $("s" + i); el.classList.add("hit"); setTimeout(() => el.classList.remove("hit"), 130);
  if (G.when === "first" && G.order === 1) light(lampKind());
  paint();
}
function finish() {
  run.pos = G.p.slice();
  const hadBonus = !!run.st.bonus, r = Core.settle(run.st, G.p);
  G.phase = "idle"; G.reach = []; G.wins = r.wins; G.winAt = performance.now(); G.readyAt = G.winAt + 150;
  run.replay = r.replay; run.medals += r.pay; run.diff += r.pay; G.pay = r.pay;
  if (G.when === "last" && run.st.carry !== null) light(lampKind());
  if (r.start !== null) {
    const seven = r.start === S.SEVEN; run.lamp ||= 1; run.late = false; run[seven ? "seven" : "bar"]++; run.since = 0;
    banner(BONUS[r.start].name); Sound.play("start"); Sound.music(seven ? "seven" : "bar"); G.readyAt += 1100;
    say(`${BONUS[r.start].name}、スタート。${BONUS[r.start].games}ゲーム続きます`);
  } else if (r.end) {
    run.lamp = 0; Sound.music(null); Sound.play("end"); banner(`+${r.end.got}枚`); G.readyAt += 900;
    say(`${BONUS[r.end.sym].name}が終わりました。${r.end.got}枚増えました`);
  } else if (hadBonus) Sound.play("coin");
  else if (r.replay) { Sound.play("replay"); say("リプレイがそろいました。もう1回、メダルなしで回せます"); }
  else if (r.pay) { Sound.play(r.sym === S.LEMON ? "lemon" : "grape"); say(`${r.sym === S.LEMON ? "レモン" : "ブドウ"}がそろって${r.pay}枚`); }
  else if (run.lamp) say("ランプがついています。7かBARをねらいましょう");
  if (run.lamp && run.st.carry !== null && (r.replay || r.pay)) say("ランプがついています。7かBARをねらいましょう");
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
  $("msg").innerHTML = `<button id="bPick">メダルを${FIRST}枚もらう(無料)</button>`;
  $("bPick").onclick = () => { run.medals += FIRST; Sound.play("coin"); say("メダルを補充しました"); save(); paint(); };
}
function setAuto(on) { G.auto = on; G.autoAt = performance.now() + 250; $("bAuto").setAttribute("aria-pressed", on); $("bAuto").textContent = on ? "オート中" : "オート"; }
function step() { if (G.phase === "idle") lever(); else { const i = reels.findIndex((r, k) => r.target === null && r.moving && canStop(k)); if (i >= 0) stop(i); } }

// ---- 表示 ----
function paint() {
  const b = run.st.bonus, c = document.body.classList;
  c.toggle("lit", run.lamp > 0); c.toggle("rainbow", run.lamp === 2);
  c.toggle("b7", b?.sym === S.SEVEN); c.toggle("bbar", b?.sym === S.BAR);
  $("sign").textContent = b ? "ボーナス中" : run.lamp ? "ともった！" : "消灯中";
  $("medal").textContent = run.medals; $("pay").textContent = G.pay;
  $("bonusBox").classList.toggle("on", !!b);
  $("bonusName").textContent = b ? (b.sym === S.SEVEN ? "7 残り" : "BAR 残り") : "ボーナス";
  $("bonusLeft").textContent = b ? b.left : "なし";
  $("lever").classList.toggle("ready", G.phase === "idle");
  $("dSince").textContent = run.since; $("dTotal").textContent = run.total;
  for (const [id, n] of [["dSeven", run.seven], ["dBar", run.bar]]) { $(id).textContent = n + "回"; const s = document.createElement("small"); s.textContent = n ? "1/" + Math.round(run.total / n) : "1/−"; $(id).append(s); }
  $("dDiff").textContent = (run.diff > 0 ? "+" : "") + run.diff;
  graph();
}
function fit(cv) { const d = Math.min(devicePixelRatio || 1, 2), w = Math.round(cv.clientWidth * d), h = Math.round(cv.clientHeight * d); if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; } return [cv.getContext("2d"), w, h, d]; }
function graph() {
  const [g, w, h, d] = fit($("graph")), a = [...run.line, run.diff], m = Math.max(150, ...a.map(Math.abs)) * 1.1, n = Math.max(60, a.length - 1);
  const X = i => i / n * w, Y = v => h / 2 - v / m * h / 2;
  g.clearRect(0, 0, w, h); g.fillStyle = "#2b2e38"; g.fillRect(0, 0, w, h);
  g.strokeStyle = "#6d7282"; g.lineWidth = d; g.beginPath(); g.moveTo(0, h / 2); g.lineTo(w, h / 2); g.stroke();
  g.strokeStyle = "#ff6a45"; g.lineWidth = 2.5 * d; g.lineJoin = "round"; g.beginPath(); a.forEach((v, i) => g.lineTo(X(i), Y(v))); g.stroke();
}
const imgs = ART.map(src => { const i = new Image(); i.src = src; return i; });
function drawReels(now) {
  const [g, w, h] = fit($("reels")), gap = w * 0.018, rw = (w - gap * 2) / 3, ch = h / 3;
  g.clearRect(0, 0, w, h);
  const glow = G.phase === "idle" && G.wins.length, line = glow ? Core.LINES[G.wins[0].line] : null;
  reels.forEach((r, i) => {
    const x0 = i * (rw + gap), base = Math.floor(r.x), off = r.x - base, fast = r.moving && r.v > 12;
    g.save(); g.beginPath(); g.roundRect(x0, 0, rw, h, 10); g.clip();
    g.fillStyle = "#ffffff"; g.fillRect(x0, 0, rw, h);
    // 画面の段 row に見えるコマは base+row-1。off ぶんだけ上にずれている
    for (let k = -1; k <= 4; k++) {
      const s = Core.STRIPS[i][Core.mod(base + k - 1)], y = (k - off) * ch, im = imgs[s];
      if (!im.complete || !im.naturalWidth) continue;
      const hit = line && line[i] === k && off < 0.01, z = hit && !calm ? 1 + 0.07 * Math.sin((now - G.winAt) / 130) : 1;
      const iw = Math.min(rw * 0.84, ch * 1.2) * z, ih = iw * 0.75, x = x0 + (rw - iw) / 2, yy = y + (ch - ih) / 2;
      if (hit) { g.fillStyle = "#ffe14d"; g.fillRect(x0, y, rw, ch); }
      if (fast) { g.globalAlpha = 0.3; g.drawImage(im, x, yy - ch * 0.16, iw, ih); g.drawImage(im, x, yy + ch * 0.16, iw, ih); g.globalAlpha = s <= S.BAR ? 1 : 0.55; }
      g.drawImage(im, x, yy, iw, ih); g.globalAlpha = 1;
    }
    // リーチ: 止まった2つと、ねらう場所を光らせる
    for (const q of G.reach) { const row = Core.LINES[q.line][i], a = calm ? 1 : 0.6 + 0.4 * Math.sin((now - G.reachAt) / 150); g.strokeStyle = `rgba(255,74,38,${a})`; g.lineWidth = h * 0.022; g.beginPath(); g.roundRect(x0 + h * 0.014, row * ch + h * 0.014, rw - h * 0.028, ch - h * 0.028, h * 0.04); g.stroke(); }
    // 円筒に見せる上下の影
    const s = g.createLinearGradient(0, 0, 0, h); s.addColorStop(0, "rgba(20,21,28,.34)"); s.addColorStop(0.2, "rgba(20,21,28,0)"); s.addColorStop(0.8, "rgba(20,21,28,0)"); s.addColorStop(1, "rgba(20,21,28,.34)");
    g.fillStyle = s; g.fillRect(x0, 0, rw, h); g.restore();
  });
  if (line) { g.strokeStyle = "#ff4a26"; g.lineWidth = h * 0.014; g.lineCap = "round"; g.beginPath(); line.forEach((row, i) => g.lineTo(i * (rw + gap) + rw / 2, (row + 0.5) * ch)); g.stroke(); }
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
$("bSet").onclick = () => { $("level").value = run.level; $("settings").showModal(); };
$("vol").value = opt.vol; $("speed").value = opt.speed; $("assist").checked = opt.assist;
$("vol").oninput = e => { opt.vol = +e.target.value; applySound(); };
$("vol").onchange = () => { Sound.play("grape"); save(); };
$("speed").onchange = e => { opt.speed = e.target.value; save(); };
$("assist").onchange = e => { opt.assist = e.target.checked; save(); };
$("level").innerHTML = `<option value="-1">おまかせ(ひみつ)</option>` + LEVELS.map((t, i) => `<option value="${i}">${t.name}</option>`).join("");
$("bNew").onclick = () => {
  if (G.phase !== "idle") { $("settings").close(); return say("リールが止まってから、もう一度選んでください"); }
  const old = run.level < 0 && run.total ? `さっきは「${LEVELS[run.real].name}」でした。` : "";
  const pos = run.pos; run = { ...newRun(+$("level").value), pos };
  setAuto(false); Sound.music(null); G.wins = []; G.pay = 0; save(); paint(); $("settings").close(); say(old + "新しく始めます");
};
document.addEventListener("visibilitychange", () => Sound.hide(document.hidden));
addEventListener("resize", graph);

// ---- 遊び方の表 ----
const pic = k => `<img src="${ART[k]}" alt="${["7", "BAR", "リプレイ", "ブドウ", "レモン", "ダイヤ"][k]}">`;
$("payTable").innerHTML = [
  [S.SEVEN, "7", `7ボーナス ${BONUS[S.SEVEN].games}ゲーム`, `+${BONUS[S.SEVEN].games * (Core.BONUS_PAY - BET)}枚`],
  [S.BAR, "BAR", `BARボーナス ${BONUS[S.BAR].games}ゲーム`, `+${BONUS[S.BAR].games * (Core.BONUS_PAY - BET)}枚`],
  [S.LEMON, "レモン", "ときどき、いっしょに当たりが隠れています", `${Core.PAY[S.LEMON]}枚`],
  [S.GRAPE, "ブドウ", `ボーナス中は${Core.BONUS_PAY}枚`, `${Core.PAY[S.GRAPE]}枚`],
  [S.REPLAY, "リプレイ", "次のゲームはメダルなしで回せます", "もう1回"],
  [S.GEM, "ダイヤ", "払い出しはありませんが、そろえばリーチ目です", "0枚"],
].map(([s, n, d, p]) => `<div class="row">${pic(s)}<div><b>${n}</b><small>${d}</small></div><b>${p}</b></div>`).join("");
$("eyeTable").innerHTML = [[[S.SEVEN, S.SEVEN, S.BAR], "7とBARが混ざって一直線(順番は自由)"], [[S.GEM, S.GEM, S.GEM], "ダイヤが一直線"]].map(([a, t]) => `<div class="eye"><span>${a.map(pic).join("")}</span><b>${t}</b></div>`).join("");
$("levelTable").innerHTML = `<table><tr><th></th><th>7</th><th>BAR</th><th>出玉率 目押し</th><th>適当押し</th></tr>${LEVELS.map(t => `<tr><td>${t.name}</td><td>1/${t.seven}</td><td>1/${t.bar}</td><td>約${t.rate}%</td><td>約${t.easy}%</td></tr>`).join("")}</table>`;
// 輪のランプ: 18本の光の棒
$("ring").innerHTML = `<defs><radialGradient id="gHalo"><stop offset=".45" stop-color="#fff3b0"/><stop offset=".7" stop-color="#ffd84a" stop-opacity=".55"/><stop offset="1" stop-color="#ffd84a" stop-opacity="0"/></radialGradient></defs><circle class="halo" cx="150" cy="150" r="215" fill="url(#gHalo)"/><circle cx="150" cy="150" r="142" fill="#1b1d24"/><circle cx="150" cy="150" r="142" fill="none" stroke="#3a3e4b" stroke-width="3"/>`
  + Array.from({ length: 18 }, (_, i) => `<rect class="cell" x="140" y="20" width="20" height="46" rx="10" transform="rotate(${i * 20} 150 150)" style="--h:${i * 20};--d:${i * 28}ms"/>`).join("") + `<circle class="core" cx="150" cy="150" r="74"/>`;
applySound();
say(run.total ? "おかえりなさい。続きから遊べます" : "レバーを押すか、Spaceキーで回します");
paint(); document.fonts?.ready.then(paint); requestAnimationFrame(frame);
