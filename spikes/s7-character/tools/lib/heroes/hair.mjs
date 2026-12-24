// Hair, beard and brows in their square of the picture. The pack gives every lock a few pixels between those of other hair styles.
// Here only what the hero wears is laid out, straight and as large as it fits, and painted hair by hair: along the locks, and on a
// head of one piece along the relief of the pack. It is dark at the root, and at the rim the skin shows between the hairs.
import { blend, layOut, trace } from './canvas.mjs'
import { clamp, cross, dot, length, lerp, mix, noise, ramp, sub, unit } from './maths.mjs'
import { places } from './mesh.mjs'

const between = (a, b, t) => a + (b - a) * t
const rangeOf = values => [Math.min(...values), Math.max(...values)]

/** Edges that only one triangle uses. `key` says which corners count as one. */
function rimOf(faces, key = i => i) {
  const uses = new Map()
  for (const face of faces) {
    for (let i = 0; i < 3; i++) {
      const [a, b] = [face[i], face[(i + 1) % 3]]
      const name = key(a) < key(b) ? `${key(a)} ${key(b)}` : `${key(b)} ${key(a)}`
      uses.set(name, uses.has(name) ? null : [a, b])
    }
  }
  return [...uses.values()].filter(Boolean)
}

/** Triangles that hang together in the picture. */
function islandsOf({ v, f }) {
  const link = v.map((_, i) => i)
  const top = i => {
    while (link[i] !== i) i = link[i] = link[link[i]]
    return i
  }
  for (const [a, b, c] of f) {
    link[top(b)] = top(a)
    link[top(c)] = top(a)
  }
  return [...Map.groupBy(f, ([a]) => top(a)).values()]
}

/** One island: its size in metres, and where its corners lie in a rectangle from 0 to 1. A lock is pulled straight, root on top. */
function piece(mesh, faces) {
  const corners = [...new Set(faces.flat())]
  const at = i => mesh.v[i].t
  const [[left, right], [upper, lower]] = [0, 1].map(axis => rangeOf(corners.map(i => at(i)[axis])))
  let [real, flat] = [0, 0]
  for (const [a, b, c] of faces) {
    real += length(cross(sub(mesh.v[b].p, mesh.v[a].p), sub(mesh.v[c].p, mesh.v[a].p)))
    flat += Math.abs((at(b)[0] - at(a)[0]) * (at(c)[1] - at(a)[1]) - (at(b)[1] - at(a)[1]) * (at(c)[0] - at(a)[0]))
  }
  const metres = Math.sqrt(real / (flat || 1))
  const [wide, high] = [flat / 2 / (lower - upper || 1), lower - upper]
  const rim = rimOf(faces)
  const isLock = high > 2 * wide && corners.length - new Set(rim.flat()).size <= 0.1 * corners.length
  const key = `${[left, right, upper, lower].map(x => Math.round(x * 5000))} ${corners.length}`
  if (!isLock) {
    const shares = i => [(at(i)[0] - left) / (right - left || 1), (at(i)[1] - upper) / (high || 1)]
    return { key, corners, isLock, w: (right - left) * metres, h: high * metres, shares }
  }
  const middle = (upper + lower) / 2
  const heightOf = list => list.reduce((sum, i) => sum + mesh.v[i].p[1], 0) / (list.length || 1)
  const [above, below] = [corners.filter(i => at(i)[1] < middle), corners.filter(i => at(i)[1] >= middle)]
  const isTurned = heightOf(above) < heightOf(below)
  const shares = i => {
    const [u, v] = at(i)
    const ends = rim.flatMap(([a, b]) => {
      const [p, q] = [at(a), at(b)]
      if ((p[1] - v) * (q[1] - v) > 1e-12) return []
      return Math.abs(p[1] - q[1]) < 1e-9 ? [p[0], q[0]] : [between(p[0], q[0], clamp((v - p[1]) / (q[1] - p[1])))]
    })
    const [from, to] = rangeOf([u, ...ends])
    const down = (v - upper) / high
    return [to - from < 1e-5 ? 0.5 : (u - from) / (to - from), isTurned ? 1 - down : down]
  }
  // Hairs are thin and long, so a lock needs only half as many pixels along as across.
  return { key, corners, isLock, w: 1.3 * wide * metres, h: 0.5 * high * metres, shares }
}

