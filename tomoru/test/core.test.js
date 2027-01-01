// node test/core.test.js [ゲーム数]
const C = require("../src/core.js"), { S } = C, assert = require("assert");
const rng = seed => () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ seed >>> 15, 1 | seed); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
const ORD = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]], pct = x => (x * 100).toFixed(1) + "%";

// 1. 全6通りの押し順 x 全8,000通りの押す位置
for (const [name, want] of [["はずれ", {}], ["リプレイ", { [S.REPLAY]: 1 }], ["ブドウ", { [S.GRAPE]: 1 }], ["レモン", { [S.LEMON]: 1 }], ["7", { [S.SEVEN]: 1 }], ["BAR", { [S.BAR]: 1 }]])
  for (const hot of [false, true]) {
    if (!hot && (S.SEVEN in want || S.BAR in want) || hot && name === "はずれ") continue;
    const sv = C.solver(want, hot); let hit = 0, eyes = 0, reach = 0, n = 0;
    for (const o of ORD) for (let i = 0; i < 8000; i++) {
      const press = [i % 20, (i / 20 | 0) % 20, i / 400 | 0], p = [-1, -1, -1];
      o.forEach((r, k) => { p[r] = C.mod(press[r] - sv.best(p, r, press[r]).slip); if (k === 1 && C.reach(p).length) reach++; });
      const w = C.wins(p), e = C.eye(p); n++;
      assert(w.every(x => x.sym in want), name + ": 違う絵柄がそろった"); assert(hot || !e, name + ": 当たっていないのにリーチ目");
      if (w.length) hit++; if (e) eyes++;
    }
    console.log(name, hot ? "当選中" : "通常", "そろう", pct(hit / n), "リーチ", pct(reach / n), "リーチ目", pct(eyes / n));
    if (["リプレイ", "ブドウ"].includes(name)) assert.equal(hit, n);
  }

// 2. 7・BAR・レモンは、目押しすればどの押し順でも必ずそろう。猶予(押してよいコマ数)も数える
for (const [k, hot] of [[S.SEVEN, true], [S.BAR, true], [S.LEMON, false]]) for (const o of ORD) {
  const sv = C.solver({ [k]: 1 }, hot), p = [-1, -1, -1];
  for (const r of o) { const all = Array.from({ length: 20 }, (_, x) => ({ ...sv.best(p, r, x), x })), b = all.reduce((a, c) => c.v > a.v ? c : a); p[r] = C.mod(b.x - b.slip); }
  assert.equal(C.wins(p)[0]?.sym, k);
}

// 3. 出玉率。aim=目押しして毎回そろえる / easy=全部てきとうに止める(左から)
const G = +(process.argv[2] || 3e6);
const POS = {}; for (let i = 0; i < 8000; i++) { const p = [i % 20, (i / 20 | 0) % 20, i / 400 | 0], w = C.wins(p); if (!w.length && !C.eye(p)) POS.none ??= p; else if (w.length === 1) POS[w[0].sym] ??= p; }
for (const lv of C.LEVELS) for (const aim of [true, false]) {
  const rnd = rng(7), st = C.fresh(); let inn = 0, out = 0, seven = 0, bar = 0, normal = 0, replay = false;
  for (let g = 0; g < G; g++) {
    inn += 3; if (replay) out += 3; if (!st.bonus) normal++;
    const d = C.draw(lv, st, rnd); if (d.hit !== null) { st.carry = d.hit; d.hit === S.SEVEN ? seven++ : bar++; }
    let pos;
    if (aim || st.bonus) { const s = d.small ?? (st.carry !== null && d.hit === null ? st.carry : "none"); pos = POS[s]; }
    else { const sv = C.solver(C.wantOf(st, d.small), st.carry !== null); pos = [-1, -1, -1]; for (const r of [0, 1, 2]) { const x = rnd() * 20 | 0; pos[r] = C.mod(x - sv.best(pos, r, x).slip); } }
    const r = C.settle(st, pos); out += r.pay; replay = r.replay;
  }
  const rate = +(out / inn * 100).toFixed(1); console.log(lv.name, aim ? "目押し" : "適当", rate + "%", "合算 1/" + (normal / (seven + bar)).toFixed(0));
  if (G >= 1e6) { assert(Math.abs(normal / seven / lv.seven - 1) < 0.05 && Math.abs(normal / bar / lv.bar - 1) < 0.05); assert(Math.abs(rate - (aim ? lv.rate : lv.easy)) < 0.6, "遊び方に書いた出玉率とずれている"); }
}
console.log("OK");
