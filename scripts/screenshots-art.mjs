// The artwork of the made-up games in the screenshots (scripts/screenshots-demo.mjs), drawn as SVG:
// each game has a scene of its own, for its cover, its hero and its pictures. No real game's artwork,
// which belongs to its publisher. The same id and number always give the same picture.

const escapeXml = (text) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const n = (value) => Number(value.toFixed(1));

function random(seed) {
  let state = [...seed].reduce((h, c) => Math.imul(h ^ c.charCodeAt(0), 16777619) >>> 0, 2166136261);
  return (from = 0, to = 1) => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return from + (((t ^ (t >>> 14)) >>> 0) / 2 ** 32) * (to - from);
  };
}

const times = (count, draw) => Array.from({ length: count }, (_, i) => draw(i)).join("");
const rect = (x, y, w, h, fill, more = "") => `<rect x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}" fill="${fill}" ${more}/>`;
const circle = (x, y, r, fill, more = "") => `<circle cx="${n(x)}" cy="${n(y)}" r="${n(r)}" fill="${fill}" ${more}/>`;
const path = (d, fill, more = "") => `<path d="${d}" fill="${fill}" ${more}/>`;
const at = (x, y, scale, body, more = "") => `<g transform="translate(${n(x)} ${n(y)}) scale(${n(scale * 100) / 100})" ${more}>${body}</g>`;

/** The canvas of one picture: its size, its random numbers and its gradients. */
function canvas(w, h, seed) {
  const r = random(seed);
  const defs = [];
  const gradient = (stops, kind = "linear", more = 'x1="0" y1="0" x2="0" y2="1"') => {
    const id = `g${defs.length}`;
    const list = stops.map(([offset, color, opacity = 1]) => `<stop offset="${offset}" stop-color="${color}" stop-opacity="${opacity}"/>`).join("");
    defs.push(`<${kind}Gradient id="${id}" ${more}>${list}</${kind}Gradient>`);
    return `url(#${id})`;
  };
  const sky = (...colors) => rect(0, 0, w, h, gradient(colors.map((color, i) => [i / (colors.length - 1), color])));
  const glow = (x, y, radius, color, opacity = 1) =>
    circle(
      x,
      y,
      radius,
      gradient(
        [
          [0, color, opacity],
          [0.4, color, opacity * 0.35],
          [1, color, 0],
        ],
        "radial",
        "",
      ),
    );
  const stars = (count, below = 0.7) => times(count, () => circle(r(0, w), r(0, h * below), r(0.6, 2.4), "#fff", `opacity="${n(r(0.2, 1))}"`));
  /** A mountain line across the picture; `rough` 0 is dunes, 1 is rock. */
  const ridge = (y, height, fill, rough = 1, more = "") => {
    let points = [r(-0.5, 0.5), r(-1, 1), r(-1, 1), r(-1, 1), r(-0.5, 0.5)];
    for (let size = 0.5; points.length < (rough ? 130 : 9); size *= 0.52) {
      points = points.flatMap((p, i) => (i ? [(points[i - 1] + p) / 2 + r(-size, size) * (rough || 0.4), p] : [p]));
    }
    const step = w / (points.length - 1);
    const xy = points.map((p, i) => [i * step, y - p * height]);
    const line = rough
      ? xy.map(([x, py]) => `L${n(x)} ${n(py)}`).join("")
      : xy.map(([x, py], i) => (i ? `S${n(x - step / 2)} ${n(py)} ${n(x)} ${n(py)}` : `L${n(x)} ${n(py)}`)).join("");
    return path(`M-5 ${h + 5}${line}L${w + 5} ${h + 5}Z`, fill, more);
  };
  const fog = (y, height, color, opacity) =>
    rect(
      0,
      y,
      w,
      height,
      gradient([
        [0, color, 0],
        [0.5, color, opacity],
        [1, color, 0],
      ]),
    );
  /** Clouds of noise in one color: nebulae, smoke, dust. */
  const clouds = (color, frequency, opacity, cut = 0.5) => {
    const id = `f${defs.length}`;
    const [red, green, blue] = [1, 3, 5].map((i) => n((Number.parseInt(color.slice(i, i + 2), 16) / 255) * 100) / 100);
    defs.push(
      `<filter id="${id}" x="0" y="0" width="1" height="1"><feTurbulence type="fractalNoise" baseFrequency="${frequency}" numOctaves="5" seed="${Math.floor(r(1, 900))}"/><feColorMatrix values="0 0 0 0 ${red} 0 0 0 0 ${green} 0 0 0 0 ${blue} 2.6 0 0 0 ${-2.6 * cut}"/></filter>`,
    );
    return `<rect width="${w}" height="${h}" filter="url(#${id})" opacity="${opacity}"/>`;
  };
  return { w, h, r, u: Math.min(w, h) / 600, defs, gradient, sky, glow, stars, ridge, fog, clouds };
}

const person = (fill) => path("M-5 0L-4-16L-6-30Q0-36 6-30L4-16L5 0L1 0L0-14L-1 0Z", fill) + circle(0, -39, 5, fill);

const conifer = (r, fill) => {
  const layers = 6;
  return (
    rect(-3, -20, 6, 22, fill) +
    times(layers, (i) => {
      const [y, half] = [-14 - i * 26, 44 - i * 6.6];
      return path(`M${n(-half - r(0, 6))} ${y}Q0 ${y - 12} 0 ${y - 48}Q0 ${y - 12} ${n(half + r(0, 6))} ${y}Q0 ${y - 9} ${n(-half)} ${y}Z`, fill);
    })
  );
};