/**
 * Lays hair out in a square of `size` pixels. Locks that are copies of each other share their place, as in the pack.
 * @returns the meshes with their new places `t` in shares of the square; every corner keeps its old one in `was`, tells in `along` how
 *   far it is from the root of its lock, or undefined on hair of one piece, and in `rim` how many metres from where the hair ends
 */
export function comb(meshes, size) {
  const slots = new Map()
  const all = meshes.map(mesh => {
    const spots = places(mesh)
    const ends = [...new Set(rimOf(mesh.f, i => spots[i]).flat())].map(i => mesh.v[i].p)
    const rim = mesh.v.map(({ p }) => ends.reduce((least, q) => Math.min(least, Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2])), 1))
    const pieces = islandsOf(mesh).map(faces => piece(mesh, faces))
    for (const own of pieces) if (!slots.has(own.key)) slots.set(own.key, { w: own.w, h: own.h, density: own.w * own.h < 0.0012 ? 1.5 : 1 })
    return { mesh, pieces, rim }
  })
  let scale = 6000
  while (!layOut([...slots.values()], size, scale, 2)) scale *= 0.97
  return {
    scale,
    meshes: all.map(({ mesh, pieces, rim }) => {
      const v = mesh.v.map((corner, i) => ({ ...corner, was: corner.t, rim: [rim[i]] }))
      for (const { key, corners, isLock, shares } of pieces) {
        const { left, top, wide, high } = slots.get(key)
        for (const i of corners) {
          const [x, y] = shares(i)
          v[i].t = [(left + x * (wide - 1)) / (size - 1), (top + y * (high - 1)) / (size - 1)]
          v[i].along = [isLock ? y : -1]
        }
      }
      return { v, f: mesh.f }
    }),
  }
}

/**
 * Noise that is drawn out along the direction of every pixel, which gives single hairs. `way(at)` is that direction in the picture or
 * nothing outside the hair, `thick` the thickness of a hair and `reach` half its length, both in pixels.
 */
export function drawn(width, height, way, { thick = 1, reach = 14, seed = 0 } = {}) {
  const [grain, ways] = [new Float32Array(width * height), new Float32Array(2 * width * height).fill(NaN)]
  for (let at = 0; at < grain.length; at++) {
    const own = way(at)
    if (!own) continue
    ways.set(own, 2 * at)
    grain[at] = noise((at % width + 0.5) / thick + 31 * seed, (Math.floor(at / width) + 0.5) / thick, seed)
  }
  const out = new Float32Array(width * height)
  for (let at = 0; at < out.length; at++) {
    if (Number.isNaN(ways[2 * at])) continue
    let sum = 0
    let count = 0
    for (let side = 1; side >= -1; side -= 2) {
      let x = at % width
      let y = Math.floor(at / width)
      let here = at
      let dx = side * ways[2 * at]
      let dy = side * ways[2 * at + 1]
      for (let step = 0; step < reach; step++) {
        sum += grain[here]
        count++
        x += dx
        y += dy
        const i = Math.round(x)
        const j = Math.round(y)
        if (i < 0 || j < 0 || i >= width || j >= height) break
        here = j * width + i
        const [a, b] = [ways[2 * here], ways[2 * here + 1]]
        if (Number.isNaN(a)) break
        const same = a * dx + b * dy < 0 ? -1 : 1
        dx = same * a
        dy = same * b
      }
    }
    // The mean of many numbers lies near a half: more contrast, the more there are.
    out[at] = clamp(0.5 + (sum / count - 0.5) * 0.62 * Math.sqrt(count))
  }
  return out
}

