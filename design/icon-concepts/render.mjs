import { Resvg } from "@resvg/resvg-js";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";

const dir = process.argv[2];
const out = join(dir, "png");
mkdirSync(out, { recursive: true });
const concepts = [
  ["severed-ring", "1. Severed ring"],
  ["ember-eye", "2. Ember eye"],
  ["cast-out-shield", "3. Cast-out shield"],
];
const sizes = [16, 32, 64, 256];
const png = {};
for (const [name] of concepts) {
  const svg = readFileSync(join(dir, `${name}.svg`), "utf8");
  for (const size of [...sizes, 1024]) {
    const data = new Resvg(svg, { fitTo: { mode: "width", value: size } }).render().asPng();
    writeFileSync(join(out, `${name}-${size}.png`), data);
    png[`${name}-${size}`] = data.toString("base64");
  }
}

const img = (key, x, y, w, pixelated = false) =>
  `<image x="${x}" y="${y}" width="${w}" height="${w}" href="data:image/png;base64,${png[key]}"${pixelated ? ' image-rendering="optimizeSpeed"' : ""}/>`;
const label = (x, y, text, color, size = 14) =>
  `<text x="${x}" y="${y}" font-family="DejaVu Sans, sans-serif" font-size="${size}" fill="${color}">${text}</text>`;

const rowH = 300, top = 70, gap = 24, panelW = 16 + 32 + 64 + 256 + 128 + gap * 6;
const labelW = 190, width = labelW + panelW * 2, height = top + rowH * concepts.length;
const parts = [`<rect width="${width}" height="${height}" fill="#808080"/>`];
const themes = [["dark", "#1c1b1f", "#e8e2d6"], ["light", "#f3f3f3", "#222"]];
themes.forEach(([theme, bg, fg], t) => {
  const x0 = labelW + t * panelW;
  parts.push(`<rect x="${x0}" y="0" width="${panelW}" height="${height}" fill="${bg}"/>`);
  parts.push(label(x0 + gap, 28, `${theme} background: 16, 32, 64, 256 px at 1:1, then 16 px zoomed 8x`, fg, 13));
  concepts.forEach(([name], r) => {
    const y = top + r * rowH;
    let x = x0 + gap;
    for (const size of sizes) {
      parts.push(img(`${name}-${size}`, x, y + (256 - size) / 2, size));
      x += size + gap;
    }
    parts.push(img(`${name}-16`, x, y + 64, 128, true));
  });
});
concepts.forEach(([, title], r) => parts.push(label(16, top + r * rowH + 132, title, "#111", 16)));
const sheet = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">${parts.join("")}</svg>`;
writeFileSync(join(dir, "comparison.png"), new Resvg(sheet, { font: { loadSystemFonts: true } }).render().asPng());
console.log("ok", width, height);