const SCENES = {
  // Space: a ringed planet, a nebula, a ship leaving.
  starfall({ w, h, r, u, gradient, sky, glow, stars, ridge, clouds, fog }, view) {
    const [x, y, size] = [w * [0.66, 0.3, 0.72, 0.5][view % 4], h * [0.45, 0.36, 0.3, 0.42][view % 4], u * [165, 230, 120, 190][view % 4]];
    const planet = gradient(
      [
        [0, "#ffe0b0"],
        [0.35, "#f0894a"],
        [0.75, "#7a2f5c"],
        [1, "#1d1440"],
      ],
      "radial",
      'cx="0.3" cy="0.28" r="0.85"',
    );
    const ring = (half) =>
      times(5, (i) => {
        const [a, b] = [size * (1.45 + i * 0.13), size * (0.34 + i * 0.03)];
        return path(
          `M${n(-a)} 0A${n(a)} ${n(b)} 0 0 ${half} ${n(a)} 0`,
          "none",
          `stroke="${["#ffd9a8", "#d98a6a", "#f6b98a", "#a45a72", "#6d3f78"][i]}" stroke-width="${n(size * 0.07)}" opacity="0.8"`,
        );
      });
    const shipX = w * [0.27, 0.72, 0.3, 0.12][view % 4];
    const shipY = h * [0.62, 0.3, 0.62, 0.7][view % 4];
    return [
      sky("#070a24", "#1a1650", "#5a2768", "#c2524f"),
      clouds("#c04a9a", 0.0035 / u, 0.75, 0.46),
      clouds("#3f7bff", 0.005 / u, 0.6, 0.52),
      stars(260, 0.95),
      times(9, () => glow(r(0, w), r(0, h * 0.7), r(8, 22) * u, "#ffffff", 0.9)),
      glow(x, y, size * 2.3, "#ff9a5a", 0.5),
      `<g transform="rotate(-18 ${n(x)} ${n(y)})">${at(x, y, 1, ring(1))}${circle(x, y, size, planet)}${times(5, (i) => path(`M${n(x - size * 0.94)} ${n(y - size * 0.3 + i * size * 0.16)}Q${n(x)} ${n(y - size * 0.1 + i * size * 0.2)} ${n(x + size * 0.94)} ${n(y - size * 0.3 + i * size * 0.16)}`, "none", `stroke="#5b2a50" stroke-width="${n(size * 0.05)}" opacity="0.22"`))}${at(x, y, 1, ring(0))}</g>`,
      at(
        x - size * 1.9,
        y - size * 1.1,
        1,
        circle(
          0,
          0,
          size * 0.2,
          gradient(
            [
              [0, "#dfe7ff"],
              [1, "#39407f"],
            ],
            "radial",
            'cx="0.3" cy="0.3" r="0.8"',
          ),
        ),
      ),
      `<g transform="translate(${n(shipX)} ${n(shipY)}) rotate(-24) scale(${n(u * 1.5)})">${path(
        "M-190 0L-26-5L-26 5Z",
        gradient(
          [
            [0, "#7fd8ff", 0],
            [1, "#d8f6ff"],
          ],
          "linear",
          "",
        ),
      )}${path("M-30-7L8-9L46 0L8 9L-30 7L-24 0Z", "#e9ecf8")}${path("M-26-8L-44-26L-12-9Z", "#aab2d6")}${path("M-26 8L-44 24L-12 9Z", "#7c84ad")}${path("M12-6Q26-6 32 0L12 0Z", "#ff9a4d")}</g>`,
      fog(h * 0.6, h * 0.4, "#ff9d6b", 0.35),
      ridge(h * 0.86, h * 0.07, "#3a1a45"),
      ridge(h * 0.94, h * 0.05, "#120b26"),
      times(3, (i) => at(w * (0.2 + i * 0.035), h * 0.945 + i * 3 * u, u * 1.15, person("#05040f"))),
    ];
  },
  // A castle on its rock in front of an evening sun.
  ironvale({ w, h, r, u, gradient, sky, glow, ridge, fog, clouds }) {
    const stone = gradient([
      [0, "#3a2017"],
      [1, "#160b0a"],
    ]);
    const tower = (x, top, half) =>
      rect(x - half, top, half * 2, 330 - top, stone) +
      times(4, (i) => rect(x - half - 4 + i * ((half * 2 + 8) / 3.5), top - 11, (half * 2 + 8) / 7, 13, stone)) +
      times(3, (i) => rect(x - 3, top + 26 + i * 42, 6, 13, "#ffcf6a", 'opacity="0.95"'));
    const spire = (x, top, half) =>
      tower(x, top, half) +
      path(`M${x - half - 7} ${top - 8}L${x} ${top - 90}L${x + half + 7} ${top - 8}Z`, "#4a1717") +
      path(`M${x} ${top - 90}V${top - 122}L${x + 34} ${top - 112}L${x} ${top - 102}Z`, "#c9382c");
    return [
      sky("#33203f", "#8a3c38", "#ea8b35", "#ffd57a"),
      clouds("#ffdf9c", 0.003 / u, 0.5, 0.52),
      glow(w * 0.5, h * 0.52, 430 * u, "#fff0b8", 1),
      circle(w * 0.5, h * 0.52, 74 * u, "#fff6d6"),
      ridge(h * 0.66, h * 0.1, "#a4552f", 1, 'opacity="0.75"'),
      ridge(h * 0.72, h * 0.08, "#6d3426", 1, 'opacity="0.9"'),
      at(
        w * 0.5,
        h * 0.44,
        u * 1.05,
        [
          rect(-150, 170, 300, 170, stone),
          times(13, (i) => rect(-150 + i * 24, 158, 13, 14, stone)),
          spire(-122, 60, 26),
          spire(0, -10, 38),
          spire(118, 90, 24),
          tower(-60, 110, 20),
          tower(64, 122, 20),
          path("M-22 340V282Q0 250 22 282V340Z", "#ffb84d"),
        ].join(""),
      ),
      path(
        `M${n(w * 0.5 - 330 * u)} ${n(h * 0.98)}L${n(w * 0.5 - 200 * u)} ${n(h * 0.78)}L${n(w * 0.5 - 170 * u)} ${n(h * 0.7)}H${n(w * 0.5 + 165 * u)}L${n(w * 0.5 + 220 * u)} ${n(h * 0.8)}L${n(w * 0.5 + 350 * u)} ${n(h * 0.98)}Z`,
        "#1a0d0b",
      ),
      fog(h * 0.68, h * 0.24, "#ffb35c", 0.4),
      ridge(h * 0.93, h * 0.05, "#120807"),
      times(9, () => at(r(w * 0.1, w * 0.9), r(h * 0.3, h * 0.48), u * r(0.5, 1.1), path("M-14-4Q-6-9 0 0Q6-9 14-4Q6-4 0 4Q-6-4-14-4Z", "#2a1413"))),
    ];
  },
  // A neon city, a striped sun and a car on the grid.
  "neon-drift"({ w, h, r, u, gradient, sky, glow, stars }) {
    const horizon = h * 0.6;
    const sun = Math.min(w * 0.3, h * 0.24);
    const tower = (x, width, height, fill, light) =>
      rect(x, horizon - height, width, height, fill) +
      times(Math.floor(height / (15 * u)) * 3, () =>
        r() < 0.5 ? rect(x + r(0.08, 0.85) * width, horizon - r(0.04, 0.95) * height, 4 * u, 6 * u, light, `opacity="${n(r(0.4, 1))}"`) : "",
      );
    return [
      sky("#0a0322", "#3a0a5a", "#c2187a", "#ff6a3d"),
      stars(120, 0.4),
      glow(w * 0.5, horizon - sun * 0.7, sun * 2.4, "#ff3d9a", 0.8),
      circle(
        w * 0.5,
        horizon - sun * 0.72,
        sun,
        gradient([
          [0, "#ffe66b"],
          [0.55, "#ff7a4a"],
          [1, "#ff1e8a"],
        ]),
      ),
      times(7, (i) => rect(w * 0.5 - sun, horizon - sun * 0.62 + i * sun * 0.13, sun * 2, (2 + i * 1.8) * u, "#8d1370")),
      times(Math.ceil(w / (46 * u)), (i) =>
        tower(i * 46 * u - r(0, 14) * u, r(34, 60) * u, r(40, 150) * u * (Math.abs(i * 46 * u - w / 2) < sun ? 0.45 : 1.25), "#2c0b52", "#ff86d5"),
      ),
      times(Math.ceil(w / (74 * u)), (i) => {
        const x = i * 74 * u - r(0, 30) * u;
        return Math.abs(x + 30 * u - w / 2) < w * 0.24 ? "" : tower(x, r(50, 84) * u, r(110, 300) * u, "#140430", r() < 0.5 ? "#4ff2ff" : "#ff5fc4");
      }),
      rect(
        0,
        horizon,
        w,
        h - horizon,
        gradient([
          [0, "#4a0b63"],
          [1, "#08021a"],
        ]),
      ),
      times(
        29,
        (i) =>
          `<line x1="${n(w * 0.5 + (i - 14) * 16 * u)}" y1="${n(horizon)}" x2="${n(w * 0.5 + (i - 14) * 170 * u)}" y2="${n(h)}" stroke="#ff4fc0" stroke-width="${n(1.6 * u)}" opacity="0.6"/>`,
      ),
      times(
        12,
        (i) =>
          `<line x1="0" x2="${w}" y1="${n(horizon + (h - horizon) * (i / 12) ** 2.1)}" y2="${n(horizon + (h - horizon) * (i / 12) ** 2.1)}" stroke="#4ff2ff" stroke-width="${n((0.8 + i * 0.22) * u)}" opacity="0.55"/>`,
      ),
      glow(w * 0.5, horizon, w * 0.5, "#ff8ad8", 0.35),
      at(
        w * 0.5,
        h * 0.86,
        u * 1.35,
        [
          path("M-150 42L150 42L128 62L-128 62Z", "#000", 'opacity="0.6"'),
          rect(-128, 20, 42, 40, "#05020d", 'rx="8"'),
          rect(86, 20, 42, 40, "#05020d", 'rx="8"'),
          path("M-86-44Q0-58 86-44L108-8H-108Z", "#0d0626"),
          path(
            "M-74-38Q0-50 74-38L90-12H-90Z",
            gradient([
              [0, "#ff7ac9"],
              [1, "#3a1470"],
            ]),
          ),
          path(
            "M-134-8Q0-20 134-8L140 26Q138 40 124 42H-124Q-138 40-140 26Z",
            gradient([
              [0, "#6a2bd0"],
              [1, "#1c0a44"],
            ]),
          ),
          rect(-126, 2, 78, 11, "#ff2456", 'rx="4"'),
          rect(48, 2, 78, 11, "#ff2456", 'rx="4"'),
          rect(-34, 14, 68, 16, "#0a0418", 'rx="3"'),
          path("M-122-26H122L132-18H-132Z", "#1c0a44"),
        ].join(""),
      ),
      times(2, (i) => glow(w * 0.5 + (i ? 1 : -1) * 118 * u, h * 0.87, 95 * u, "#ff2456", 0.8)),
    ];
  },
  // A dark forest and someone with a light.
  lantern({ w, h, r, u, gradient, sky, glow, fog }) {
    const light = [w * 0.53, h * 0.64];
    const trunks = (count, fill, wide, opacity) =>
      times(count, (i) => {
        const x = (w / count) * (i + r(0.1, 0.9));
        const half = wide * u * r(0.7, 1.3);
        const branch = (side, y) =>
          path(
            `M${n(x)} ${n(y)}Q${n(x + side * 40 * u)} ${n(y - 30 * u)} ${n(x + side * r(60, 120) * u)} ${n(y - r(60, 110) * u)}`,
            "none",
            `stroke="${fill}" stroke-width="${n(half * 0.5)}" stroke-linecap="round"`,
          );
        return `<g opacity="${opacity}">${path(`M${n(x - half * 1.7)} ${h}Q${n(x - half * 0.9)} ${n(h * 0.8)} ${n(x - half * 0.7)} 0H${n(x + half * 0.7)}Q${n(x + half)} ${n(h * 0.8)} ${n(x + half * 1.9)} ${h}Z`, fill)}${branch(1, h * r(0.2, 0.45))}${branch(-1, h * r(0.15, 0.4))}</g>`;
      });
    return [
      sky("#04141a", "#0d3a3a", "#2c5b47", "#0a1d1a"),
      glow(...light, 560 * u, "#ffc766", 0.75),
      trunks(Math.round(w / (62 * u)), "#1f4a42", 9, 0.75),
      fog(h * 0.4, h * 0.5, "#e9c07a", 0.3),
      trunks(Math.round(w / (120 * u)), "#0f2c2a", 16, 1),
      glow(...light, 300 * u, "#ffd98a", 0.95),
      path(`M0 ${n(h * 0.86)}Q${n(w * 0.3)} ${n(h * 0.79)} ${n(w * 0.55)} ${n(h * 0.83)}T${w} ${n(h * 0.81)}V${h}H0Z`, "#0a1c19"),
      path(
        `M${n(w * 0.45)} ${h}Q${n(w * 0.62)} ${n(h * 0.92)} ${n(w * 0.5)} ${n(h * 0.825)}H${n(w * 0.53)}Q${n(w * 0.72)} ${n(h * 0.92)} ${n(w * 0.66)} ${h}Z`,
        "#8d6a37",
        'opacity="0.55"',
      ),
      at(
        w * 0.5,
        h * 0.832,
        u * 2.5,
        path("M-13 0L-9-34Q-8-48 0-49Q8-48 9-34L14 0Z", "#06100f") +
          path("M-8-44Q0-66 8-44Q0-38-8-44Z", "#06100f") +
          path("M6-38L19-34", "none", 'stroke="#06100f" stroke-width="5" stroke-linecap="round"'),
      ),
      at(
        light[0] + 19 * u,
        h * 0.832 - 78 * u,
        u * 1.5,
        path("M-7-10H7L9 10H-9Z", "#fff3c4") + path("M-9-10L0-19L9-10Z", "#2a1b0c") + rect(-10, 10, 20, 4, "#2a1b0c"),
      ),
      glow(light[0] + 19 * u, h * 0.832 - 78 * u, 90 * u, "#fff0b0", 1),
      times(46, () => glow(r(0, w), r(h * 0.3, h * 0.95), r(4, 11) * u, "#ffe08a", 0.9)),
      times(3, (i) =>
        at(
          w * [0.03, 0.97, 0.86][i],
          h * 1.02,
          u * [1.7, 2, 1.2][i],
          times(9, (k) =>
            path(
              `M0 0Q${n((k - 4) * 14)} -60 ${n((k - 4) * 30)} ${n(-86 + Math.abs(k - 4) * 14)}`,
              "none",
              'stroke="#040c0b" stroke-width="7" stroke-linecap="round"',
            ),
          ),
        ),
      ),
      rect(
        0,
        0,
        w,
        h * 0.35,
        gradient([
          [0, "#02090b", 0.85],
          [1, "#02090b", 0],
        ]),
      ),
    ];
  },
  // Under water: a whale over a diver, light from above.
  "hollow-tide"({ w, h, r, u, gradient, sky, glow, ridge, fog }) {
    const beam = gradient([
      [0, "#d8fbff", 0.55],
      [1, "#d8fbff", 0],
    ]);
    const whale = [
      path(
        "M-210 6Q-150-62-20-60Q90-56 160-14Q196 2 238-34Q250-10 226 12Q246 26 250 54Q206 40 170 22Q80 60-40 62Q-170 60-210 6Z",
        gradient([
          [0, "#2f7fa6"],
          [1, "#0a2c47"],
        ]),
      ),
      path("M-206 14Q-150 58-40 62Q40 60 90 46Q-10 40-90 30Q-160 22-206 14Z", "#bfe9f2", 'opacity="0.55"'),
      path("M-70 40Q-60 100-6 124Q-14 78-26 44Z", "#0b3550"),
      circle(-150, 2, 5, "#041724"),
      times(5, (i) =>
        path(
          `M${-190 + i * 18} ${22 + i * 5}Q${-130 + i * 16} ${40 + i * 4} ${-60 + i * 12} ${44 + i * 3}`,
          "none",
          'stroke="#0a2c47" stroke-width="2" opacity="0.5"',
        ),
      ),
    ].join("");
    return [
      sky("#6fe3ee", "#1c93b8", "#0b4a73", "#041a33"),
      glow(w * 0.55, -h * 0.02, h * 0.55, "#f2ffff", 0.9),
      times(9, (i) => {
        const x = w * (0.1 + i * 0.1) + r(-20, 20) * u;
        const width = r(14, 60) * u;
        return path(
          `M${n(x)} 0H${n(x + width)}L${n(x + width * 3 + (x - w * 0.5) * 0.7)} ${n(h * r(0.55, 0.85))}H${n(x - width + (x - w * 0.5) * 0.7)}Z`,
          beam,
          `opacity="${n(r(0.25, 0.7))}"`,
        );
      }),
      ridge(h * 0.76, h * 0.12, "#0e5478", 1, 'opacity="0.7"'),
      times(4, (i) => at(w * (0.12 + i * 0.07), h * 0.86, u * 1.1, rect(-12, -150 + i * 34, 24, 170, "#0a3d5c") + rect(-18, -160 + i * 34, 36, 12, "#0a3d5c"))),
      at(w * 0.52, h * 0.47, u * 1.1, whale, ""),
      times(34, () => at(w * r(0.62, 0.92), h * r(0.24, 0.36), u * r(0.4, 0.8), path("M-14 0Q0-9 12 0L20-7V7L12 0Q0 9-14 0Z", "#083a58"))),
      fog(h * 0.62, h * 0.3, "#2aa3c4", 0.35),
      ridge(h * 0.88, h * 0.06, "#06263f"),
      at(
        w * 0.33,
        h * 0.76,
        u * 1.25,
        path("M-34 6Q-10-10 16-4L36-12L40-4L20 8Q-4 16-34 6Z", "#04121f") +
          circle(42, -12, 9, "#04121f") +
          path("M-32 4L-66 18L-60 4L-70-6Z", "#04121f") +
          rect(-6, -16, 26, 9, "#ff9d3c", 'rx="4"'),
      ),
      glow(w * 0.33 + 62 * u, h * 0.76 - 14 * u, 70 * u, "#fff3b8", 0.9),
      times(40, () =>
        circle(
          w * 0.36 + r(-26, 40) * u,
          h * r(0.36, 0.73),
          r(1.5, 6) * u,
          "none",
          `stroke="#dffcff" stroke-width="${n(1.4 * u)}" opacity="${n(r(0.3, 0.9))}"`,
        ),
      ),
      times(Math.round(w / (26 * u)), (i) => {
        const [x, top, bend] = [i * 26 * u + r(-8, 8) * u, r(0.1, 0.3) * h * (Math.abs(i * 26 * u - w / 2) > w * 0.3 ? 1 : 0.35), r(-24, 24) * u];
        return path(
          `M${n(x)} ${h}Q${n(x + bend)} ${n(h - top * 0.5)} ${n(x - bend * 0.4)} ${n(h - top)}`,
          "none",
          `stroke="${i % 3 ? "#03182a" : "#0c4a4d"}" stroke-width="${n(r(6, 12) * u)}" stroke-linecap="round"`,
        );
      }),
    ];
  },
  // Pixel art: a house in a garden.
  "pixel-garden"({ w, h, r, sky }) {
    const p = Math.min(w, h) / 75;
    const [cols, rows] = [Math.ceil(w / p), Math.ceil(h / p)];
    const px = (x, y, width, height, fill) => rect(Math.round(x) * p, Math.round(y) * p, width * p + 0.4, height * p + 0.4, fill);
    const art = (x, y, lines, colors) =>
      lines.map((line, j) => [...line].map((c, i) => (colors[c] ? px(x + i, y + j, 1, 1, colors[c]) : "")).join("")).join("");
    const ground = Math.round(rows * 0.6);
    const cloud = (x, y) => px(x + 3, y, 8, 2, "#fff") + px(x, y + 2, 16, 3, "#fff") + px(x + 1, y + 5, 14, 1, "#cfeefc");
    const flower = (x, y, c, d) => art(x, y, [".cc.", "cddc", "cddc", ".cc.", "..g.", ".gg.", "..gg", "..g."], { c, d, g: "#2c7a35" });
    const tree = (x, y) =>
      px(x + 6, y + 14, 4, 9, "#7a4a2a") +
      px(x + 6, y + 14, 1, 9, "#5b351e") +
      px(x + 3, y, 10, 3, "#6fd35c") +
      px(x, y + 3, 16, 8, "#4bb34d") +
      px(x + 2, y + 11, 12, 3, "#2f8a45") +
      times(7, () => px(x + r(1, 14), y + r(3, 11), 1, 1, "#ff5d6c"));
    const hx = Math.round(cols * 0.5) - 14;
    const hy = ground - 19;
    return [
      `<g shape-rendering="crispEdges">`,
      sky("#4cb8f0", "#8fdcf7", "#e6f9e4", "#e6f9e4"),
      px(cols * 0.76, rows * 0.3, 9, 9, "#ffe36b"),
      px(cols * 0.76 + 1, rows * 0.3 - 1, 7, 11, "#ffe36b"),
      px(cols * 0.76 - 1, rows * 0.3 + 1, 11, 7, "#ffe36b"),
      times(Math.ceil(cols / 26), (i) => cloud(i * 27 + r(-4, 6), rows * r(0.33, 0.44))),
      times(cols, (i) => px(i, ground - 8 - Math.round(5 * Math.sin(i / 9) + 3 * Math.sin(i / 4.2)), 1, 22, "#8fd68b")),
      px(0, ground, cols, rows, "#5cc258"),
      times(cols, (i) => px(i, ground - (i % 3 === 0 ? 1 : 0), 1, 2, "#7ddb6b")),
      px(hx + 2, hy + 8, 24, 14, "#fff1d6"),
      px(hx + 2, hy + 20, 24, 2, "#d9b98d"),
      times(9, (i) => px(hx + 9 - i, hy + i, 10 + i * 2, 1, i % 2 ? "#e4574c" : "#c93f42")),
      px(hx + 21, hy - 3, 4, 6, "#a8653f"),
      px(hx + 12, hy + 13, 5, 9, "#8a5230"),
      px(hx + 15, hy + 17, 1, 1, "#ffe36b"),
      px(hx + 5, hy + 12, 5, 5, "#7bd6f5"),
      px(hx + 19, hy + 12, 5, 5, "#7bd6f5"),
      px(hx + 7, hy + 12, 1, 5, "#fff"),
      px(hx + 21, hy + 12, 1, 5, "#fff"),
      times(Math.ceil(cols / 38), (i) => tree(i * 38 + (i % 2 ? 6 : -2) + (Math.abs(i * 38 + 6 - cols / 2) < 18 ? 24 : 0), ground - 18)),
      times(rows - ground - 3, (i) => px(cols / 2 - 2 + Math.round(3 * Math.sin(i / 5)), ground + 3 + i, 6 + Math.floor(i / 5), 1, "#f0d79a")),
      times(Math.ceil(cols / 5) * 3, (i) => {
        const [x, y] = [(i * 5 + r(0, 3)) % cols, ground + 5 + Math.floor(i / Math.ceil(cols / 5)) * 9 + r(0, 3)];
        return Math.abs(x - cols / 2) < 9 ? "" : flower(x, y, ["#ff7aa8", "#ffd24d", "#b58bff", "#ff8a5c", "#ffffff"][Math.floor(r(0, 5))], "#fff6c9");
      }),
      art(cols / 2 + 9, ground + 6, [".hhhh.", "hhhhhh", ".ffff.", ".fkfk.", ".ffff.", ".bbbb.", "bbbbbb", ".bbbb.", ".n..n."], {
        h: "#e8b84a",
        f: "#ffd9b0",
        k: "#3a2a2a",
        b: "#3f6fd0",
        n: "#5b351e",
      }),
      "</g>",
    ];
  },
  // Snow, northern lights and a board of hexagons.
  frostbound({ w, h, r, u, gradient, sky, glow, stars, ridge, fog }) {
    const aurora = (y, color) =>
      times(26, (i) => {
        const x = (w / 25) * i;
        const top = y + Math.sin(i / 3.1) * 40 * u + r(-8, 8) * u;
        return rect(
          x - 4,
          top,
          w / 25 + 8,
          h * 0.28,
          gradient([
            [0, color, 0],
            [0.55, color, 0.5],
            [1, color, 0],
          ]),
        );
      });
    const hex = (x, y, s, fill) =>
      path(
        `M${n(x - s)} ${n(y)}L${n(x - s / 2)} ${n(y - s * 0.42)}H${n(x + s / 2)}L${n(x + s)} ${n(y)}L${n(x + s / 2)} ${n(y + s * 0.42)}H${n(x - s / 2)}Z`,
        fill,
        `stroke="#e8f7ff" stroke-width="${n(1.6 * u)}" stroke-opacity="0.75"`,
      );
    const s = 62 * u;
    const knight = (cloak, metal) =>
      path("M-20 0L-13-44Q-11-60 0-61Q11-60 13-44L21 0Z", cloak) +
      path("M-9-60Q-10-78 0-80Q10-78 9-60Z", metal) +
      rect(-6, -71, 12, 3, "#10202e") +
      `<line x1="19" y1="4" x2="19" y2="-96" stroke="#5a4634" stroke-width="4"/>` +
      path("M19-118L25-94H13Z", metal) +
      path("M-24-40Q-12-46-2-40Q-2-18-13-10Q-24-18-24-40Z", metal, `stroke="${cloak}" stroke-width="3"`);
    return [
      sky("#081a38", "#123e63", "#3d7f98", "#cfeaf2"),
      stars(170, 0.5),
      aurora(h * 0.1, "#54ffb8"),
      aurora(h * 0.17, "#7ea8ff"),
      ridge(h * 0.52, h * 0.17, "#7fb3cb"),
      ridge(h * 0.58, h * 0.14, "#d8eef6", 1, 'opacity="0.55"'),
      ridge(h * 0.63, h * 0.1, "#3f7793"),
      fog(h * 0.5, h * 0.24, "#e9f8ff", 0.65),
      times(Math.round(w / (34 * u)), (i) => at(i * 34 * u + r(-10, 10) * u, h * 0.71 + r(-6, 10) * u, u * r(0.35, 0.6), conifer(r, "#12344a"))),
      rect(
        0,
        h * 0.7,
        w,
        h * 0.3,
        gradient([
          [0, "#e6f5fb"],
          [1, "#7fb0c9"],
        ]),
      ),
      times(6, (row) =>
        times(Math.ceil(w / (s * 1.5)) + 2, (i) =>
          hex(
            (i - 0.5) * s * 1.5,
            h * 0.745 + row * s * 0.84 + (i % 2) * s * 0.42,
            s,
            (i * 7 + row * 5) % 9 === 0 ? "#6ed3ff" : (i * 5 + row * 3) % 11 === 0 ? "#ffb37a" : `rgba(255,255,255,${n(r(0.1, 0.5))})`,
          ),
        ),
      ),
      at(w * 0.5 - 105 * u, h * 0.86, u * 1.35, knight("#1f4f8f", "#dfe9f2")),
      at(w * 0.5 + 20 * u, h * 0.92, u * 1.6, knight("#17406f", "#eef5fa")),
      at(w * 0.5 + 150 * u, h * 0.83, u * 1.25, knight("#9b2f2f", "#d6c8b4")),
      times(170, () => circle(r(0, w), r(0, h), r(1, 3.6) * u, "#fff", `opacity="${n(r(0.4, 1))}"`)),
      glow(w * 0.5, h * 0.7, w * 0.45, "#ffffff", 0.2),
    ];
  },
  // A caravan in the dunes under a huge moon.
  moonlit({ w, h, r, u, gradient, sky, glow, stars, ridge, fog }) {
    const moon = Math.min(w * 0.3, h * 0.24);
    const [mx, my] = [w * 0.52, h * 0.5];
    const camel =
      path(
        "M-34 0L-31-34Q-38-44-30-52Q-22-54-18-58Q-12-76-4-58Q2-56 6-58Q14-74 21-54L30-50Q38-62 40-76Q38-84 46-86L60-82Q60-76 50-74Q48-52 34-36L32 0H28L25-32L8-30L-20-31L-25-30L-30 0Z",
        "#120b22",
      ) +
      path("M-20-60L-6-74L12-60L8-40H-16Z", "#7a2f4c") +
      path("M-20-60H12", "none", 'stroke="#f0b25a" stroke-width="3"');
    return [
      sky("#0d0a2c", "#2a1f63", "#7a4489", "#f0a287"),
      stars(260, 0.6),
      glow(mx, my, moon * 2.4, "#ffeec2", 0.7),
      circle(
        mx,
        my,
        moon,
        gradient(
          [
            [0, "#fffbe9"],
            [0.7, "#ffe9b8"],
            [1, "#f5c98d"],
          ],
          "radial",
          'cx="0.4" cy="0.35" r="0.75"',
        ),
      ),
      times(9, () => {
        const [angle, distance] = [r(0, 6.28), r(0, 0.7) * moon];
        return circle(mx + Math.cos(angle) * distance, my + Math.sin(angle) * distance, moon * r(0.05, 0.16), "#e0b483", 'opacity="0.35"');
      }),
      ridge(h * 0.68, h * 0.05, "#9a5a86", 0),
      fog(h * 0.6, h * 0.2, "#ffc49a", 0.45),
      path(
        `M0 ${n(h * 0.74)}Q${n(w * 0.25)} ${n(h * 0.67)} ${n(w * 0.55)} ${n(h * 0.71)}T${w} ${n(h * 0.68)}V${h}H0Z`,
        gradient([
          [0, "#7a3f78"],
          [1, "#2a1748"],
        ]),
      ),
      times(4, (i) =>
        at(
          w * 0.5 + (i - 1.6) * 118 * u,
          h * (0.712 - i * 0.002),
          u * (1.05 + (i === 3 ? 0.05 : 0)),
          `${camel}<line x1="-34" y1="-44" x2="-66" y2="-50" stroke="#120b22" stroke-width="2"/>`,
        ),
      ),
      at(w * 0.5 + 236 * u, h * 0.706, u * 1.2, `${person("#120b22")}<line x1="9" y1="0" x2="9" y2="-48" stroke="#120b22" stroke-width="2.5"/>`),
      path(
        `M0 ${n(h * 0.83)}Q${n(w * 0.35)} ${n(h * 0.9)} ${n(w * 0.6)} ${n(h * 0.8)}T${w} ${n(h * 0.8)}V${h}H0Z`,
        gradient([
          [0, "#4b2563"],
          [1, "#150b2c"],
        ]),
      ),
      path(`M0 ${n(h * 0.93)}Q${n(w * 0.3)} ${n(h * 0.86)} ${n(w * 0.7)} ${n(h * 0.95)}T${w} ${n(h * 0.92)}V${h}H0Z`, "#0f0820"),
    ];
  },
  // A temple in the jungle.
  verdant({ w, h, r, u, gradient, sky, glow, ridge, fog }) {
    const leaf = (x, y, scale, angle, fill) =>
      `<g transform="translate(${n(x)} ${n(y)}) rotate(${n(angle)}) scale(${n(scale)})">${path("M0 0Q46-60 0-190Q-46-60 0 0Z", fill)}${path("M0 0V-176", "none", 'stroke="#000" stroke-opacity="0.18" stroke-width="3"')}${times(6, (i) => path(`M0 ${-24 - i * 24}L${22 - i * 2} ${-48 - i * 24}M0 ${-24 - i * 24}L${-22 + i * 2} ${-48 - i * 24}`, "none", 'stroke="#000" stroke-opacity="0.14" stroke-width="2"'))}</g>`;
    const stone = gradient([
      [0, "#b9c79a"],
      [1, "#4e6a55"],
    ]);
    const fern = (x, y, scale, fill) => times(9, (i) => leaf(x, y, scale * r(0.8, 1.15), (i - 4) * 21 + r(-6, 6), fill));
    return [
      sky("#eafbd0", "#a9dfa6", "#4f9f7e", "#1b5a4c"),
      glow(w * 0.5, h * 0.36, 460 * u, "#fffde0", 1),
      ridge(h * 0.5, h * 0.12, "#8cc9a0", 1, 'opacity="0.8"'),
      ridge(h * 0.6, h * 0.08, "#5ba684", 1, 'opacity="0.9"'),
      times(2, (i) =>
        at(
          w * 0.5 + (i ? 1 : -1) * 225 * u,
          h * 0.5,
          u,
          rect(
            -13,
            0,
            26,
            260,
            gradient([
              [0, "#ffffff", 0.95],
              [1, "#d8fff0", 0.35],
            ]),
          ) + times(5, (k) => rect(-11 + k * 5, r(0, 60), 1.6, r(90, 190), "#8fd6c4", 'opacity="0.7"')),
        ),
      ),
      at(
        w * 0.5,
        h * 0.76,
        u * 1.25,
        [
          times(6, (i) => rect(-170 + i * 14, -18 - i * 18, 340 - i * 28, 19, stone, 'stroke="#3d5948" stroke-width="1.5"')),
          rect(-84, -236, 168, 112, stone),
          rect(-100, -256, 200, 24, stone, 'stroke="#3d5948" stroke-width="1.5"'),
          rect(-72, -282, 144, 26, stone),
          rect(-40, -304, 80, 22, stone),
          path("M-26-126V-190Q0-222 26-190V-126Z", "#0f2f2b"),
          times(4, (i) => rect(-78 + i * 44 + (i > 1 ? 8 : 0), -230, 12, 104, "#93a87f")),
          rect(-24, -126, 48, 126, "#dfe6bd", 'opacity="0.75"'),
          times(7, (i) => rect(-24, -18 - i * 17, 48, 2, "#5a7660")),
        ].join(""),
      ),
      glow(w * 0.5, h * 0.76 - 190 * u, 80 * u, "#7dffd0", 0.9),
      times(12, () =>
        path(
          `M${n(w * 0.5 + r(-110, 110) * u)} ${n(h * 0.76 - r(290, 330) * u)}q${n(r(-10, 10) * u)} ${n(50 * u)} ${n(r(-6, 6) * u)} ${n(r(50, 130) * u)}`,
          "none",
          `stroke="#2f7a4c" stroke-width="${n(5 * u)}" stroke-linecap="round"`,
        ),
      ),
      fog(h * 0.6, h * 0.24, "#e8ffd8", 0.6),
      path(`M0 ${n(h * 0.8)}Q${n(w * 0.5)} ${n(h * 0.74)} ${w} ${n(h * 0.8)}V${h}H0Z`, "#2b6f49"),
      at(w * 0.47, h * 0.84, u * 1.3, person("#0d2b20") + path("M-7-34L-20-10", "none", 'stroke="#0d2b20" stroke-width="3"')),
      times(Math.round(w / (110 * u)) + 1, (i) => fern(i * 110 * u, h * 0.98 + r(0, 20) * u, u * r(0.7, 0.95), "#1d6b43")),
      times(Math.round(w / (190 * u)) + 1, (i) => fern(i * 190 * u + r(-30, 30) * u, h * 1.08, u * r(0.95, 1.25), "#0d3f2b")),
      times(5, (i) => leaf(-10 * u, h * (0.02 + i * 0.05), u * 1.5, 95 + i * 17, i % 2 ? "#0d3f2b" : "#17583a")),
      times(5, (i) => leaf(w + 10 * u, h * (0.02 + i * 0.05), u * 1.5, -95 - i * 17, i % 2 ? "#0d3f2b" : "#17583a")),
      times(26, () => glow(r(0, w), r(h * 0.3, h * 0.9), r(4, 9) * u, "#fbffd0", 0.9)),
    ];
  },
  // A rally car in an autumn forest.
  rustwood({ w, h, r, u, gradient, sky, glow, ridge, fog, clouds }) {
    const crown = (x, y, size, fill) => times(9, () => circle(x + r(-0.7, 0.7) * size, y + r(-0.6, 0.6) * size, size * r(0.35, 0.6), fill));
    const autumn = ["#c8471d", "#e2762a", "#f0a63a", "#9c3318"];
    const wheel = (x) =>
      circle(x, 26, 27, "#120c0a") +
      circle(x, 26, 15, "#e9e2d4") +
      times(
        5,
        (i) => `<line x1="${x}" y1="26" x2="${n(x + 14 * Math.cos(i * 1.257))}" y2="${n(26 + 14 * Math.sin(i * 1.257))}" stroke="#4a3a30" stroke-width="4"/>`,
      );
    const car = [
      path(
        "M-128 22L-124-12Q-118-20-84-24L-52-56Q-46-62-34-62H34Q46-62 56-52L84-22L122-14Q134-10 134 4L132 26Z",
        gradient([
          [0, "#2f7bd9"],
          [1, "#143d86"],
        ]),
      ),
      path("M-72-25L-46-51H-8V-25Z", "#0f1b2b"),
      path("M2-25V-51H32Q40-51 46-45L66-25Z", "#0f1b2b"),
      path("M-128 6H134V14H-128Z", "#fff"),
      path("M-128 14H134V20H-128Z", "#ff9d2e"),
      circle(-12, 0, 19, "#fff"),
      `<text x="-12" y="9" font-family="DejaVu Sans, Arial, sans-serif" font-size="25" font-weight="700" text-anchor="middle" fill="#143d86">27</text>`,
      path("M-134-34H-88L-94-24H-128Z", "#143d86"),
      rect(-112, -26, 6, 14, "#143d86"),
      circle(125, -3, 7, "#fff6cf"),
      times(3, (i) => circle(104 + i * 11, -20 + i * 2, 5, "#fff6cf")),
      wheel(-78),
      wheel(84),
    ].join("");
    return [
      sky("#f7c77a", "#f2a05a", "#c4633a", "#5b2a1c"),
      glow(w * 0.7, h * 0.42, 420 * u, "#fff2c4", 0.95),
      ridge(h * 0.56, h * 0.08, "#c0683e", 1, 'opacity="0.7"'),
      times(Math.round(w / (40 * u)), (i) => crown(i * 40 * u, h * 0.6 + r(-26, 14) * u, 40 * u, "#a54a28")),
      fog(h * 0.48, h * 0.25, "#ffdc9e", 0.55),
      times(Math.round(w / (95 * u)) + 1, (i) => {
        const [x, top] = [i * 95 * u + r(-20, 20) * u, h * r(0.42, 0.54)];
        return (
          path(`M${n(x - 8 * u)} ${n(h * 0.74)}L${n(x - 4 * u)} ${n(top)}H${n(x + 4 * u)}L${n(x + 9 * u)} ${n(h * 0.74)}Z`, "#3b1d14") +
          crown(x, top, 62 * u, autumn[i % 4]) +
          crown(x - 14 * u, top - 14 * u, 34 * u, autumn[(i + 2) % 4])
        );
      }),
      path(`M0 ${n(h * 0.7)}Q${n(w * 0.5)} ${n(h * 0.67)} ${w} ${n(h * 0.71)}V${h}H0Z`, "#7a3b1f"),
      path(
        `M0 ${n(h * 0.78)}Q${n(w * 0.5)} ${n(h * 0.72)} ${w} ${n(h * 0.75)}V${n(h * 0.93)}Q${n(w * 0.5)} ${n(h * 0.89)} 0 ${n(h * 0.97)}Z`,
        gradient([
          [0, "#c98a54"],
          [1, "#7b4727"],
        ]),
      ),
      times(3, (i) =>
        path(
          `M0 ${n(h * (0.82 + i * 0.04))}Q${n(w * 0.5)} ${n(h * (0.765 + i * 0.045))} ${w} ${n(h * (0.79 + i * 0.045))}`,
          "none",
          `stroke="#5b321c" stroke-width="${n(7 * u)}" opacity="0.35"`,
        ),
      ),
      times(46, () => circle(w * 0.5 - r(110, 330) * u, h * 0.83 - r(-30, 120) * u * r(0.3, 1), r(16, 54) * u, "#f1c692", `opacity="${n(r(0.1, 0.35))}"`)),
      `<g transform="translate(${n(w * 0.53)} ${n(h * 0.795)}) rotate(-5) scale(${n(u * 1.55)})">${path("M-120 48H128L110 58H-100Z", "#2a130b", 'opacity="0.5"')}${car}</g>`,
      times(30, () => circle(w * 0.5 - r(60, 260) * u, h * 0.87 - r(0, 90) * u, r(2, 7) * u, "#5b321c")),
      clouds("#ffe2b0", 0.006 / u, 0.28, 0.55),
      times(40, () => at(r(0, w), r(0, h), u * r(0.6, 1.5), path("M0-9Q8-3 0 9Q-8-3 0-9Z", autumn[Math.floor(r(0, 4))]), `opacity="0.95"`)),
      path(`M0 ${n(h * 0.96)}Q${n(w * 0.4)} ${n(h * 0.91)} ${w} ${n(h * 0.97)}V${h}H0Z`, "#2e140c"),
    ];
  },
  // Islands in the clouds, two fighters.
  "epic-Juniper"({ w, h, r, u, gradient, sky, glow, fog, clouds }) {
    const island = (width) => {
      const under = times(12, (i) => `L${n(width - (i + 0.5) * (width / 6))} ${n((1 - Math.abs(i - 5.5) / 6) ** 1.1 * width * 1.1 * r(0.7, 1.1) + 12)}`);
      return (
        path(
          `M${-width} 0H${width}${under}Z`,
          gradient([
            [0, "#8a6a86"],
            [1, "#2b2148"],
          ]),
        ) +
        path(`M${-width - 5} 4Q${-width * 0.5} -16 0 -10T${width + 5} 4Q${width * 0.5} 18 0 12T${-width - 5} 4Z`, "#6fcf97") +
        times(7, () => at(r(-0.85, 0.85) * width, -4, r(0.25, 0.42), conifer(r, "#2c7d64")))
      );
    };
    const fighter = (coat, blade) =>
      path("M-14 0L-6-34L-12-58Q0-68 12-58L8-32L18 0H9L1-26L-6 0Z", coat) +
      circle(1, -72, 9, "#1a1733") +
      path("M-10-56Q-34-44-46-22Q-26-30-8-36Z", coat) +
      `<line x1="10" y1="-52" x2="64" y2="-84" stroke="${blade}" stroke-width="6" stroke-linecap="round"/><line x1="10" y1="-52" x2="64" y2="-84" stroke="#fff" stroke-width="2" stroke-linecap="round"/>`;
    return [
      sky("#2b5fc4", "#6aa7ec", "#ffd9b0", "#ff9d7a"),
      glow(w * 0.5, h * 0.62, 480 * u, "#fff3cf", 0.95),
      clouds("#ffffff", 0.0032 / u, 0.85, 0.5),
      at(w * 0.2, h * 0.42, u * 0.6, island(100)),
      at(w * 0.82, h * 0.36, u * 0.75, island(110)),
      at(w * 0.7, h * 0.52, u * 0.35, island(90)),
      at(
        w * 0.82,
        h * 0.36 - 8 * u,
        u * 0.8,
        rect(-16, -120, 32, 120, "#5b4a7c") + path("M-24-120L0-176L24-120Z", "#e2574c") + rect(-5, -92, 10, 18, "#ffe08a"),
      ),
      fog(h * 0.5, h * 0.3, "#ffffff", 0.7),
      at(w * 0.5, h * 0.8, u * 1.5, island(170)),
      at(
        w * 0.5,
        h * 0.795,
        u * 1.4,
        at(-78, 0, 1, fighter("#24408f", "#55e0ff")) + at(78, 0, 1, `<g transform="scale(-1 1)">${fighter("#a32a3e", "#ffb03a")}</g>`),
      ),
      glow(w * 0.5, h * 0.795 - 112 * u, 120 * u, "#ffffff", 1),
      times(
        14,
        (i) =>
          `<line x1="${n(w * 0.5)}" y1="${n(h * 0.795 - 112 * u)}" x2="${n(w * 0.5 + Math.cos(i * 0.449) * r(50, 120) * u)}" y2="${n(h * 0.795 - 112 * u + Math.sin(i * 0.449) * r(50, 120) * u)}" stroke="#fff3b0" stroke-width="${n(3 * u)}" stroke-linecap="round"/>`,
      ),
      fog(h * 0.84, h * 0.3, "#ffffff", 0.6),
    ];
  },
  // A lighthouse and boats at dawn.
  "gog-2093"({ w, h, r, u, gradient, sky, glow, ridge, fog }) {
    const sea = h * 0.64;
    const [lx, ly] = [w * 0.74, h * 0.37];
    const boat =
      path("M-46 0H50L36 20H-34Z", "#7a3036") +
      path("M-46 0H50L48 5H-44Z", "#f4e7d2") +
      `<line x1="0" y1="0" x2="0" y2="-98" stroke="#3a2b2b" stroke-width="3.5"/>` +
      path("M5-94Q46-50 42-8H5Z", "#fff7e6") +
      path("M-5-84Q-34-46-36-8H-5Z", "#ffd9ae");
    const house = (x, width, height, wall, roof) =>
      rect(x, -height, width, height, wall) +
      path(`M${x - 5} ${-height}L${x + width / 2} ${-height - 26}L${x + width + 5} ${-height}Z`, roof) +
      times(2, (i) => rect(x + width * (0.2 + i * 0.4), -height + 14, 8, 11, "#ffd87a"));
    return [
      sky("#3d6f9e", "#8fb6c9", "#ffd3ad", "#ffb48c"),
      glow(w * 0.3, sea, 430 * u, "#fff0c9", 1),
      circle(w * 0.3, sea - 34 * u, 46 * u, "#fff9e3"),
      ridge(h * 0.6, h * 0.05, "#7f97ac", 1, 'opacity="0.8"'),
      path(`M${n(lx)} ${n(ly)}L0 ${n(ly - 150 * u)}V${n(ly - 20 * u)}Z`, "#fff6cf", 'opacity="0.4"'),
      rect(
        0,
        sea,
        w,
        h - sea,
        gradient([
          [0, "#f5bd9c"],
          [0.3, "#6f9db0"],
          [1, "#123b54"],
        ]),
      ),
      times(70, () => {
        const y = r(0, 1) ** 1.6;
        return rect(
          w * 0.3 + r(-1, 1) * (30 + y * 190) * u,
          sea + y * (h - sea),
          r(20, 90) * u,
          r(1.5, 4) * u,
          "#fff3d0",
          `opacity="${n(r(0.25, 0.8))}" rx="2"`,
        );
      }),
      at(
        w * 0.5,
        sea + 6 * u,
        u * 0.8,
        house(-250, 48, 50, "#e8c9a8", "#a8493f") + house(-196, 40, 70, "#c9d6d2", "#5a6f86") + house(-150, 54, 46, "#f0dcc0", "#8a4a3a"),
      ),
      path(
        `M${n(w * 0.52)} ${n(sea + 60 * u)}Q${n(w * 0.6)} ${n(sea - 40 * u)} ${n(w * 0.7)} ${n(sea - 46 * u)}Q${n(w * 0.9)} ${n(sea - 60 * u)} ${w} ${n(sea - 20 * u)}V${n(sea + 80 * u)}Z`,
        gradient([
          [0, "#56714f"],
          [0.5, "#4a3f42"],
          [1, "#2a2a38"],
        ]),
      ),
      at(
        lx,
        sea - 44 * u,
        u * 1.05,
        path("M-30 0L-19-196H19L30 0Z", "#fbf5ea") +
          times(3, (i) => path(`M${-27.5 + i * 3.8} ${-30 - i * 62}H${27.5 - i * 3.8}L${25.8 - i * 3.8} ${-60 - i * 62}H${-25.8 + i * 3.8}Z`, "#cf4336")) +
          rect(-26, -204, 52, 9, "#2c3340") +
          rect(-14, -232, 28, 28, "#ffeeb0") +
          path("M-20-232L0-256L20-232Z", "#cf4336"),
      ),
      glow(lx, sea - 272 * u, 120 * u, "#fff6c9", 1),
      at(w * 0.36, h * 0.79, u * 1.5, boat),
      at(w * 0.13, h * 0.7, u * 0.75, boat),
      fog(sea - 30 * u, 90 * u, "#fff1dc", 0.55),
      times(7, () => at(r(w * 0.1, w * 0.6), r(h * 0.28, h * 0.5), u * r(0.6, 1.2), path("M-18-5Q-8-12 0 0Q8-12 18-5Q8-6 0 5Q-8-6-18-5Z", "#fff"))),
      at(0, h, u * 1.3, times(7, (i) => rect(-20 + i * 46, -48 - (i % 2) * 5, 13, 60, "#241c22")) + rect(-30, -40, 330, 13, "#34282d")),
    ];
  },
  // A machine in front of a volcano.
  "amazon-amzn1.adg.product.demo"({ w, h, r, u, gradient, sky, glow, ridge, clouds, fog }) {
    const steel = gradient([
      [0, "#5b4a52"],
      [1, "#150d12"],
    ]);
    const mech = [
      path("M-62 0L-52-86L-22-92L-18-40L-24 0Z", steel),
      path("M62 0L52-86L22-92L18-40L24 0Z", steel),
      rect(-76, -8, 60, 14, "#0d080b"),
      rect(16, -8, 60, 14, "#0d080b"),
      path("M-70-196L-44-226H44L70-196L52-88H-52Z", steel, 'stroke="#ff6a3a" stroke-opacity="0.55" stroke-width="2"'),
      path("M-24-226L-18-256H18L24-226Z", steel),
      rect(-14, -246, 28, 8, "#ff3b1f"),
      path("M-70-200L-118-190L-126-140L-96-134L-66-168Z", steel),
      path("M70-200L118-190L126-140L96-134L66-168Z", steel),
      rect(-124, -140, 26, 84, steel),
      path("M-130-56H-92L-96-26H-126Z", "#0d080b"),
      rect(96, -150, 34, 60, steel),
      rect(100, -128, 128, 20, steel),
      rect(206, -132, 26, 28, "#0d080b"),
      circle(0, -156, 17, "#ff7a2f"),
      circle(0, -156, 9, "#fff0c0"),
      times(4, (i) => rect(-38 + i * 21, -118, 13, 5, "#ff8a4a", 'opacity="0.8"')),
    ].join("");
    const [vx, vy] = [w * 0.5, h * 0.42];
    return [
      sky("#12060a", "#4a0f12", "#b5321a", "#ff8a3a"),
      clouds("#2a0f12", 0.004 / u, 0.95, 0.42),
      glow(vx, vy, 420 * u, "#ff7a2f", 1),
      path(
        `M${n(vx - 420 * u)} ${n(h * 0.78)}L${n(vx - 70 * u)} ${n(vy)}L${n(vx - 20 * u)} ${n(vy + 14 * u)}L${n(vx + 60 * u)} ${n(vy)}L${n(vx + 420 * u)} ${n(h * 0.78)}Z`,
        gradient([
          [0, "#5a1a16"],
          [1, "#1a090c"],
        ]),
      ),
      times(5, (i) =>
        path(
          `M${n(vx + (i - 2) * 24 * u)} ${n(vy + 8 * u)}q${n((i - 2) * 20 * u)} ${n(70 * u)} ${n((i - 2) * 34 * u)} ${n(110 * u)}t${n((i - 2) * 44 * u)} ${n(150 * u)}`,
          "none",
          `stroke="${i % 2 ? "#ffb03a" : "#ff5a1f"}" stroke-width="${n((9 - Math.abs(i - 2) * 2) * u)}" stroke-linecap="round"`,
        ),
      ),
      times(20, () =>
        path(
          `M${n(vx + r(-30, 30) * u)} ${n(vy)}q${n(r(-90, 90) * u)} ${n(-r(60, 170) * u)} ${n(r(-190, 190) * u)} ${n(-r(-10, 90) * u)}`,
          "none",
          `stroke="#ffc65a" stroke-width="${n(r(1.5, 4) * u)}" stroke-linecap="round" opacity="0.8"`,
        ),
      ),
      ridge(h * 0.75, h * 0.07, "#2a0d10"),
      times(Math.round(w / (80 * u)), (i) => rect(i * 80 * u + r(-20, 20) * u, h * r(0.64, 0.74), r(18, 40) * u, h * 0.3, "#1a090c")),
      fog(h * 0.62, h * 0.26, "#ff6a2a", 0.5),
      glow(vx + 20 * u, h * 0.72, 300 * u, "#ff8a3a", 0.5),
      at(vx - 20 * u, h * 0.915, u * 1.15, mech),
      glow(vx - 20 * u, h * 0.915 - 180 * u, 80 * u, "#ffb060", 0.9),
      ridge(h * 0.94, h * 0.035, "#0d0508"),
      at(w * 0.2, h * 0.94, u * 1.2, person("#050203")),
      times(110, () => circle(r(0, w), r(0, h), r(1, 4.5) * u, r() < 0.5 ? "#ffb03a" : "#ff6a2a", `opacity="${n(r(0.4, 1))}"`)),
    ];
  },
};

