// 条件を満たすリール配列を乱数で探す。node test/find-strips.js [種]
// 条件: 役にない絵柄やリーチ目が出ない / リプレイとブドウはどう止めても必ずそろう
const fs = require("fs"), path = require("path"), vm = require("vm");
const src = fs.readFileSync(path.join(__dirname, "../src/core.js"), "utf8");
let seed = +(process.argv[2] || 1); const end = Date.now() + 50000;
const rnd = () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ seed >>> 15, 1 | seed); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
const load = s => { const m = { exports: {} }; vm.runInNewContext(src.replace(/\/\*STRIPS\*\/.*?\/\*END\*\//, JSON.stringify(s)), { module: m }); return m.exports; };
const maxGap = (s, c) => { const p = s.flatMap((x, i) => x === c ? [i] : []); return Math.max(...p.map((x, i) => (p[(i + 1) % p.length] - x + 19) % 20 + 1)); };
function strip() {
  for (;;) {
    const o = rnd() * 5 | 0, a = [..."GGGGG77BBLLLoooo"];   // リプレイは5コマおき
    for (let i = 15; i > 0; i--) { const j = Math.floor(rnd() * (i + 1)); [a[i], a[j]] = [a[j], a[i]]; }
    const s = Array.from({ length: 20 }, (_, i) => i % 5 === o ? "R" : a.pop());
    if (s.some((x, i) => x === s[(i + 1) % 20]) || maxGap(s, "G") > 5 || maxGap(s, "7") > 13 || maxGap(s, "B") > 13 || maxGap(s, "L") > 9) continue;
    return s.join("");
  }
}
let n = 0;
for (; Date.now() < end; n++) {
  const st = [strip(), strip(), strip()], C = load(st), e = [-1, -1, -1], S = C.S, v = (w, h) => C.solver(w, h).value(e);
  if (v({}, false) < 0) continue;
  if (![S.REPLAY, S.GRAPE].every(k => [false, true].every(h => v({ [k]: 1 }, h) >= 3 - 1e-9))) continue;
  if ([false, true].some(h => v({ [S.LEMON]: 1 }, h) < 0) || [S.SEVEN, S.BAR].some(k => v({ [k]: 1 }, true) < 0)) continue;
  console.log(n, JSON.stringify(st), v({ 0: 1 }, true).toFixed(3), v({ 1: 1 }, true).toFixed(3)); process.exit();
}
console.log("見つかりませんでした", n);
