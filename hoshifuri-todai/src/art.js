// 絵柄(すべて新しく描いたSVG)。添字は Core.S と同じ
const ART = [
  // 流れ星
  `<path d="M14 82L58 22l16 34z" fill="#ffb59c"/><path d="M4 66L56 24l10 20z" fill="#ffd9a0"/><path d="M34 88l34-50 12 20z" fill="#f2805f"/><path d="M76 8l10 19 21 2-15 15 5 21-20-9-19 11 3-22-16-14 21-4z" fill="#d6281f"/><path d="M76 8l10 19 21 2-15 15-16-7z" fill="#ff6a4d"/><path d="M76 20l5 11 12 1-9 8 3 12-11-6-10 6 2-12-9-8 12-1z" fill="#fff2a8"/>`,
  // 小舟
  `<path d="M58 8v54" stroke="#3b241d" stroke-width="5" stroke-linecap="round"/><path d="M63 10c26 12 34 30 35 47H63z" fill="#0f6a72"/><path d="M63 10c10 14 13 30 12 47H63z" fill="#3a9c9a"/><path d="M53 18c-18 11-25 25-26 39h26z" fill="#8ccdbd"/><path d="M12 62h96L92 84H30z" fill="#3b241d"/><path d="M12 62h96l-6 8H18z" fill="#d6432f"/>`,
  // 波
  `<path d="M8 76c0-38 24-62 54-60 24 2 38 18 36 34-2 13-16 17-24 9-6-6-2-15 6-15-12-10-30 0-28 18 1 10 8 14 14 14z" fill="#2f7fc1"/><path d="M8 76c0-38 24-62 54-60-22 8-32 28-28 60z" fill="#82bdec"/><path d="M98 50c-2 13-16 17-24 9-6-6-2-15 6-15 2 8 10 12 18 6z" fill="#dff0fb"/><path d="M6 78c14-9 22-9 34 0s24 9 36 0 24-9 38 0" fill="none" stroke="#1b5a94" stroke-width="7" stroke-linecap="round"/>`,
  // 小魚
  `<path d="M90 45l24-20c-5 14-5 26 0 40z" fill="#c98a12"/><path d="M6 46c14-26 62-34 88-1-24 34-74 28-88 1z" fill="#f0b429"/><path d="M6 46c24 12 62 12 88-1-24 34-74 28-88 1z" fill="#d9941a"/><path d="M46 21c8-12 22-12 30-8-3 6-5 10-4 16z" fill="#c98a12"/><path d="M48 25c9 12 9 28 0 41M64 25c8 12 8 26 0 39" stroke="#fff3cf" stroke-width="5" fill="none" stroke-linecap="round"/><circle cx="27" cy="39" r="7" fill="#fff"/><circle cx="26" cy="40" r="4" fill="#3b241d"/>`,
  // カニ
  `<path d="M26 62L10 72M28 70L16 84M94 62l16 10M92 70l12 14M38 40L24 28M82 40l14-12" stroke="#b9486f" stroke-width="6" stroke-linecap="round"/><path d="M26 32C8 28 8 8 24 4c-2 8 2 10 6 12 2-4 6-6 10-6 2 12-4 20-14 22zM94 32c18-4 18-24 2-28 2 8-2 10-6 12-2-4-6-6-10-6-2 12 4 20 14 22z" fill="#e56a92"/><ellipse cx="60" cy="58" rx="36" ry="25" fill="#e56a92"/><path d="M24 60c8 30 64 30 72 0-14 14-58 14-72 0z" fill="#b9486f"/><path d="M50 38V26M70 38V26" stroke="#b9486f" stroke-width="5"/><circle cx="50" cy="24" r="7" fill="#fff"/><circle cx="70" cy="24" r="7" fill="#fff"/><circle cx="51" cy="24" r="3.5" fill="#3b241d"/><circle cx="69" cy="24" r="3.5" fill="#3b241d"/><path d="M52 56q8 8 16 0" stroke="#7c2748" stroke-width="4" fill="none" stroke-linecap="round"/>`,
  // 貝(はずれ)
  `<path d="M60 76C34 70 24 50 32 32c8-16 48-16 56 0 8 18-2 38-28 44z" fill="#cfc8bb"/><path d="M60 74L42 30M60 74V24M60 74l18-44" stroke="#a79f92" stroke-width="4" stroke-linecap="round"/><path d="M48 74h24l-4 8H52z" fill="#a79f92"/>`,
].map(s => `data:image/svg+xml,` + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 90" width="480" height="360">${s}</svg>`));