// How each title is set: font, size on the cover, spacing, fill from top to bottom, outline.
const SERIF = "FreeSerif, DejaVu Serif, Liberation Serif, Georgia, serif";
const SANS = "Inter, DejaVu Sans, Liberation Sans, Arial, sans-serif";
const MONO = "DejaVu Sans Mono, Liberation Mono, monospace";
const TITLES = {
  starfall: [SANS, 74, 4, "#ffffff", "#ffc79a", "#1b0f3a"],
  ironvale: [SERIF, 88, 2, "#fff3cf", "#f2b13d", "#2a0f0c"],
  "neon-drift": [`${SANS}; font-style: italic`, 92, -1, "#7df6ff", "#ff5fc4", "#1a0338"],
  lantern: [SERIF, 84, 1, "#fff6d8", "#ffc766", "#04110f"],
  "hollow-tide": [SANS, 100, 6, "#ffffff", "#c9f7ff", "#073452"],
  "pixel-garden": [MONO, 92, -2, "#ffffff", "#fff3a8", "#21633a"],
  frostbound: [SERIF, 82, 1, "#ffffff", "#bfe9ff", "#0a2744"],
  moonlit: [SERIF, 96, 2, "#fff8e3", "#ffd59a", "#1a1040"],
  verdant: [SERIF, 92, 1, "#ffffff", "#f3ffd0", "#144332"],
  rustwood: [`${SANS}; font-style: italic`, 92, -2, "#ffffff", "#ffe2ae", "#6b230f"],
  "epic-Juniper": [SANS, 88, 0, "#ffffff", "#ffe9a8", "#1d3f91"],
  "gog-2093": [SERIF, 104, 2, "#ffffff", "#fff0d6", "#28506f"],
  "amazon-amzn1.adg.product.demo": [SANS, 88, 3, "#fff1d6", "#ff8a4a", "#1f070a"],
};