/** The paint of one hair. `fine` and `coarse` are the noise along single hairs and bundles, `along` goes from the root to the tip. */
export function strand(color, { fine, coarse, along }) {
  const root = along < 0 ? 1 : lerp(0.38, 1, ramp(0, 0.38, along)) * lerp(1, 1.18, ramp(0.55, 1, along))
  const tone = (0.42 + 0.62 * coarse + 0.5 * (fine - 0.5)) * root
  // Hair is never of one colour: lighter hairs are warmer.
  const light = clamp(1.7 * coarse * fine - 0.35) * root
  return {
    c: color.map((value, i) => clamp(value * (0.35 + 1.05 * tone) + light * [0.085, 0.06, 0.04][i])),
    h: 0.0011 * coarse + 0.0006 * fine, r: 0.52 + 0.2 * (1 - coarse), a: lerp(0.55, 1, root),
  }
}

/**
 * Paints hair that `comb` laid out and that lies now in its square `area` of the `sheet`. `bare(p)` is the colour of the skin below,
 * `old(t)` the relief of the pack at a place of its picture, `thin` how many metres from its rim the hair lets the skin through, and
 * `grow(p)` the direction of the hairs where the relief tells nothing.
 */
export function groom(sheet, relief, { left, top, size }, mesh, { color, bare, old, thin = 0.004, short = 0, grow }) {
  const cells = size * size
  const pixelOf = at => (top + Math.floor(at / size)) * sheet.width + left + at % size
  const [along, rim, metres] = [new Float32Array(cells), new Float32Array(cells), new Float32Array(cells)]
  const [ways, skin, normals] = [new Float32Array(2 * cells), new Float32Array(3 * cells), new Float32Array(3 * cells)]
  const isHair = new Uint8Array(cells)
  const tensor = [0, 1, 2].map(() => new Float32Array(cells))
  const below = new Map()
  const skinBelow = corner => {
    if (!below.has(corner)) below.set(corner, bare(corner.p))
    return below.get(corner)
  }
  trace(mesh, sheet.width, (pixel, corners, shares, scale) => {
    const [x, y] = [pixel % sheet.width - left, Math.floor(pixel / sheet.width) - top]
    if (x < 0 || y < 0 || x >= size || y >= size) return
    const at = y * size + x
    const inside = shares.map(share => clamp(share))
    along[at] = blend(corners, inside, 'along')[0]
    rim[at] = blend(corners, inside, 'rim')[0]
    metres[at] = scale
    isHair[at] = 1
    const tones = corners.map(skinBelow)
    for (let i = 0; i < 3; i++) skin[3 * at + i] = tones.reduce((sum, tone, k) => sum + tone[i] * inside[k], 0)
    const normal = along[at] < 0 ? old(blend(corners, inside, 'was')) : [0, 0, 1]
    for (let i = 0; i < 3; i++) normals[3 * at + i] = normal[i]
    // The normals of the pack lean across its locks. Where they are upright, hair grows as `grow` says.
    const [nx, ny] = [normal[0], -normal[1]]
    const wish = along[at] < 0 ? inPicture(corners, grow(blend(corners, inside, 'p'))) : [0, 1]
    tensor[0][at] = nx * nx + 0.012 * wish[1] * wish[1]
    tensor[1][at] = nx * ny - 0.012 * wish[0] * wish[1]
    tensor[2][at] = ny * ny + 0.012 * wish[0] * wish[0]
  })
  const soft = tensor.map(layer => blur(layer, isHair, size, 4))
  for (let at = 0; at < cells; at++) {
    const across = 0.5 * Math.atan2(2 * soft[1][at], soft[0][at] - soft[2][at])
    ways[2 * at] = along[at] < 0 ? -Math.sin(across) : 0
    ways[2 * at + 1] = along[at] < 0 ? Math.cos(across) : 1
  }
  const way = at => isHair[at] ? [ways[2 * at], ways[2 * at + 1]] : null
  const long = short || 1
  const fine = drawn(size, size, way, { thick: 1.15, reach: Math.max(2, Math.round(15 * long)), seed: 1 })
  const coarse = drawn(size, size, way, { thick: 3.1, reach: Math.max(3, Math.round(26 * long)), seed: 2 })
  for (let at = 0; at < cells; at++) {
    if (!isHair[at]) continue
    const pixel = pixelOf(at)
    const hair = strand(color, { fine: fine[at], coarse: coarse[at], along: along[at] })
    // At the rim single hairs stand on the skin, further inside they cover it.
    const cover = along[at] >= 0 ? 1 : clamp(ramp(0, thin, rim[at]) * 1.35 - 0.55 * (1 - fine[at]) * ramp(1.6 * thin, 0, rim[at]) - (short ? 0.22 * (1 - fine[at]) : 0))
    const under = [0, 1, 2].map(i => skin[3 * at + i] * (short ? 0.82 : 1))
    const c = mix(under, hair.c, cover)
    for (let i = 0; i < 3; i++) {
      sheet.color[3 * pixel + i] = c[i]
      relief[3 * pixel + i] = normals[3 * at + i]
    }
    sheet.lift[pixel] = hair.h * cover * (short ? 0.7 : 1)
    sheet.rough[pixel] = lerp(0.68, hair.r + (short ? 0.16 : 0), cover)
    sheet.shade[pixel] = lerp(1, hair.a, cover)
    sheet.metres[pixel] = metres[at]
    sheet.covered[pixel] = 1
  }
  // Two pixels lie between locks. Each lock is carried on over one of them, or its neighbours would shine through at its edge.
  for (let at = 0; at < cells; at++) {
    if (isHair[at] || sheet.covered[pixelOf(at)]) continue
    const beside = [at - 1, at + 1, at - size, at + size].find(other => isHair[other])
    if (beside === undefined) continue
    const [to, from] = [pixelOf(at), pixelOf(beside)]
    for (let i = 0; i < 3; i++) {
      sheet.color[3 * to + i] = sheet.color[3 * from + i]
      relief[3 * to + i] = relief[3 * from + i]
    }
    for (const layer of [sheet.rough, sheet.shade]) layer[to] = layer[from]
  }
}

