// node build.js → dist/トモル.html(1ファイル完結)
// 使っている文字だけのフォントを Google Fonts から取り、埋め込む。文字が変わらなければ fonts/ を再利用
const fs = require("fs"), path = require("path"), { execFileSync } = require("child_process");
const at = p => path.join(__dirname, p), rd = p => fs.readFileSync(at(p), "utf8");
const js = ["core", "art", "sound", "game"].map(f => rd(`src/${f}.js`)).join("\n"), html = rd("src/index.html");
const text = [...new Set(html + js + "0123456789")].filter(c => c > " ").sort().join("");
const get = (url, ...a) => execFileSync("curl", ["-sSf", "-G", "-A", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36", ...a, url], { maxBuffer: 1e8 });
fs.mkdirSync(at("fonts"), { recursive: true }); fs.mkdirSync(at("dist"), { recursive: true });
const stamp = at("fonts/chars.txt"), same = fs.existsSync(stamp) && fs.readFileSync(stamp, "utf8") === text;
const css = [["Zen Kaku Gothic New", 500], ["Zen Kaku Gothic New", 700], ["Zen Kaku Gothic New", 900]].map(([fam, w]) => {
  const f = at(`fonts/${fam.replace(/ /g, "")}-${w}.woff2`);
  if (!same || !fs.existsSync(f)) {
    const c = get(`https://fonts.googleapis.com/css2?family=${fam.replace(/ /g, "+")}:wght@${w}`, "--data-urlencode", "text=" + text).toString();
    const u = [...c.matchAll(/url\((.*?)\)/g)]; if (u.length !== 1) throw Error(`${fam}: フォントが ${u.length} 個に分かれて返った`);
    fs.writeFileSync(f, get(u[0][1]));
  }
  return `@font-face{font-family:"${fam}";font-weight:${w};src:url(data:font/woff2;base64,${fs.readFileSync(f).toString("base64")}) format("woff2")}`;
}).join("\n");
fs.writeFileSync(stamp, text);
const out = html.replace("/*FONTS*/", () => css).replace("/*CSS*/", () => rd("src/style.css")).replace("/*JS*/", () => js);
fs.writeFileSync(at("dist/トモル.html"), out); console.log((out.length / 1024).toFixed(0) + "KB");
