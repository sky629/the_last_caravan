#!/usr/bin/env node
// 이펙트 그림(`crates/client/assets/fx/*.png`)과 그 표(`crates/client/src/fx/table.rs`)를 만듭니다.
//
// 이펙트는 pixelfx(https://github.com/patch-gg/pixelfx, MIT)의 코드가 그린 것입니다. 이 스크립트는 pixelfx의 체크아웃에서 아래 목록의 이펙트를
// 프레임마다 그리고, 모든 프레임에서 비어 있는 가장자리를 잘라 낸 뒤, 프레임을 격자로 놓은 PNG 하나와 Rust 표의 한 줄로 내보냅니다.
// 그림 파일과 표는 저장소에 커밋하므로, 게임을 빌드할 때는 pixelfx와 Node가 필요하지 않습니다.
//
// 실행: node scripts/fx-sheets.mjs <pixelfx 체크아웃의 폴더>
//       (예: git clone https://github.com/patch-gg/pixelfx ../pixelfx && node scripts/fx-sheets.mjs ../pixelfx)
// 확인용 그림도 함께 만들려면 FX_PREVIEW_DIR=<폴더>를 줍니다. 이펙트마다 고른 프레임을 지면의 색 위에 놓고 기준점을 표시한 PNG가 그 폴더에 생깁니다.
// 필요한 것: Node 18 이상. 그림을 만든 pixelfx의 판은 0.3.1입니다.

