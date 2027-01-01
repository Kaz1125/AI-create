// 条件を満たすリール配列を乱数で探す。node test/find-strips.js [種]
// 条件: はずれ時に何もそろわない/小役はどう止めても必ずそろう
const fs = require("fs"), path = require("path"), vm = require("vm");
const src = fs.readFileSync(path.join(__dirname, "../src/core.js"), "utf8");
let seed = +(process.argv[2] || 1);
const rnd = () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ seed >>> 15, 1 | seed); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
const load = s => { const m = { exports: {} }; vm.runInNewContext(src.replace(/\/\*STRIPS\*\/.*?\/\*END\*\//, JSON.stringify(s)), { module: m }); return m.exports; };
const maxGap = (s, c) => { const p = [...s].flatMap((x, i) => x === c ? [i] : []); return Math.max(...p.map((x, i) => (p[(i + 1) % p.length] - x + 20 - 1) % 20 + 1)); };
function strip() {
  for (;;) {
    const a = [..."WWWWFFFFFCCCCSSBBooo"];
    for (let i = 19; i > 0; i--) { const j = Math.floor(rnd() * (i + 1)); [a[i], a[j]] = [a[j], a[i]]; }
    if (a.some((x, i) => x === a[(i + 1) % 20])) continue;
    const s = a.join("");
    if (maxGap(s, "W") > 5 || maxGap(s, "F") > 5 || maxGap(s, "C") > 5) continue;
    if (maxGap(s, "S") > 13 || maxGap(s, "B") > 13) continue;
    return s;
  }
}
for (let n = 0; n < 3000; n++) {
  const st = [strip(), strip(), strip()], C = load(st), e = [-1, -1, -1], S = C.S;
  if (C.solver({}).value(e) < 0) continue;
  const ok = [S.WAVE, S.FISH, S.CRAB].every(k => C.solver({ [k]: 1 }).value(e) >= 3 - 1e-9);
  if (!ok || [S.STAR, S.BOAT].some(k => C.solver({ [k]: 1 }).value(e) < 0)) continue;
  console.log(n, JSON.stringify(st), C.solver({ 0: 1 }).value(e).toFixed(3), C.solver({ 1: 1 }).value(e).toFixed(3));
  process.exit();
}
console.log("見つかりませんでした");