/** The square before any hair is painted: the colour of hair in the dark, so that no skin shows between the locks. */
export function lay(sheet, relief, { left, top, size }, color) {
  for (let y = top; y < top + size; y++) {
    for (let x = left; x < left + size; x++) {
      const at = y * sheet.width + x
      for (let i = 0; i < 3; i++) {
        sheet.color[3 * at + i] = 0.6 * color[i]
        relief[3 * at + i] = i === 2 ? 1 : 0
      }
      sheet.rough[at] = 0.7
      sheet.covered[at] = 0
    }
  }
}

/** A direction in space as a direction in the picture, on a triangle that both see. */
function inPicture([a, b, c], way) {
  const [e, d] = [sub(b.p, a.p), sub(c.p, a.p)]
  const [ee, ed, dd, ew, dw] = [dot(e, e), dot(e, d), dot(d, d), dot(e, way), dot(d, way)]
  const area = ee * dd - ed * ed
  if (area < 1e-18) return [0, 1]
  const [i, j] = [(ew * dd - dw * ed) / area, (dw * ee - ew * ed) / area]
  const flat = unit([i * (b.t[0] - a.t[0]) + j * (c.t[0] - a.t[0]), i * (b.t[1] - a.t[1]) + j * (c.t[1] - a.t[1]), 0])
  return [flat[0], flat[1]]
}

/** Means over a square around every pixel of the hair, twice, so that neighbours agree about their direction. */
function blur(layer, isHair, size, radius) {
  let from = layer
  for (let round = 0; round < 2; round++) {
    for (const [dx, dy] of [[1, 0], [0, 1]]) {
      const to = new Float32Array(from.length)
      for (let y = 0; y < size; y++) {
        for (let x = 0; x < size; x++) {
          if (!isHair[y * size + x]) continue
          let [sum, count] = [0, 0]
          for (let k = -radius; k <= radius; k++) {
            const [i, j] = [x + k * dx, y + k * dy]
            if (i < 0 || j < 0 || i >= size || j >= size || !isHair[j * size + i]) continue
            sum += from[j * size + i]
            count++
          }
          to[y * size + x] = sum / count
        }
      }
      from = to
    }
  }
  return from
}
