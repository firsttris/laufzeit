// Draws docs/social-preview.png (the preview when a link to the website is shared, 1280 × 640) from
// card.html, which lays the app's own screenshots next to the name and the claim. Run after new
// screenshots (bun run screenshots):
//   bun scripts/hero/render.mjs
import { chromium } from "@playwright/test";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const docs = join(here, "../../docs");
const b = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined });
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
      bw: "480px",
      bt: "250px",
      br: "-20px",
    },
  ],
];
for (const [name, w, h, v] of jobs) {
  const p = await b.newPage({
    viewport: { width: w, height: h },
    deviceScaleFactor: 1,
  });
  await p.goto(`file://${join(here, "card.html")}`);
  await p.evaluate(
    ([w, h, v]) => {
      const s = document.documentElement.style;
      s.setProperty("--w", `${w}px`);
      s.setProperty("--h", `${h}px`);
      for (const [k, x] of Object.entries(v)) s.setProperty(`--${k}`, x);
    },
    [w, h, v],
  );
  await p.waitForTimeout(300);
  await p.screenshot({ path: join(docs, name) });
}
await b.close();
