import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const SIZE = 256;
const SCALE = SIZE / 512;
const outputDir = fileURLToPath(new URL("../public/textures/", import.meta.url));
mkdirSync(outputDir, { recursive: true });

function seededRandom(seed) {
  let state = seed | 0;
  return () => {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return (state >>> 0) / 4294967296;
  };
}

function hash01(x, y, seed) {
  let value = (x * 374761393 + y * 668265263 + seed * 1442695041) | 0;
  value = ((value ^ (value >>> 13)) * 1274126177) | 0;
  return ((value ^ (value >>> 16)) >>> 0) / 4294967295;
}

const signedHash = (x, y, seed) => hash01(x, y, seed) * 2 - 1;
const smoothstep = (value) => value * value * (3 - 2 * value);
const mix = (a, b, amount) => a + (b - a) * amount;
const channel = (value) => Math.max(0, Math.min(255, Math.round(value)));

function noise(x, y, scaleX, scaleY, seed) {
  const px = x / (scaleX * SCALE);
  const py = y / (scaleY * SCALE);
  const x0 = Math.floor(px);
  const y0 = Math.floor(py);
  const tx = smoothstep(px - x0);
  const ty = smoothstep(py - y0);
  const top = mix(hash01(x0, y0, seed), hash01(x0 + 1, y0, seed), tx);
  const bottom = mix(hash01(x0, y0 + 1, seed), hash01(x0 + 1, y0 + 1, seed), tx);
  return mix(top, bottom, ty);
}

function pixels(painter) {
  const data = new Uint8Array(SIZE * SIZE * 3);
  for (let y = 0; y < SIZE; y += 1) {
    for (let x = 0; x < SIZE; x += 1) {
      const pixel = painter(x, y);
      const index = (y * SIZE + x) * 3;
      data[index] = channel(pixel[0]);
      data[index + 1] = channel(pixel[1]);
      data[index + 2] = channel(pixel[2]);
    }
  }
  return data;
}

function paint(seed, painter) {
  const random = seededRandom(seed);
  return pixels((x, y) => painter(x, y, Math.floor(random() * 2147483647)));
}

function makeSet(seed, mapPainter, bumpPainter, roughnessPainter) {
  const random = seededRandom(seed);
  const textureSeed = Math.floor(random() * 2147483647);
  return {
    map: pixels((x, y) => mapPainter(x, y, textureSeed)),
    bump: pixels((x, y) => bumpPainter(x, y, textureSeed)),
    roughness: pixels((x, y) => roughnessPainter(x, y, textureSeed)),
  };
}

const crcTable = new Uint32Array(256);
for (let n = 0; n < 256; n += 1) {
  let c = n;
  for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  crcTable[n] = c >>> 0;
}

