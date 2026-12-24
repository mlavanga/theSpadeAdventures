// Painted surfaces: every pixel asks a painter what lies there. A painter gets a place and answers with { c, h, r, m, a, g }:
// colour, height in metres, roughness, metal, occlusion and glow. From this come the colour picture, the relief and the gloss.
import { clamp, lerp, ramp } from './maths.mjs'

export function canvas(width, height = width) {
  const cells = width * height
  return {
    width, height, color: new Float32Array(3 * cells), lift: new Float32Array(cells), rough: new Float32Array(cells).fill(0.8),
    metal: new Float32Array(cells), shade: new Float32Array(cells).fill(1), glow: new Float32Array(3 * cells),
    open: new Float32Array(cells).fill(1), metres: new Float32Array(cells), covered: new Uint8Array(cells),
  }
}

export function dab(sheet, at, { c, h = 0, r = 0.8, m = 0, a = 1, g }, metres) {
  for (let i = 0; i < 3; i++) {
    sheet.color[3 * at + i] = c[i]
    sheet.glow[3 * at + i] = g?.[i] ?? 0
  }
  sheet.lift[at] = h
  sheet.rough[at] = r
  sheet.metal[at] = m
  sheet.shade[at] = a
  sheet.metres[at] = metres
  sheet.covered[at] = 1
}

/** Visits every pixel that a triangle of the mesh covers in the texture, with the corners, their shares there, metres per pixel and the number of the triangle. */
export function trace(mesh, size, visit) {
  for (const [index, face] of mesh.f.entries()) {
    const corners = face.map(i => mesh.v[i])
    const [a, b, c] = corners.map(({ t }) => [t[0] * size - 0.5, t[1] * size - 0.5])
    const area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    if (Math.abs(area) < 1e-9) continue
    const [p, q, s] = corners.map(({ o, p }) => o ?? p)
    const [u, w] = [[q[0] - p[0], q[1] - p[1], q[2] - p[2]], [s[0] - p[0], s[1] - p[1], s[2] - p[2]]]
    const real = Math.hypot(u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
    const metres = Math.sqrt(real / Math.abs(area))
    const margin = 0.75 / Math.sqrt(Math.abs(area))
    const [left, right] = [Math.min(a[0], b[0], c[0]), Math.max(a[0], b[0], c[0])]
    const [top, bottom] = [Math.min(a[1], b[1], c[1]), Math.max(a[1], b[1], c[1])]
    for (let y = Math.max(0, Math.floor(top)); y <= Math.min(size - 1, Math.ceil(bottom)); y++) {
      for (let x = Math.max(0, Math.floor(left)); x <= Math.min(size - 1, Math.ceil(right)); x++) {
        const j = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area
        const k = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area
        const i = 1 - j - k
        if (i < -margin || j < -margin || k < -margin) continue
        visit(y * size + x, corners, [i, j, k], metres, index)
      }
    }
  }
}

export const blend = (corners, shares, key) => corners[0][key].map((_, axis) =>
  corners[0][key][axis] * shares[0] + corners[1][key][axis] * shares[1] + corners[2][key][axis] * shares[2])

/**
 * Darkens the paint where the figure is less open. `open(index, shares)` comes from `netOver` of sky.mjs. A piece that is used twice, or
 * seen from both sides, takes the lighter one: the other lies against the body, where nobody sees it.
 */
export function darken(sheet, mesh, open, shade) {
  const lightest = new Float32Array(sheet.open.length).fill(-1)
  trace(mesh, sheet.width, (at, corners, shares, metres, index) => { lightest[at] = Math.max(lightest[at], open(index, shares)) })
  // The paint reaches a little further than the triangles.
  for (let round = 0; round < 3; round++) {
    const before = Float32Array.from(lightest)
    for (let at = 0; at < before.length; at++) {
      if (before[at] >= 0 || !sheet.covered[at]) continue
      for (const other of [at - 1, at + 1, at - sheet.width, at + sheet.width]) lightest[at] = Math.max(lightest[at], before[other] ?? -1)
    }
  }
  for (let at = 0; at < lightest.length; at++) {
    if (lightest[at] < 0) continue
    const shaded = shade([sheet.color[3 * at], sheet.color[3 * at + 1], sheet.color[3 * at + 2]], lightest[at])
    for (let i = 0; i < 3; i++) sheet.color[3 * at + i] = shaded[i]
    sheet.open[at] = lightest[at]
  }
}

/** Carries the paint a little beyond its edges, so that smaller versions of the picture do not mix it with the empty ground. */
export function bleed(sheet, rounds = 6) {
  const { width, height, covered } = sheet
  let edge = new Uint8Array(covered)
  for (let round = 0; round < rounds; round++) {
    const next = new Uint8Array(edge)
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const at = y * width + x
        if (edge[at]) continue
        const from = x > 0 && edge[at - 1] ? at - 1 : x + 1 < width && edge[at + 1] ? at + 1
          : y > 0 && edge[at - width] ? at - width : y + 1 < height && edge[at + width] ? at + width : -1
        if (from < 0) continue
        next[at] = 1
        for (const layer of [sheet.color, sheet.glow]) for (let i = 0; i < 3; i++) layer[3 * at + i] = layer[3 * from + i]
        for (const layer of [sheet.lift, sheet.rough, sheet.metal, sheet.shade, sheet.open, sheet.metres]) layer[at] = layer[from]
      }
    }
    edge = next
  }
}

const byte = x => Math.round(255 * clamp(x))

