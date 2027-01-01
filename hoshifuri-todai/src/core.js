// ほしふり灯台: 抽選・リール制御・払い出し。画面に依存しない部分。
// 絵柄、リール配列、確率、払い出しはすべてこのゲームのために新しく決めたもの。
const Core = (() => {
  const S = { STAR: 0, BOAT: 1, WAVE: 2, FISH: 3, CRAB: 4, SHELL: 5 };
  const N = 20;        // 1リールのコマ数
  const SLIP = 4;      // 停止ボタンを押してからすべる最大コマ数
  const BET = 3;
  // 下の文字: S=流れ星 B=小舟 W=波 F=小魚 C=カニ o=貝(はずれ)
  const STRIPS = /*STRIPS*/["FSoWCFBoWCFSFWCFBoWC", "BoWFCSoWFCBFWSCoFWFC", "WFCoSWFCoFWBCSFWoCBF"]/*END*/.map(s => [...s].map(c => "SBWFCo".indexOf(c)));
  // 有効ライン 5本(0=上段 1=中段 2=下段)
  const LINES = [[1, 1, 1], [0, 0, 0], [2, 2, 2], [0, 1, 2], [2, 1, 0]];
  const PAY = { [S.STAR]: 0, [S.BOAT]: 0, [S.WAVE]: 0, [S.FISH]: 6, [S.CRAB]: 12 };
  const BONUS = {
    [S.STAR]: { games: 18, name: "流星ボーナス" },
    [S.BOAT]: { games: 7, name: "小舟ボーナス" },
  };
  const BONUS_PAY = 15;   // ボーナス中は小魚がそろうたび15枚

  // 潮(出やすさ)。数字は「何ゲームに1回」
  const TIDES = [
    { id: "ko", name: "小潮", star: 330, boat: 470, rate: 94.6 },
    { id: "waka", name: "若潮", star: 305, boat: 410, rate: 97.1 },
    { id: "naka", name: "中潮", star: 280, boat: 350, rate: 100.1 },
    { id: "oh", name: "大潮", star: 250, boat: 280, rate: 104.6 },
  ];
  const SMALL = { wave: 1 / 7.4, fish: 1 / 4.5, crab: 1 / 48 };
  const CRAB_BONUS = { star: 0.08, boat: 0.06 };   // カニと同時にボーナスが当たる割合

  const mod = n => ((n % N) + N) % N;
  // pos は「中段に見えているコマの番号」。上段は pos-1、下段は pos+1
  const sym = (r, pos, row) => STRIPS[r][mod(pos + row - 1)];
  const grid = p => p.map((x, r) => [0, 1, 2].map(row => sym(r, x, row)));

  function wins(p) {
    const out = [];
    LINES.forEach((l, i) => {
      const a = sym(0, p[0], l[0]);
      if (a !== S.SHELL && a === sym(1, p[1], l[1]) && a === sym(2, p[2], l[2])) out.push({ line: i, sym: a });
    });
    return out;
  }

  // ---- リール制御 ----
  // want = {絵柄: 重み}。want にない絵柄は絶対にそろえない。
  // 残りのリールをどの順・どの位置で止められても大丈夫な止め方だけを選び、
  // その中で want の絵柄が最もそろいやすいものを選ぶ。
  const BAD = -1e6;
  const caches = new Map();
  function solver(want) {
    const key = JSON.stringify(want);
    if (caches.has(key)) return caches.get(key);
    const memo = new Map();
    const score = p => {
      const w = wins(p);
      if (!w.length) return 0;
      // 2種類以上の同時そろいは出さない
      if (w.some(x => !(x.sym in want) || x.sym !== w[0].sym)) return BAD;
      return want[w[0].sym];
    };
    // 止まっていないリールは -1
    function value(p) {
      const id = (p[0] + 1) * 441 + (p[1] + 1) * 21 + p[2] + 1;
      if (memo.has(id)) return memo.get(id);
      const rest = [0, 1, 2].filter(r => p[r] < 0);
      let v;
      if (!rest.length) v = score(p);
      else {
        let sum = 0, min = Infinity;
        for (const r of rest) for (let press = 0; press < N; press++) {
          const b = best(p, r, press).v;
          sum += b; if (b < min) min = b;
        }
        v = min < -1000 ? BAD : sum / (rest.length * N) + min * 2;
      }
      memo.set(id, v);
      return v;
    }
    // リールは番号の小さい方へ流れる(上から下に動いて見える)
    function best(p, r, press, max = SLIP) {
      let v = -Infinity, slip = 0;
      for (let s = 0; s <= max; s++) {
        const q = p.slice(); q[r] = mod(press - s);
        const x = value(q);
        if (x > v + 1e-9) { v = x; slip = s; }
      }
      return { v, slip };
    }
    const o = { best, value };
    caches.set(key, o);
    return o;
  }

  // ---- ゲームの状態 ----
  // state.carry: 当たったがまだそろえていないボーナス / state.bonus: 消化中のボーナス
  const fresh = () => ({ carry: null, bonus: null });

  function draw(tide, state, rnd) {
    if (state.bonus) return { small: S.FISH, hit: null };
    const x = rnd();
    const a = SMALL.crab, b = a + SMALL.wave, c = b + SMALL.fish;
    let small = x < a ? S.CRAB : x < b ? S.WAVE : x < c ? S.FISH : null, hit = null;
    if (state.carry === null) {
      const y = rnd();
      if (small === S.CRAB) hit = y < CRAB_BONUS.star ? S.STAR : y < CRAB_BONUS.star + CRAB_BONUS.boat ? S.BOAT : null;
      else if (small === null) {
        // 小役のないゲームの抽選。カニ同時当選ぶんを引き、合計が表の確率になるようにする
        const none = 1 - c;
        const ps = (1 / tide.star - a * CRAB_BONUS.star) / none;
        const pb = (1 / tide.boat - a * CRAB_BONUS.boat) / none;
        hit = y < ps ? S.STAR : y < ps + pb ? S.BOAT : null;
      }
    }
    return { small, hit };
  }

  function wantOf(state, small) {
    const w = {};
    if (small !== null) w[small] = 1;
    else if (state.carry !== null) w[state.carry] = 1;
    return w;
  }

  // 3リールが止まったあとの処理。state を更新して結果を返す
  function settle(state, pos) {
    const w = wins(pos), s = w.length ? w[0].sym : null;
    const r = { wins: w, sym: s, pay: 0, replay: false, start: null, end: null };
    if (state.bonus) {
      if (s === S.FISH) r.pay = BONUS_PAY;
      state.bonus.got += r.pay - BET;
      if (--state.bonus.left <= 0) { r.end = state.bonus; state.bonus = null; }
    } else if (s === S.STAR || s === S.BOAT) {
      state.carry = null;
      state.bonus = { sym: s, left: BONUS[s].games, got: 0 };
      r.start = s;
    } else if (s === S.WAVE) r.replay = true;
    else if (s !== null) r.pay = PAY[s];
    return r;
  }

  return { S, N, SLIP, BET, STRIPS, LINES, PAY, BONUS, BONUS_PAY, TIDES, SMALL, CRAB_BONUS, mod, sym, grid, wins, solver, fresh, draw, wantOf, settle };
})();
if (typeof module !== "undefined") module.exports = Core;