function crc32(data) {
  let crc = 0xffffffff;
  for (const byte of data) crc = crcTable[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const result = Buffer.alloc(data.length + 12);
  result.writeUInt32BE(data.length, 0);
  result.write(type, 4, 4, "ascii");
  result.set(data, 8);
  result.writeUInt32BE(crc32(result.subarray(4, 8 + data.length)), 8 + data.length);
  return result;
}

function paeth(a, b, c) {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
}

function encodePng(rgb) {
  let grayscale = true;
  for (let index = 0; index < rgb.length; index += 3) {
    if (rgb[index] !== rgb[index + 1] || rgb[index] !== rgb[index + 2]) {
      grayscale = false;
      break;
    }
  }
  const bpp = grayscale ? 1 : 3;
  const rowBytes = SIZE * bpp;
  const source = Buffer.alloc(rowBytes * SIZE);
  for (let y = 0; y < SIZE; y += 1) {
    for (let x = 0; x < SIZE; x += 1) {
      const from = (y * SIZE + x) * 3;
      const to = y * rowBytes + x * bpp;
      source[to] = rgb[from];
      if (!grayscale) {
        source[to + 1] = rgb[from + 1];
        source[to + 2] = rgb[from + 2];
      }
    }
  }
  const filtered = Buffer.alloc((rowBytes + 1) * SIZE);
  const candidates = [0, 1, 2, 3, 4].map(() => Buffer.alloc(rowBytes));
  for (let y = 0; y < SIZE; y += 1) {
    let bestFilter = 0;
    let bestScore = Infinity;
    for (let filter = 0; filter <= 4; filter += 1) {
      let score = 0;
      for (let x = 0; x < rowBytes; x += 1) {
        const value = source[y * rowBytes + x];
        const left = x >= bpp ? source[y * rowBytes + x - bpp] : 0;
        const up = y > 0 ? source[(y - 1) * rowBytes + x] : 0;
        const upLeft = y > 0 && x >= bpp ? source[(y - 1) * rowBytes + x - bpp] : 0;
        let encoded;
        if (filter === 0) encoded = value;
        else if (filter === 1) encoded = value - left;
        else if (filter === 2) encoded = value - up;
        else if (filter === 3) encoded = value - Math.floor((left + up) / 2);
        else encoded = value - paeth(left, up, upLeft);
        encoded &= 255;
        candidates[filter][x] = encoded;
        score += Math.min(encoded, 256 - encoded);
      }
      if (score < bestScore) {
        bestScore = score;
        bestFilter = filter;
      }
    }
    const target = y * (rowBytes + 1);
    filtered[target] = bestFilter;
    candidates[bestFilter].copy(filtered, target + 1);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(SIZE, 0);
  ihdr.writeUInt32BE(SIZE, 4);
  ihdr[8] = 8;
  ihdr[9] = grayscale ? 0 : 2;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(filtered, { level: 9, memLevel: 9, strategy: 3 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function concreteJoint(x, y) {
  const distance = Math.min(Math.abs(x - SIZE / 2), Math.abs(y - SIZE / 2));
  const innerWidth = 1.25 * SCALE;
  const outerWidth = 3.25 * SCALE;
  if (distance < innerWidth) return 1;
  if (distance < outerWidth) return ((outerWidth - distance) / (2 * SCALE)) * 0.32;
  return 0;
}

function createConcrete(seed) {
  return makeSet(seed,
    (x, y, s) => {
      const broad = noise(x, y, 96, 96, s);
      const medium = noise(x, y, 17, 17, s + 1);
      const grain = signedHash(x, y, s + 2);
      const aggregate = hash01(x, y, s + 3) > 0.982 ? signedHash(x, y, s + 4) * 30 : 0;
      const oil = Math.min(1, Math.max(0, noise(x, y, 118, 82, s + 5) - 0.55) * 3.4);
      const joint = concreteJoint(x, y);
      const value = 112 + (broad - 0.5) * 26 + (medium - 0.5) * 15 + grain * 6 + aggregate - oil * 27 - joint * 34;
      return [value + 4, value + 2, value - 3 - oil * 3];
    },
    (x, y, s) => {
      const grain = signedHash(x, y, s + 2);
      const aggregate = hash01(x, y, s + 3) > 0.982 ? signedHash(x, y, s + 4) * 46 : 0;
      const trowel = noise(x, y, 72, 25, s + 6);
      const value = 132 + grain * 13 + aggregate + (trowel - 0.5) * 18 - concreteJoint(x, y) * 62;
      return [value, value, value];
    },
    (x, y, s) => {
      const medium = noise(x, y, 17, 17, s + 1);
      const oil = Math.min(1, Math.max(0, noise(x, y, 118, 82, s + 5) - 0.55) * 3.4);
      const grain = signedHash(x, y, s + 7);
      const value = 220 + (medium - 0.5) * 26 + grain * 9 - oil * 92 + concreteJoint(x, y) * 13;
      return [value, value, value];
    });
}

function createKnots(seed) {
  const random = seededRandom(seed);
  return Array.from({ length: 5 }, () => ({
    x: (35 + random() * 442) * SCALE,
    y: (20 + random() * 472) * SCALE,
    rx: (13 + random() * 22) * SCALE,
    ry: (4 + random() * 7) * SCALE,
  }));
}

function knotDistance(x, y, knots) {
  let nearest = 10;
  for (const knot of knots) {
    const dx = (x - knot.x) / knot.rx;
    const dy = (y - knot.y) / knot.ry;
    nearest = Math.min(nearest, Math.sqrt(dx * dx + dy * dy));
  }
  return nearest;
}

function createButcherBlock(seed) {
  const staveSize = 64 * SCALE;
  let knots;
  const ensureKnots = (s) => { if (!knots) knots = createKnots(s); };
  return makeSet(seed,
    (x, y, s) => {
      ensureKnots(s);
      const stave = Math.floor(y / staveSize);
      const localY = y % staveSize;
      const staveTone = signedHash(0, stave, s) * 15;
      const walnut = hash01(1, stave, s) > 0.73;
      const warp = noise(x, y, 92, 9, s + stave) * 8;
      const fiber = Math.sin((y / SCALE) * 2.25 + warp + stave * 1.7) * 4 + (noise(x, y, 74, 2.2, s + 11) - 0.5) * 24;
      const pore = signedHash(x, y, s + 12) * 2.5;
      const knot = knotDistance(x, y, knots);
      const knotDark = knot < 1.35 ? Math.max(0, 1 - knot / 1.35) * 52 + Math.sin(knot * 27) * 4 : 0;
      const seam = localY < 2 * SCALE ? 42 - (localY / SCALE) * 13 : localY < 4 * SCALE ? -7 : 0;
      const base = (walnut ? 116 : 164) + staveTone + fiber + pore - knotDark - seam;
      return walnut ? [base + 8, base * 0.68, base * 0.43] : [base + 15, base * 0.76, base * 0.47];
    },
    (x, y, s) => {
      const stave = Math.floor(y / staveSize);
      const localY = y % staveSize;
      const warp = noise(x, y, 92, 9, s + stave) * 8;
      const fiber = Math.sin((y / SCALE) * 2.25 + warp + stave * 1.7) * 8 + (noise(x, y, 74, 2.2, s + 11) - 0.5) * 25;
      const knot = knotDistance(x, y, knots);
      const knotGrain = knot < 1.35 ? Math.sin(knot * 27) * 17 : 0;
      const seam = localY < 2 * SCALE ? 58 : localY < 4 * SCALE ? -9 : 0;
      const value = 135 + fiber + knotGrain - seam + signedHash(x, y, s + 12) * 4;
      return [value, value, value];
    },
    (x, y, s) => {
      const stave = Math.floor(y / staveSize);
      const grain = noise(x, y, 74, 2.2, s + 11);
      const handWear = noise(x, y, 130, 100, s + 20);
      const value = 157 + grain * 33 + handWear * 24 + signedHash(x, y, s + 21) * 5 + (y % staveSize < 2 * SCALE ? 25 : 0) + (stave % 2) * 3;
      return [value, value, value];
    });
}

function brickCoordinates(x, y) {
  const rowHeight = 64 * SCALE;
  const brickWidth = 128 * SCALE;
  const row = Math.floor(y / rowHeight);
  const shiftedX = (x + (row % 2) * rowHeight) % SIZE;
  return { row, column: Math.floor(shiftedX / brickWidth), bx: shiftedX % brickWidth, by: y % rowHeight };
}

function createBrick(seed) {
  const mortarSize = 6 * SCALE;
  return makeSet(seed,
    (x, y, s) => {
      const brick = brickCoordinates(x, y);
      const mortar = brick.bx < mortarSize || brick.by < mortarSize;
      const grain = signedHash(x, y, s + 1);
      const cloud = noise(x, y, 34, 23, s + 2) - 0.5;
      if (mortar) {
        const value = 119 + cloud * 19 + grain * 10;
        return [value + 5, value + 2, value - 4];
      }
      const brickTone = signedHash(brick.column, brick.row, s + 3) * 20;
      const edgeDistance = Math.min(brick.bx - mortarSize, 127 * SCALE - brick.bx, brick.by - mortarSize, 63 * SCALE - brick.by);
      const edgeWear = Math.max(0, 1 - edgeDistance / (7 * SCALE)) * 17;
      const pit = hash01(x, y, s + 4) > 0.974 ? 27 : 0;
      const value = 128 + brickTone + cloud * 31 + grain * 8 - edgeWear - pit;
      return [value + 30, value * 0.69, value * 0.51];
    },
    (x, y, s) => {
      const brick = brickCoordinates(x, y);
      const mortar = brick.bx < mortarSize || brick.by < mortarSize;
      const grain = signedHash(x, y, s + 1);
      if (mortar) {
        const value = 67 + grain * 12 + noise(x, y, 12, 12, s + 5) * 18;
        return [value, value, value];
      }
      const pit = hash01(x, y, s + 4) > 0.974 ? 62 : 0;
      const value = 148 + grain * 18 + (noise(x, y, 18, 12, s + 6) - 0.5) * 31 - pit;
      return [value, value, value];
    },
    (x, y, s) => {
      const brick = brickCoordinates(x, y);
      const mortar = brick.bx < mortarSize || brick.by < mortarSize;
      const value = (mortar ? 237 : 202) + signedHash(x, y, s + 7) * 16 + noise(x, y, 24, 20, s + 8) * 15;
      return [value, value, value];
    });
}

function createBrushedMetal(seed) {
  return makeSet(seed,
    (x, y, s) => {
      const line = signedHash(0, y, s) * 15;
      const hairline = signedHash(x, y, s + 1) * 5;
      const longGrain = (noise(x, y, 110, 1.5, s + 2) - 0.5) * 23;
      const scratch = hash01(0, y, s + 3) > 0.987 ? 22 : 0;
      const value = 164 + line + hairline + longGrain + scratch;
      return [value - 3, value, value + 4];
    },
    (x, y, s) => {
      const line = signedHash(0, y, s) * 24;
      const hairline = signedHash(x, y, s + 1) * 9;
      const value = 128 + line + hairline + (noise(x, y, 110, 1.5, s + 2) - 0.5) * 26;
      return [value, value, value];
    },
    (x, y, s) => {
      const line = signedHash(0, y, s + 4) * 23;
      const value = 103 + line + signedHash(x, y, s + 5) * 8 + noise(x, y, 90, 2, s + 6) * 31;
      return [value, value, value];
    });
}

function pebbleDistance(x, y, seed) {
  const cellSize = 13 * SCALE;
  const cellX = Math.floor(x / cellSize);
  const cellY = Math.floor(y / cellSize);
  let nearest = 1000;
  for (let offsetY = -1; offsetY <= 1; offsetY += 1) {
    for (let offsetX = -1; offsetX <= 1; offsetX += 1) {
      const gridX = cellX + offsetX;
      const gridY = cellY + offsetY;
      const centerX = (gridX + 0.15 + hash01(gridX, gridY, seed) * 0.7) * cellSize;
      const centerY = (gridY + 0.15 + hash01(gridX, gridY, seed + 1) * 0.7) * cellSize;
      nearest = Math.min(nearest, Math.hypot(x - centerX, y - centerY));
    }
  }
  return Math.min(1, nearest / (8.5 * SCALE));
}

function createLeather(seed) {
  return makeSet(seed,
    (x, y, s) => {
      const pebble = pebbleDistance(x, y, s);
      const mottling = noise(x, y, 70, 70, s + 2) - 0.5;
      const pore = signedHash(x, y, s + 3) * 2;
      const value = 47 + pebble * 22 + mottling * 17 + pore;
      return [value + 19, value * 0.68, value * 0.54];
    },
    (x, y, s) => {
      const pebble = pebbleDistance(x, y, s);
      const value = 67 + pebble * 119 + signedHash(x, y, s + 3) * 7;
      return [value, value, value];
    },
    (x, y, s) => {
      const pebble = pebbleDistance(x, y, s);
      const value = 203 - pebble * 51 + noise(x, y, 70, 70, s + 2) * 24;
      return [value, value, value];
    });
}

function pegHole(x, y) {
  const spacing = 64 * SCALE;
  const dx = (x % spacing) - spacing / 2;
  const dy = (y % spacing) - spacing / 2;
  return Math.sqrt(dx * dx + dy * dy) / SCALE;
}

function createPegboard(seed) {
  return makeSet(seed,
    (x, y, s) => {
      const hole = pegHole(x, y);
      const fiber = (noise(x, y, 85, 2.5, s) - 0.5) * 24 + signedHash(x, y, s + 1) * 4;
      if (hole < 6.8) {
        const depth = 24 + hole * 2 + fiber * 0.15;
        return [depth + 9, depth * 0.72, depth * 0.43];
      }
      const rim = hole < 9.2 ? (hole < 8 ? -23 : 15) : 0;
      const value = 137 + fiber + rim + noise(x, y, 55, 45, s + 2) * 15;
      return [value + 21, value * 0.73, value * 0.43];
    },
    (x, y, s) => {
      const hole = pegHole(x, y);
      const fiber = (noise(x, y, 85, 2.5, s) - 0.5) * 29 + signedHash(x, y, s + 1) * 5;
      let value = 143 + fiber;
      if (hole < 6.8) value = 27 + hole * 2;
      else if (hole < 8) value = 82;
      else if (hole < 9.2) value = 174;
      return [value, value, value];
    },
    (x, y, s) => {
      const hole = pegHole(x, y);
      const value = 190 + noise(x, y, 85, 2.5, s) * 31 + (hole < 6.8 ? 35 : 0);
      return [value, value, value];
    });
}

const sets = {
  concrete: createConcrete(0x1a2b3c4d),
  butcherBlock: createButcherBlock(0x2b3c4d5e),
  brick: createBrick(0x3c4d5e6f),
  brushedMetal: createBrushedMetal(0x4d5e6f70),
  leather: createLeather(0x5e6f7081),
  pegboard: createPegboard(0x6f708192),
};

let totalBytes = 0;
for (const [name, set] of Object.entries(sets)) {
  for (const kind of ["map", "bump", "roughness"]) {
    const file = path.join(outputDir, `${name}_${kind}.png`);
    writeFileSync(file, encodePng(set[kind]));
    totalBytes += statSync(file).size;
  }
}
console.log(`Baked 18 PBR textures (${(totalBytes / 1024).toFixed(1)} KB) into public/textures/.`);
