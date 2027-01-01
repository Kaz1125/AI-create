// トモル: 抽選・リール制御・払い出し。画面に依存しない部分。
// 絵柄、リール配列、確率、払い出しはすべてこのゲームのために新しく決めたもの。
const Core = (() => {
  const S = { SEVEN: 0, BAR: 1, REPLAY: 2, GRAPE: 3, LEMON: 4, GEM: 5 };
  const N = 20;        // 1リールのコマ数
  const SLIP = 4;      // 停止ボタンを押してからすべる最大コマ数
  const BET = 3;
  // 下の文字: 7 B=BAR R=リプレイ G=ブドウ L=レモン o=ダイヤ
  const STRIPS = /*STRIPS*/["7GRLBGoRoLG7RBGoLRoG", "oGLRBG7oRLGBoRGLGoR7", "GLG7RLoGoRGBoLRG7oBR"]/*END*/.map(s => [...s].map(c => "7BRGLo".indexOf(c)));
  // 有効ライン 5本(0=上段 1=中段 2=下段)
  const LINES = [[1, 1, 1], [0, 0, 0], [2, 2, 2], [0, 1, 2], [2, 1, 0]];
  const PAY = { [S.SEVEN]: 0, [S.BAR]: 0, [S.REPLAY]: 0, [S.GRAPE]: 6, [S.LEMON]: 12 };
  const BONUS = {
    [S.SEVEN]: { games: 18, name: "7ボーナス" },
    [S.BAR]: { games: 7, name: "BARボーナス" },
  };
  const BONUS_PAY = 15;   // ボーナス中はブドウがそろうたび15枚

  // 設定(出やすさ)。数字は「何ゲームに1回」。rate=目押しした場合、easy=適当に止めた場合の出玉率(test/core.test.js)
  const LEVELS = [
    { name: "設定1", seven: 330, bar: 470, rate: 94.6, easy: 91 },
    { name: "設定2", seven: 305, bar: 410, rate: 97.1, easy: 93.4 },
    { name: "設定3", seven: 280, bar: 350, rate: 100.1, easy: 96.2 },
    { name: "設定4", seven: 250, bar: 280, rate: 104.6, easy: 100.5 },
  ];
  const SMALL = { replay: 1 / 7.4, grape: 1 / 4.5, lemon: 1 / 48 };
  const LEMON_BONUS = { seven: 0.08, bar: 0.06 };   // レモンと同時にボーナスが当たる割合

  const mod = n => ((n % N) + N) % N;
  // pos は「中段に見えているコマの番号」。上段は pos-1、下段は pos+1
  const sym = (r, pos, row) => STRIPS[r][mod(pos + row - 1)];
  const grid = p => p.map((x, r) => [0, 1, 2].map(row => sym(r, x, row)));

  function wins(p) {
    const out = [];
    LINES.forEach((l, i) => {
      const a = sym(0, p[0], l[0]);
      if (a !== S.GEM && a === sym(1, p[1], l[1]) && a === sym(2, p[2], l[2])) out.push({ line: i, sym: a });
    });
    return out;
  }

  // リーチ目: 7とBARが混ざって一直線、またはダイヤが一直線。ボーナスが当たっている時にしか止まらない
  function eye(p) {
    for (const l of LINES) {
      const a = l.map((row, r) => sym(r, p[r], row));
      if (a.every(x => x === S.GEM)) return "gem";
      if (a.every(x => x <= S.BAR) && a.some(x => x !== a[0])) return "mix";
    }
    return null;
  }
  // リーチ: 2つ止まった時点で、同じボーナス絵柄が一直線。p の -1 は回転中
  function reach(p) {
    const on = [0, 1, 2].filter(r => p[r] >= 0);
    if (on.length !== 2) return [];
    return LINES.map((l, i) => ({ line: i, sym: sym(on[0], p[on[0]], l[on[0]]), b: sym(on[1], p[on[1]], l[on[1]]) })).filter(x => x.sym <= S.BAR && x.sym === x.b);
  }

  // ---- リール制御 ----
  // want = {絵柄: 重み}。want にない絵柄は絶対にそろえない。hot(当選中)でなければリーチ目も出さない。
  // 残りのリールをどの順・どの位置で止められても大丈夫な止め方だけを選び、
  // その中で want の絵柄が最もそろいやすいものを選ぶ。
  const BAD = -1e6;
  const caches = new Map();
  function solver(want, hot = false) {
    const key = JSON.stringify(want) + hot;
    if (caches.has(key)) return caches.get(key);
    const memo = new Map();
    const score = p => {
      const w = wins(p), e = eye(p);
      if (e && !hot) return BAD;
      if (!w.length) return 0;   // リーチ目はねらって出さず、自然に止まった時だけ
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

  function draw(lv, state, rnd) {
    if (state.bonus) return { small: S.GRAPE, hit: null };
    const x = rnd();
    const a = SMALL.lemon, b = a + SMALL.replay, c = b + SMALL.grape;
    let small = x < a ? S.LEMON : x < b ? S.REPLAY : x < c ? S.GRAPE : null, hit = null;
    if (state.carry === null) {
      const y = rnd();
      if (small === S.LEMON) hit = y < LEMON_BONUS.seven ? S.SEVEN : y < LEMON_BONUS.seven + LEMON_BONUS.bar ? S.BAR : null;
      else if (small === null) {
        // 小役のないゲームの抽選。レモン同時当選ぶんを引き、合計が表の確率になるようにする
        const none = 1 - c;
        const ps = (1 / lv.seven - a * LEMON_BONUS.seven) / none;
        const pb = (1 / lv.bar - a * LEMON_BONUS.bar) / none;
        hit = y < ps ? S.SEVEN : y < ps + pb ? S.BAR : null;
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
      if (s === S.GRAPE) r.pay = BONUS_PAY;
      state.bonus.got += r.pay - BET;
      if (--state.bonus.left <= 0) { r.end = state.bonus; state.bonus = null; }
    } else if (s === S.SEVEN || s === S.BAR) {
      state.carry = null;
      state.bonus = { sym: s, left: BONUS[s].games, got: 0 };
      r.start = s;
    } else if (s === S.REPLAY) r.replay = true;
    else if (s !== null) r.pay = PAY[s];
    return r;
  }

  return { S, N, SLIP, BET, STRIPS, LINES, PAY, BONUS, BONUS_PAY, LEVELS, SMALL, LEMON_BONUS, mod, sym, grid, wins, eye, reach, solver, fresh, draw, wantOf, settle };
})();
if (typeof module !== "undefined") module.exports = Core;
