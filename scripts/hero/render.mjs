// Draws docs/hero.png (the README's picture, at twice its size) and docs/social-preview.png (the
// preview when a link to the website is shared, 1280 × 640) from card.html, which lays the app's
// own screenshots next to the name and the claim. Run after new screenshots (bun run screenshots):
//   bun scripts/hero/render.mjs
import { chromium } from "playwright";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const docs = join(here, "../../docs");
const b = await chromium.launch();
const jobs = [
  [
    "social-preview.png",
    1280,
    640,
    {
      gap: "40px",
      pad: "64px",
      tw: "470px",
      brand: "30px",
      h1: "50px",
      p: "20px",
      code: "15px",
      sw: "820px",
      st: "70px",
      bw: "250px",
      bt: "150px",
      br: "-10px",
    },
  ],
  [
    "hero.png",
    1600,
    800,
    {
      gap: "56px",
      pad: "80px",
      tw: "560px",
      brand: "36px",
      h1: "60px",
      p: "23px",
      code: "17px",
      sw: "1000px",
      st: "90px",
      bw: "300px",
      bt: "190px",
      br: "-10px",
    },
  ],
];
for (const [name, w, h, v] of jobs) {
  const p = await b.newPage({
    viewport: { width: w, height: h },
    deviceScaleFactor: name === "hero.png" ? 2 : 1,
  });
  await p.goto(`file://${join(here, "card.html")}`);
  await p.evaluate(
    ([w, h, v]) => {
      const s = document.documentElement.style;
      s.setProperty("--w", w + "px");
      s.setProperty("--h", h + "px");
      for (const [k, x] of Object.entries(v)) s.setProperty("--" + k, x);
    },
    [w, h, v],
  );
  await p.waitForTimeout(300);
  await p.screenshot({ path: join(docs, name) });
}
await b.close();
