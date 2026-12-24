// Takes the screenshots in docs/ from the demo library (scripts/screenshots-demo.mjs), in English.
//   bun run screenshots (scripts/screenshots.sh builds the frontend and runs this script), or by hand:
//   bun run build && bun scripts/screenshots.mjs [docs] [--demo]
// --demo also makes demo.webp, the README's moving picture (needs ffmpeg).
// The frontend runs in a plain browser: a stand-in for Tauri's IPC answers its commands, and a small
// server here serves build/ and the demo covers. CHROMIUM_PATH picks another Chromium.

import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, normalize } from "node:path";
import { chromium } from "@playwright/test";
import { coverSvg, sceneSvg } from "./screenshots-art.mjs";
import { COVERS, demoData, installDemo } from "./screenshots-demo.mjs";

const DEMO = process.argv.includes("--demo");
const OUT = process.argv.slice(2).find((arg) => !arg.startsWith("--")) ?? "docs";
const BUILD = "build";
const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
};

// build/ as the app sees it, index.html for every other path (adapter-static's fallback), and the
// covers under /demo/artwork/<name>.svg.
const server = createServer(async (req, res) => {
  const path = decodeURIComponent(new URL(req.url, "http://localhost").pathname);
  const cover = path.match(/^\/demo\/artwork\/(.+)\.svg$/);
  const scene = path.match(/^\/demo\/artwork\/scene-(.+)-(\d+)\.svg$/);
  if (scene) {
    res.writeHead(200, { "content-type": TYPES[".svg"] });
    res.end(sceneSvg(scene[1], Number(scene[2])));
    return;
  }
  if (cover) {
    const known = COVERS[cover[1]];
    res.writeHead(known ? 200 : 404, { "content-type": TYPES[".svg"] });
    res.end(known ? coverSvg(cover[1], known) : "");
    return;
  }
  const file = join(BUILD, normalize(path).replace(/^(\.\.[/\\])+/, ""));
  const body = await readFile(file).catch(() => null);
  if (body) {
    res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" });
    res.end(body);
  } else {
    res.writeHead(200, { "content-type": TYPES[".html"] });
    res.end(await readFile(join(BUILD, "index.html")));
  }
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const base = `http://127.0.0.1:${server.address().port}`;

const { version } = JSON.parse(await readFile("package.json", "utf8"));
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined });
// The size of the app's window (src-tauri/tauri.conf.json is 1180×780), a little wider.
const context = await browser.newContext({
  viewport: { width: 1280, height: 800 },
  deviceScaleFactor: 1,
  locale: "en-US",
  timezoneId: "UTC",
  colorScheme: "dark",
  reducedMotion: "reduce",
});
// Nothing depends on the time of day; Date.now() is still fixed, so a picture never does.
const NOW = new Date("2026-06-15T12:00:00Z");
await context.addInitScript(installDemo, demoData(version, NOW));
const page = await context.newPage();
await page.clock.setFixedTime(NOW);

let problems = 0;
page.on("console", (msg) => {
  if (msg.type() === "warning" || msg.type() === "error") {
    problems++;
    console.log(`page ${msg.type()}: ${msg.text()}`);
  }
});
page.on("pageerror", (error) => {
  problems++;
  console.log(`page error: ${error.message}`);
});

/** Waits until the page is still and every image in view has loaded. */
async function settle() {
  await page.waitForLoadState("networkidle");
  await page.evaluate(async () => {
    await document.fonts.ready;
    const inView = [...document.images].filter((img) => {
      const box = img.getBoundingClientRect();
      return box.bottom > 0 && box.top < innerHeight && box.right > 0 && box.left < innerWidth && box.width > 0;
    });
    await Promise.all(inView.map((img) => img.decode().catch(() => {})));
  });
  await page.waitForTimeout(300);
}

async function shot(name) {
  await settle();
  await page.screenshot({ path: `${OUT}/screenshot-${name}.png`, animations: "disabled" });
  console.log("shot", name);
}