const svg = ({ w, h, defs }, body) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><defs>${defs.join("")}</defs>${body}</svg>`;

/** A 1920×1080 picture from a game, without its title; each `number` gives another one. */
export function sceneSvg(id, number) {
  const c = canvas(1920, 1080, `${id}-${number}`);
  const body = SCENES[id](c, number).join("");
  return svg(c, body);
}

/** A game's 600×900 cover (SteamGridDB's grid size), with its title. */
export function coverSvg(id, name) {
  const c = canvas(600, 900, id);
  const body = SCENES[id](c, 0).join("");
  const [font, size, spacing, from, to, outline] = TITLES[id];
  const lines = name.toUpperCase().split(" ");
  // "THE LANTERN KEEPER": a short word goes above the next one, smaller.
  const sizes = lines.map((line) => (line.length < 4 && lines.length > 2 ? size * 0.5 : Math.min(size, (540 / line.length) * (font === MONO ? 1.66 : 1.42))));
  // Below the marks Laufzeit puts in a card's upper corners.
  let y = 138;
  const text = lines
    .map((line, i) => {
      y += sizes[i] * (i ? 0.95 : 0.76);
      return `<text x="300" y="${n(y)}" font-size="${n(sizes[i])}">${escapeXml(line)}</text>`;
    })
    .join("");
  const fill = c.gradient([
    [0, from],
    [1, to],
  ]);
  // The scene starts below the top, for the title; the title's color covers the gap and fades out.
  const TOP = 62;
  const height = y + 170;
  const shade = rect(
    0,
    0,
    600,
    height,
    c.gradient([
      [0, outline],
      [(TOP + 2) / height, outline],
      [0.6, outline, 0.4],
      [1, outline, 0],
    ]),
  );
  const style = `font-family: ${font}; font-weight: 800; letter-spacing: ${spacing}px; paint-order: stroke; stroke-linejoin: round`;
  return svg(
    c,
    `<g transform="translate(0 ${TOP})">${body}</g>${shade}<g style="${style}" text-anchor="middle" fill="${fill}" stroke="${outline}" stroke-width="12">${text}</g>`,
  );
}
