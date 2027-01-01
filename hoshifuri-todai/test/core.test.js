// node test/core.test.js
const C = require("../src/core.js"), { S } = C, assert = require("assert");
const rng = seed => () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ seed >>> 15, 1 | seed); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
const ORD = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
const play = (sv, ord, press) => { const p = [-1, -1, -1]; for (const r of ord) p[r] = C.mod(press[r] - sv.best(p, r, press[r]).slip); return p; };

// 1. 全6通りの押し順 x 全8,000通りの押す位置で、役どおりの結果になる
const t0 = Date.now(), ms = [];
for (const [name, want] of [["はずれ", {}], ["波", { [S.WAVE]: 1 }], ["小魚", { [S.FISH]: 1 }], ["カニ", { [S.CRAB]: 1 }], ["流れ星", { [S.STAR]: 1 }], ["小舟", { [S.BOAT]: 1 }]]) {
  const t = Date.now(), sv = C.solver(want); sv.value([-1, -1, -1]); ms.push(Date.now() - t);
  let hit = 0, n = 0;
  for (const o of ORD) for (let i = 0; i < 8000; i++) {
    const w = C.wins(play(sv, o, [i % 20, (i / 20 | 0) % 20, i / 400 | 0]));
    assert(w.every(x => x.sym in want), name + ": 違う絵柄がそろった"); n++; if (w.length) hit++;
  }
  console.log(name, "そろう割合", (hit / n * 100).toFixed(1) + "%");
  if (name === "はずれ") assert.equal(hit, 0);
  if (["波", "小魚", "カニ"].includes(name)) assert.equal(hit, n);
}
console.log("制御表の計算 ms", ms.join(" "), "/ 計", Date.now() - t0);

// 2. ボーナスは、目押しすれば必ずそろえられる(どの押し順でも)
for (const k of [S.STAR, S.BOAT]) for (const o of ORD) {
  const sv = C.solver({ [k]: 1 }), p = [-1, -1, -1];
  for (const r of o) { let b = null; for (let x = 0; x < 20; x++) { const c = sv.best(p, r, x); if (!b || c.v > b.v) b = { ...c, x }; } p[r] = C.mod(b.x - b.slip); }
  assert.equal(C.wins(p)[0]?.sym, k);
}

// 3. 出玉率(ボーナスは次のゲームで必ずそろえる打ち方)
const G = +(process.argv[2] || 3e6);
for (const t of C.TIDES) {
  const rnd = rng(7), st = C.fresh(); let inn = 0, out = 0, star = 0, boat = 0, normal = 0, replay = false;
  const got = { 0: [], 1: [] };
  for (let g = 0; g < G; g++) {
    if (!replay) inn += 3; else { inn += 3; out += 3; }
    replay = false;
    const inBonus = !!st.bonus; if (!inBonus) normal++;
    const d = C.draw(t, st, rnd); if (d.hit !== null) { st.carry = d.hit; d.hit === S.STAR ? star++ : boat++; }
    // 抽選で決まった絵柄をそのままそろえたものとして計算。当選ゲームではそろえない
    const sym = d.small !== null ? d.small : st.carry !== null && d.hit === null ? st.carry : null;
    const pos = POS(sym), r = C.settle(st, pos); out += r.pay; replay = r.replay; if (r.end) got[r.end.sym].push(r.end.got);
  }
  console.log(t.name, "出玉率", (out / inn * 100).toFixed(2) + "%", "流星 1/" + (normal / star).toFixed(0), "小舟 1/" + (normal / boat).toFixed(0), "合算 1/" + (normal / (star + boat)).toFixed(0), "純増", got[0][0], got[1][0]);
  assert(Math.abs(normal / star / t.star - 1) < 0.05 && Math.abs(normal / boat / t.boat - 1) < 0.05);
}
function POS(sym) { POS.m ??= {}; return POS.m[sym] ??= (() => { for (let i = 0; i < 8000; i++) { const p = [i % 20, (i / 20 | 0) % 20, i / 400 | 0], w = C.wins(p); if (sym === null ? !w.length : w.length === 1 && w[0].sym === sym) return p; } })(); }
console.log("OK");