export function colorPicture({ width, height, color, shade }) {
  const data = new Uint8Array(color.length)
  for (let i = 0; i < data.length; i++) data[i] = byte(color[i] * (0.35 + 0.65 * shade[Math.floor(i / 3)]))
  return { width, height, data }
}

/** Red: occlusion, green: roughness, blue: metal, as glTF wants it. Averages blocks of `step` pixels. */
export function glossPicture({ width, height, rough, metal, shade, open }, step = 2) {
  const [w, h] = [width / step, height / step]
  const data = new Uint8Array(3 * w * h)
  const light = shade.map((share, at) => share * open[at])
  // The engine lets the sky shine on everything, below a hood as well. What is closed in must not reflect it.
  const dull = rough.map((value, at) => lerp(1, value, ramp(0.15, 0.75, open[at])))
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      [light, dull, metal].forEach((layer, i) => {
        let sum = 0
        for (let k = 0; k < step * step; k++) sum += layer[(y * step + Math.floor(k / step)) * width + x * step + k % step]
        data[3 * (y * w + x) + i] = byte(sum / (step * step))
      })
    }
  }
  return { width: w, height: h, data }
}

export function glowPicture({ width, height, glow }, step = 4) {
  const [w, h] = [width / step, height / step]
  const data = new Uint8Array(3 * w * h)
  for (let i = 0; i < data.length; i++) {
    const [x, y] = [Math.floor(i / 3) % w, Math.floor(i / 3 / w)]
    let sum = 0
    for (let k = 0; k < step * step; k++) sum += glow[3 * ((y * step + Math.floor(k / step)) * width + x * step + k % step) + i % 3]
    data[i] = byte(sum / (step * step))
  }
  return { width: w, height: h, data }
}

/**
 * The slopes of the heights as a normal map. The green channel points up in the picture, as glTF wants it. Averages blocks of
 * `step` pixels: from 2 m nobody sees the difference, and every hero needs 12 MB less of graphics memory.
 */
export function reliefPicture({ width, height, lift, metres, covered }, base, step = 2) {
  const [w, h] = [width / step, height / step]
  const sums = new Float64Array(3 * w * h)
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const at = y * width + x
      let normal = base ? base(at) : [0, 0, 1]
      if (covered[at]) {
        const pick = (dx, dy) => {
          const [i, j] = [x + dx, y + dy]
          const other = j * width + i
          return i >= 0 && j >= 0 && i < width && j < height && covered[other] ? lift[other] : lift[at]
        }
        const grade = 2 * metres[at] || 1
        const [dx, dy] = [(pick(1, 0) - pick(-1, 0)) / grade, (pick(0, 1) - pick(0, -1)) / grade]
        normal = [normal[0] - dx * normal[2], normal[1] + dy * normal[2], normal[2]]
      }
      const size = Math.hypot(...normal)
      const block = 3 * (Math.floor(y / step) * w + Math.floor(x / step))
      for (let i = 0; i < 3; i++) sums[block + i] += normal[i] / size
    }
  }
  const data = new Uint8Array(sums.length)
  for (let at = 0; at < data.length; at += 3) {
    const size = Math.hypot(sums[at], sums[at + 1], sums[at + 2])
    for (let i = 0; i < 3; i++) data[at + i] = byte(0.5 + 0.5 * sums[at + i] / size)
  }
  return { width: w, height: h, data }
}

/** Collects painted rectangles and lays them side by side on one sheet. */
export function sheetOfPatches(size) {
  const patches = []
  return {
    /** A rectangle of so many metres. The painter gets { x, y, w, h, u, v }: the place in metres and in shares. */
    patch(w, h, paint, density = 1) {
      patches.push({ w, h, paint, density })
      return patches.length - 1
    },
    finish() {
      let scale = 640
      while (!layOut(patches, size, scale)) scale *= 0.96
      const sheet = canvas(size)
      for (const { w, h, paint, left, top, wide, high } of patches) {
        for (let j = -2; j < high + 2; j++) {
          for (let i = -2; i < wide + 2; i++) {
            const [x, y] = [left + i, top + j]
            if (x < 0 || y < 0 || x >= size || y >= size) continue
            const [u, v] = [clamp((i + 0.5) / wide), clamp((j + 0.5) / high)]
            dab(sheet, y * size + x, paint({ x: u * w, y: v * h, w, h, u, v }), w / wide)
          }
        }
      }
      return {
        sheet, scale,
        place: (index, [u, v]) => {
          const { left, top, wide, high } = patches[index]
          return [(left + 0.5 + u * (wide - 1)) / size, (top + 0.5 + v * (high - 1)) / size]
        },
      }
    },
  }
}

/**
 * Finds a place for rectangles of `w` x `h` metres at `scale` pixels per metre and writes it into them: `left`, `top`, `wide`, `high`.
 * @returns whether they fit on a sheet of `size` pixels
 */
export function layOut(patches, size, scale, gap = 4) {
  for (const patch of patches) {
    patch.wide = Math.max(6, Math.round(patch.w * scale * patch.density))
    patch.high = Math.max(6, Math.round(patch.h * scale * patch.density))
    if (patch.wide + gap > size) return false
  }
  let [x, y, row] = [gap / 2, gap / 2, 0]
  for (const patch of patches.toSorted((a, b) => b.high - a.high || b.wide - a.wide)) {
    if (x + patch.wide + gap / 2 > size) [x, y, row] = [gap / 2, y + row + gap, 0]
    if (y + patch.high + gap / 2 > size) return false
    Object.assign(patch, { left: x, top: y })
    x += patch.wide + gap
    row = Math.max(row, patch.high)
  }
  return true
}