/** From the library to a game's page and through Big Picture, as demo.webp. */
async function demo() {
  const dir = await mkdtemp(join(tmpdir(), "laufzeit-demo-"));
  const frames = [];
  const frame = async (seconds) => {
    await settle();
    const file = join(dir, `${frames.length}.png`);
    await page.screenshot({ path: file, animations: "disabled" });
    frames.push(`file '${file}'\nduration ${seconds}`);
  };
  await page.goto(`${base}/`);
  await page.locator(".cover-hit").first().waitFor();
  await frame(1.8);
  const game = page.getByRole("button", { name: "Show details of Starfall Odyssey" }).first();
  await game.hover();
  await frame(0.6);
  await game.click();
  await page.getByRole("heading", { name: "About the game" }).waitFor();
  await frame(2);
  await page.getByRole("heading", { name: "About the game" }).scrollIntoViewIfNeeded();
  await frame(1.6);
  await page.keyboard.press("Escape");
  await nav("Statistics").click();
  await page.getByText("Most played").waitFor();
  await frame(1.8);
  await nav("Big Picture").click();
  await page.getByText("Cross a dying galaxy").waitFor();
  await frame(1.6);
  for (const key of ["ArrowRight", "ArrowRight", "ArrowRight", "ArrowRight", "ArrowDown", "ArrowRight"]) {
    await page.keyboard.press(key);
    await page.waitForTimeout(500);
    await frame(0.8);
  }
  await page.keyboard.press("Enter");
  await page.getByRole("heading", { name: "Quick settings" }).waitFor();
  await frame(2.2);
  const list = join(dir, "frames.txt");
  // ffmpeg ignores the last duration unless the picture is named once more.
  await writeFile(list, `${frames.join("\n")}\n${frames.at(-1).split("\n")[0]}\n`);
  const args = ["-f", "concat", "-safe", "0", "-i", list, "-vf", "scale=960:-1:flags=lanczos", "-fps_mode", "vfr"];
  execFileSync("ffmpeg", ["-v", "error", "-y", ...args, "-c:v", "libwebp_anim", "-q:v", "82", "-loop", "0", `${OUT}/demo.webp`]);
  await rm(dir, { recursive: true });
  console.log("demo", frames.length, "pictures");
}

// A sidebar entry, by its label (Downloads has its count after it).
const nav = (label) => page.locator("nav.sidebar").getByRole("button", { name: new RegExp(`^${label}\\b`) });

await page.goto(`${base}/`);
await page.getByRole("heading", { name: "Library" }).waitFor();
await page.locator(".cover-hit").first().waitFor();
await shot("library");

// The page of the first game.
await page.getByRole("button", { name: "Show details of Starfall Odyssey" }).first().click();
await page.getByRole("heading", { name: "About the game" }).waitFor();
await shot("game");
await page.keyboard.press("Escape");

await nav("Runners").click();
await page.getByText("GE-Proton10-4").first().waitFor();
await shot("runners");

// The runner downloads, beside the installed ones.
await page.getByRole("button", { name: "Download", exact: true }).click();
await page.getByText("GE-Proton10-6").waitFor();
await shot("runner-downloads");

// The store installs in progress (the library page above picked them up).
await nav("Downloads").click();
await page.getByText("Skyforge Arena").waitFor();
await shot("downloads");

await nav("Settings").click();
await nav("Overlay").click();
await page.getByText("Background opacity").waitFor();
await shot("settings");

await nav("Statistics").click();
await page.getByText("Most played").waitFor();
await shot("statistics");

await nav("Big Picture").click();
await page.getByText("Cross a dying galaxy").waitFor();
await shot("big-picture");
if (DEMO) await demo();

await browser.close();
server.close();
if (problems > 0) {
  console.error(`${problems} warning(s) or error(s) in the page, see above`);
  process.exit(1);
}
