// 絵柄(すべてこのゲームのために描いたSVG)。添字は Core.S と同じ
const ART = [
  // 7
  `<path d="M22 8h78v17L70 84H42l27-53H22z" fill="#a3140f" transform="translate(5 4)"/><path d="M22 8h78v17L70 84H42l27-53H22z" fill="#ff3b2f"/><path d="M22 8h78v8H22z" fill="#ff8a75"/>`,
  // BAR
  `<rect x="9" y="23" width="102" height="52" rx="12" fill="#07080a"/><rect x="9" y="18" width="102" height="52" rx="12" fill="#23252d"/><path d="M21 18h78a12 12 0 0112 12H9a12 12 0 0112-12z" fill="#4a4e5c"/><path d="M23 32h10a6 6 0 010 12H23zM23 44h11a6.5 6.5 0 010 13H23zM50 57l10-25 10 25M54 49h12M80 57V32h9a6.5 6.5 0 010 13h-9M88 45l8 12" fill="none" stroke="#fff" stroke-width="6" stroke-linejoin="round" stroke-linecap="round"/>`,
  // リプレイ
  `<path d="M37 37A24 24 0 0178 30M83 53A24 24 0 0142 60" fill="none" stroke="#1f7bff" stroke-width="12"/><path d="M90 16v26H64zM30 74V48h26z" fill="#1f7bff"/>`,
  // ブドウ
  `<path d="M60 22c0-8 4-13 11-16" stroke="#2c7a3f" stroke-width="6" stroke-linecap="round" fill="none"/><path d="M58 20C46 20 36 15 32 5c13-3 24 3 26 15z" fill="#37a853"/>${[[38, 32], [60, 30], [82, 32], [49, 49], [71, 49], [60, 66]].map(([x, y]) => `<circle cx="${x}" cy="${y + 4}" r="14" fill="#4d1f9e"/><circle cx="${x}" cy="${y + 2}" r="13" fill="#7c3aed"/><circle cx="${x - 4}" cy="${y - 2}" r="4" fill="#c4a5ff"/>`).join("")}`,
  // レモン
  `<path d="M14 52c6-3 8-8 12-14 14-20 50-22 66-2 5 6 6 9 13 12-5 5-7 9-11 15-14 20-52 20-67 1-4-5-7-9-13-12z" fill="#e0a800"/><path d="M14 50c6-3 8-8 12-14 14-18 50-20 66-2 5 6 6 9 13 12-7 4-9 6-13 11-16 17-50 17-65 2-4-4-7-7-13-9z" fill="#ffd21f"/><path d="M36 36c8-9 20-11 30-9" stroke="#fff6b8" stroke-width="6" stroke-linecap="round" fill="none"/><path d="M82 22c2-10 11-16 23-14-1 11-11 17-23 14z" fill="#37a853"/>`,
  // ダイヤ
  `<path d="M38 20h44l18 20-40 42-40-42z" fill="#b9c2d0"/><path d="M38 20h44l-9 20H47zM47 40h26L60 82z" fill="#dfe5ee"/><path d="M38 20L20 40h27zM73 40L60 82l40-42z" fill="#98a3b5"/>`,
].map(s => `data:image/svg+xml,` + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 90" width="480" height="360">${s}</svg>`));