import { mkdirSync, readdirSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const REPO = join(dirname(fileURLToPath(import.meta.url)), "..");
const SHEET_DIR = join(REPO, "crates/client/assets/fx");
const TABLE = join(REPO, "crates/client/src/fx/table.rs");
// 그림 한 장의 한 변의 한계(픽셀)입니다. 웹의 그래픽 기능(WebGL2)이 반드시 지원하는 가장 작은 텍스처의 크기입니다.
const SHEET_LIMIT = 2048;

// 색의 계단입니다. 어두운 색에서 밝은 색의 순서입니다.
const EMBER = ["#2a0c10", "#5c1414", "#a3241a", "#e0481c", "#ff8a2a", "#ffc23d", "#fff0a0"];
const BLOOD = ["#2a0508", "#5c0d12", "#8f141a", "#c21f24", "#e8423c", "#ff8a7a", "#ffffff"];
const GOLD = ["#1a0f05", "#4a2c08", "#86520c", "#c48412", "#f0b424", "#ffe066", "#fff6c4", "#ffffff"];
const ROAR = ["#2a0c10", "#5c1414", "#a3241a", "#e0481c", "#ff8a2a", "#ffc23d", "#fff0a0", "#ffffff"];

// 내보낼 이펙트의 목록입니다. 표의 순서가 이 순서입니다.
//   name   Rust의 `Fx`에서 쓰는 이름입니다. 파일 이름은 이 이름을 소문자와 밑줄로 바꾼 것입니다.
//   id     pixelfx의 이펙트입니다.
//   fps    1초에 그릴 프레임의 수입니다. 낮을수록 그림 파일이 작습니다.
//   opts   pixelfx의 이펙트에 넘기는 값입니다(색의 계단, 크기 등).
//   from   이 시각(초)보다 앞의 프레임을 버립니다. 이펙트의 준비 동작을 건너뛸 때 씁니다.
//   to     이 시각(초)보다 뒤의 프레임을 버립니다. 길게 남는 연기를 자를 때 씁니다.
//   pivot  기준점을 pixelfx의 원점에서 옮기는 픽셀 수입니다(오른쪽, 아래쪽이 양수). 기준점은 화면에서 이펙트가 놓이는 자리에 오는 점입니다.
const EFFECTS = [
  // 근접 공격. 기준점은 휘두르는 사람의 몸의 가운데이고, 그림은 오른쪽을 향합니다.
  { name: "SwordSlash", id: "melee/sword-slash", fps: 15, pivot: [0, -19] },
  { name: "GreatSlash", id: "melee/sword-slash", fps: 15, pivot: [0, -19], opts: { radius: 52, palette: EMBER } },
  { name: "Thrust", id: "melee/thrust", fps: 15, pivot: [0, -20] },
  // 맞은 자리. 기준점은 맞은 점입니다.
  { name: "HitSpark", id: "impacts/hit-spark", fps: 15, pivot: [0, -20] },
  { name: "BloodSpark", id: "impacts/hit-spark", fps: 15, pivot: [0, -20], opts: { palette: BLOOD, seed: 7 } },
  { name: "BluntHit", id: "impacts/blunt-hit", fps: 15, pivot: [0, -22] },
  { name: "Zap", id: "lightning/zap-hit", fps: 15 },
  // 소총. 기준점은 총구 아래의 바닥과 탄환이 닿은 곳 아래의 바닥입니다. 높이는 플레이어의 가슴 높이입니다.
  { name: "MuzzleFlash", id: "projectiles/muzzle-pistol", fps: 12, opts: { height: 12 } },
  { name: "BulletImpact", id: "impacts/bullet-impact", fps: 12, opts: { height: 12 } },
  // 바닥에서 일어나는 것. 기준점은 바닥의 한 점입니다.
  { name: "Poof", id: "spawn/poof", fps: 12 },
  { name: "DustRing", id: "impacts/heavy-landing", fps: 12 },
  { name: "GroundSlam", id: "impacts/ground-slam", fps: 10 },
  { name: "Shockwave", id: "lightning/thunderclap", fps: 12, opts: { palette: ROAR, sparks: ["#ffffff", "#fff0a0", "#ffc23d", "#e0481c"] } },
  { name: "Portal", id: "spawn/spawn-portal", fps: 10 },
  { name: "DarkBurst", id: "shadow/dark-explosion", fps: 10 },
  { name: "Wreck", id: "explosions/dirt-explosion", fps: 10, to: 2.6 },
  { name: "Firework", id: "explosions/firework-burst", fps: 10 },
  { name: "CollectBurst", id: "pickups/collect-burst", fps: 12, opts: { palette: GOLD } },
  { name: "HealRing", id: "holy/heal-aoe", fps: 10, opts: { reach: 64 } },
  // 되풀이하는 것.
  { name: "StunStars", id: "status/stunned", fps: 12 },
  { name: "Blessing", id: "holy/blessing", fps: 10 },
];

const pixelfx = process.argv[2];
if (!pixelfx) {
  console.error("usage: node scripts/fx-sheets.mjs <pixelfx checkout>");
  process.exit(1);
}
const load = (file) => import(pathToFileURL(resolve(pixelfx, file)).href);
const { loadEffect, renderFrames, canvas, pickFrames, upscale } = await load("tools/lib/fxlib.mjs");
const { encodePNG } = await load("tools/lib/png.mjs");

const snake = (name) => name.replace(/[A-Z]/g, (c, i) => (i ? "_" : "") + c.toLowerCase());

// 이펙트 하나를 그려서 잘라 낸 프레임들과 그 규격을 돌려줍니다.
async function render(effect) {
  const fx = await loadEffect(effect.id);
  const r = renderFrames(fx, { fps: effect.fps, bg: "none", actor: false, options: effect.opts });
  const frames = r.frames
    .filter((f) => f.t >= (effect.from ?? 0) - 1e-6 && f.t <= (effect.to ?? Infinity) + 1e-6)
    .map((f) => f.clear);
  // 모든 프레임에서 한 점이라도 보이는 범위입니다.
  let x0 = r.w, y0 = r.h, x1 = -1, y1 = -1;
  for (const px of frames)
    for (let y = 0; y < r.h; y++)
      for (let x = 0; x < r.w; x++)
        if (px[(y * r.w + x) * 4 + 3]) {
          if (x < x0) x0 = x;
          if (x > x1) x1 = x;
          if (y < y0) y0 = y;
          if (y > y1) y1 = y;
        }
  if (x1 < 0) throw new Error(`${effect.id}: every frame is empty`);
  const w = x1 - x0 + 1, h = y1 - y0 + 1;
  const cut = frames.map((px) => {
    const out = new Uint8ClampedArray(w * h * 4);
    for (let y = 0; y < h; y++) out.set(px.subarray(((y0 + y) * r.w + x0) * 4, ((y0 + y) * r.w + x0 + w) * 4), y * w * 4);
    return out;
  });
  const [ox, oy] = fx.meta.origin, [px, py] = effect.pivot ?? [0, 0];
  return { ...effect, file: `${snake(effect.name)}.png`, w, h, frames: cut, pivot: [ox + px - x0, oy + py - y0], looped: !!fx.meta.loop };
}

// 프레임을 격자로 놓습니다. 가로와 세로가 비슷하도록 열의 수를 고르고, 한 변이 한계를 넘으면 멈춥니다.
function sheet(e) {
  const n = e.frames.length, columns = Math.min(n, Math.max(1, Math.ceil(Math.sqrt((n * e.h) / e.w)))), rows = Math.ceil(n / columns);
  const W = columns * e.w, H = rows * e.h;
  if (W > SHEET_LIMIT || H > SHEET_LIMIT) throw new Error(`${e.name}: the sheet is ${W}x${H}, over ${SHEET_LIMIT}. Lower fps or cut it with "to".`);
  const img = new Uint8ClampedArray(W * H * 4);
  e.frames.forEach((px, i) => {
    const X = (i % columns) * e.w, Y = Math.floor(i / columns) * e.h;
    for (let y = 0; y < e.h; y++) img.set(px.subarray(y * e.w * 4, (y + 1) * e.w * 4), ((Y + y) * W + X) * 4);
  });
  return { columns, W, H, png: encodePNG(W, H, img) };
}

// 확인용 그림입니다. 고른 프레임을 지면의 색 위에 두 배로 놓고 기준점에 빨간 점을 찍습니다.
function preview(e) {
  const picks = pickFrames(e.frames.length, 8), k = 2, gap = 6;
  const img = canvas(gap + picks.length * (e.w * k + gap), e.h * k + 26, [20, 18, 18, 255]);
  img.text(`${e.name}  ${e.id}  ${e.w}x${e.h}  ${e.frames.length}f@${e.fps}  pivot ${e.pivot}`, gap, 6, 2, [230, 230, 200]);
  picks.forEach((fi, j) => {
    const cell = canvas(e.w, e.h, [55, 74, 50, 255]);
    cell.paste(e.frames[fi], e.w, e.h, 0, 0);
    cell.rect(e.pivot[0] - 1, e.pivot[1] - 1, 2, 2, [255, 0, 0, 255]);
    img.paste(upscale(cell.data, e.w, e.h, k), e.w * k, e.h * k, gap + j * (e.w * k + gap), 22);
  });
  return img.png();
}

// 이펙트 하나의 규격을 Rust의 상수로 적습니다.
const spec = (e, columns) => `const ${snake(e.name).toUpperCase()}: FxSpec = FxSpec {
    file: "${e.file}",
    cell: UVec2::new(${e.w}, ${e.h}),
    pivot: IVec2::new(${e.pivot[0]}, ${e.pivot[1]}),
    columns: ${columns},
    frames: ${e.frames.length},
    fps: ${e.fps},
    looped: ${e.looped},
};`;

mkdirSync(SHEET_DIR, { recursive: true });
mkdirSync(dirname(TABLE), { recursive: true });
const previewDir = process.env.FX_PREVIEW_DIR;
if (previewDir) mkdirSync(previewDir, { recursive: true });
const specs = [];
let pixels = 0;
for (const effect of EFFECTS) {
  const e = await render(effect), s = sheet(e);
  writeFileSync(join(SHEET_DIR, e.file), s.png);
  if (previewDir) writeFileSync(join(previewDir, e.file), preview(e));
  specs.push(spec(e, s.columns));
  pixels += s.W * s.H;
  console.log(`${e.name.padEnd(13)} ${e.id.padEnd(28)} ${`${e.w}x${e.h}`.padEnd(8)} ${String(e.frames.length).padStart(3)}f  ${s.W}x${s.H}  ${(s.png.length / 1024).toFixed(0)}KB`);
}
// 목록에서 빠진 이펙트의 그림을 지웁니다.
const kept = new Set(EFFECTS.map((e) => `${snake(e.name)}.png`));
for (const file of readdirSync(SHEET_DIR)) if (file.endsWith(".png") && !kept.has(file)) unlinkSync(join(SHEET_DIR, file));

const names = EFFECTS.map((e) => e.name);
writeFileSync(
  TABLE,
  `//! 이펙트 그림의 표입니다. \`scripts/fx-sheets.mjs\`가 만든 파일이므로 손으로 고치지 않습니다.
//! 이펙트를 더하거나 바꾸려면 그 스크립트의 목록을 고치고 다시 실행합니다. 그림 파일(\`assets/fx/*.png\`)도 그 스크립트가 함께 만듭니다.

use bevy::math::{IVec2, UVec2};

use super::sheet::FxSpec;

${specs.join("\n\n")}

/// 이펙트 그림 파일마다 하나씩 있는 이름입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fx {
${names.map((n) => `    ${n},`).join("\n")}
}

impl Fx {
    pub const ALL: [Fx; ${names.length}] = [
${names.map((n) => `        Fx::${n},`).join("\n")}
    ];

    /// \`Fx::ALL\`에서 이 그림의 자리입니다.
    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn spec(self) -> &'static FxSpec {
        match self {
${names.map((n) => `            Fx::${n} => &${snake(n).toUpperCase()},`).join("\n")}
        }
    }

    /// 그림 파일의 내용입니다.
    pub fn png(self) -> &'static [u8] {
        match self {
${EFFECTS.map((e) => `            Fx::${e.name} => include_bytes!("../../assets/fx/${snake(e.name)}.png"),`).join("\n")}
        }
    }
}
`,
);
console.log(`${EFFECTS.length} sheets, ${(pixels / 1e6).toFixed(1)}M pixels in all (${((pixels * 4) / 1048576).toFixed(0)}MB as textures)`);
