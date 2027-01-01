// 効果音と曲。録音素材は使わず、その場で合成する(曲もオリジナル)
const Sound = (() => {
  let ctx, out, noise, vol = 0.6, mute = false, timer = null, next = 0, step = 0, tune = null;
  const level = () => mute ? 0 : vol * vol * 0.9;
  function wake() {
    if (!ctx) {
      const A = window.AudioContext || window.webkitAudioContext; if (!A) return false;
      ctx = new A(); const comp = ctx.createDynamicsCompressor(); out = ctx.createGain(); out.gain.value = level();
      out.connect(comp).connect(ctx.destination);
      noise = ctx.createBuffer(1, ctx.sampleRate, ctx.sampleRate); const d = noise.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    }
    if (ctx.state === "suspended" && !document.hidden) ctx.resume().catch(() => {});
    return true;
  }
  const hz = m => 440 * 2 ** ((m - 69) / 12);
  function tone(m, at, len, v = 0.2, type = "triangle", bend = 0) {
    const t = ctx.currentTime + at, o = ctx.createOscillator(), g = ctx.createGain();
    o.type = type; o.frequency.setValueAtTime(hz(m), t); if (bend) o.frequency.exponentialRampToValueAtTime(hz(m + bend), t + len);
    g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(v, t + 0.006); g.gain.exponentialRampToValueAtTime(0.0008, t + len);
    o.connect(g).connect(out); o.start(t); o.stop(t + len + 0.02);
  }
  function hiss(at, len, v, f0, f1 = f0, q = 1) {
    const t = ctx.currentTime + at, s = ctx.createBufferSource(), f = ctx.createBiquadFilter(), g = ctx.createGain();
    s.buffer = noise; s.loop = true; f.type = "bandpass"; f.Q.value = q; f.frequency.setValueAtTime(f0, t); f.frequency.exponentialRampToValueAtTime(f1, t + len);
    g.gain.setValueAtTime(v, t); g.gain.exponentialRampToValueAtTime(0.0008, t + len); s.connect(f).connect(g).connect(out); s.start(t); s.stop(t + len);
  }
  const bell = (m, at, v = 0.2) => { tone(m, at, 1.6, v, "sine"); tone(m + 19.02, at, 0.7, v * 0.35, "sine"); tone(m + 31.5, at, 0.25, v * 0.2, "sine"); };
  const FX = {
    lever() { tone(45, 0, 0.14, 0.5, "sine", -12); hiss(0, 0.05, 0.3, 1800); hiss(0.05, 0.3, 0.06, 500, 1600); },
    stop(i) { tone(64 + i * 2, 0, 0.07, 0.3, "triangle", -9); hiss(0, 0.03, 0.35, 2600); },
    replay() { [74, 81, 74, 81].forEach((m, i) => tone(m, i * 0.08, 0.14, 0.16)); },
    grape() { [76, 81, 79, 84].forEach((m, i) => tone(m, i * 0.07, 0.16, 0.2)); },
    lemon() { [72, 79, 77, 84, 88, 91].forEach((m, i) => tone(m, i * 0.08, 0.22, 0.2)); },
    reach() { [0, 0.13, 0.26].forEach((t, i) => { tone(67 + i * 5, t, 0.16, 0.24, "triangle", 2); tone(79 + i * 5, t, 0.1, 0.08, "sine"); }); hiss(0, 0.45, 0.1, 600, 4200, 0.9); },
    lamp(bow) { hiss(0, 0.9, 0.08, 900, 5000, 0.7); [[74, 0], [81, 0.11], [79, 0.3], [86, 0.41]].forEach(([m, t]) => bell(m, t, 0.26)); if (bow) [88, 91, 93, 98, 103].forEach((m, i) => bell(m, 0.7 + i * 0.09, 0.16)); },
    start() { [62, 66, 69, 74, 73, 76, 81].forEach((m, i) => { tone(m, i * 0.11, 0.35, 0.22); tone(m - 12, i * 0.11, 0.35, 0.16, "sine"); }); },
    end() { [81, 78, 76, 74].forEach((m, i) => bell(m, i * 0.2, 0.2)); },
    coin() { bell(91, 0, 0.1); },
  };
  // 曲: [メロディ, ベース]。1文字ぶん=8分音符、0=休み
  const TUNES = {
    seven: { beat: 0.19,
      a: [74, 0, 78, 81, 0, 79, 78, 0, 76, 0, 79, 83, 0, 81, 79, 0, 78, 78, 0, 74, 76, 0, 78, 79, 81, 0, 0, 85, 83, 0, 81, 0, 86, 0, 85, 83, 0, 81, 83, 0, 79, 0, 78, 76, 0, 78, 79, 0, 78, 0, 74, 71, 0, 74, 76, 78, 76, 0, 73, 76, 74, 0, 0, 0],
      b: [50, 57, 62, 57, 50, 57, 62, 57, 52, 59, 64, 59, 52, 59, 64, 59, 47, 54, 59, 54, 47, 54, 59, 54, 45, 52, 57, 52, 45, 52, 57, 52, 50, 57, 62, 57, 47, 54, 59, 54, 43, 50, 55, 50, 43, 50, 55, 50, 47, 54, 59, 54, 47, 54, 59, 54, 45, 52, 57, 52, 50, 57, 62, 50] },
    bar: { beat: 0.22,
      a: [72, 0, 0, 76, 0, 74, 72, 0, 69, 67, 0, 0, 69, 0, 72, 74, 0, 72, 76, 0, 0, 0, 0, 0, 77, 0, 0, 76, 0, 74, 76, 0, 72, 69, 0, 0, 71, 0, 74, 77, 0, 74, 72, 0, 0, 0, 0, 0],
      b: [48, 0, 55, 0, 60, 0, 45, 0, 52, 0, 57, 0, 41, 0, 48, 0, 53, 0, 48, 0, 55, 0, 60, 0, 41, 0, 48, 0, 53, 0, 45, 0, 52, 0, 57, 0, 43, 0, 50, 0, 55, 0, 48, 0, 55, 0, 48, 0] },
  };
  function tick() {
    if (!tune || ctx.state !== "running") return;
    if (next < ctx.currentTime) next = ctx.currentTime + 0.05;
    while (next < ctx.currentTime + 0.25) {
      const i = step++ % tune.a.length, at = next - ctx.currentTime;
      if (tune.a[i]) { tone(tune.a[i], at, tune.beat * 1.9, 0.13); tone(tune.a[i] + 12, at, tune.beat, 0.035, "sine"); }
      if (tune.b[i]) tone(tune.b[i], at, tune.beat * 1.6, 0.15, "sine");
      if (i % 2) hiss(at, 0.03, 0.05, 6000);
      next += tune.beat;
    }
  }
  return {
    wake,
    play(name, arg) { if (wake()) FX[name](arg); },
    music(name) { clearInterval(timer); tune = name ? TUNES[name] : null; if (tune && wake()) { step = 0; next = ctx.currentTime + 0.95; timer = setInterval(tick, 60); } },
    set(v, m) { vol = v; mute = m; if (out) out.gain.setTargetAtTime(level(), ctx.currentTime, 0.02); },
    hide(h) { if (ctx) (h ? ctx.suspend() : ctx.resume()).catch(() => {}); },
    get playing() { return !!tune; },
    get ctx() { return ctx; }, get out() { return out; },
  };
})();
