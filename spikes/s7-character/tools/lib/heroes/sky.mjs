// How open every place of the dressed figure is: 1 where light comes from all sides, near 0 where something lies right on it. This is the
// dark below hood and belt, between the legs and under the arms. From every place rays go to all sides of the assembled figure.
import { clamp, lerp, mul, ramp, sub, unit } from './maths.mjs'

/** So far away something still takes light, in metres. */
const FAR = 0.35
/** The rays begin so far above the surface, in metres: cloth lies in folds, and corners of gear stick in it. */
const LIFT = 0.0015
/** Directions spread evenly over a sphere, x y z and how much light comes from there: more from above than from below. */
const COUNT = 96
const WAYS = Float64Array.from(Array.from({ length: COUNT }, (_, i) => {
  const y = 1 - (2 * i + 1) / COUNT
  const [r, angle] = [Math.sqrt(1 - y * y), i * Math.PI * (3 - Math.sqrt(5))]
  return [r * Math.cos(angle), y, r * Math.sin(angle), 0.7 + 0.3 * y]
}).flat())
/** The dark beside a belt is narrow in nature. Seen from 3 to 5 m it has to be a little deeper and wider. */
const DEPTH = 1.7
/**
 * What is covered all over is never seen, unless a movement pushes it through its cover. Then it must not look like a hole. Another leg
 * is no cover: between the thighs it is just as narrow, but whoever takes a step shows it.
 */
const COVERED = 0.75
/** Triangles in one leaf of the tree of boxes. */
const LEAF = 4
/** What a ray meets: nothing, gear, or a garment or the skin by its number. */
const [NOTHING, GEAR] = [-2, -1]

/**
 * @param body those of the `meshes` that are skin or cloth cut from it, which have two legs and two arms each
 * @returns a function that tells how open the place `p` with the normal `n` is among all these meshes; `mesh` is the one on which it lies
 */
export function surroundings(meshes, body = []) {
  const corners = meshes.flatMap(({ v, f }) => f.map(face => face.map(i => v[i].p)))
  const numbers = meshes.flatMap(mesh => mesh.f.map(() => body.indexOf(mesh)))
  const middles = corners.map(([a, b, c]) => [0, 1, 2].map(axis => (a[axis] + b[axis] + c[axis]) / 3))
  const order = corners.map((_, i) => i)
  const boxes = []
  const [first, size, other] = [[], [], []]
  const build = (from, to) => {
    const node = size.length
    const [low, high] = [[Infinity, Infinity, Infinity], [-Infinity, -Infinity, -Infinity]]
    const [near, far] = [[...low], [...high]]
    for (let k = from; k < to; k++) {
      for (let axis = 0; axis < 3; axis++) {
        for (const corner of corners[order[k]]) {
          low[axis] = Math.min(low[axis], corner[axis])
          high[axis] = Math.max(high[axis], corner[axis])
        }
        near[axis] = Math.min(near[axis], middles[order[k]][axis])
        far[axis] = Math.max(far[axis], middles[order[k]][axis])
      }
    }
    boxes.push(...low, ...high)
    first.push(from)
    size.push(to - from <= LEAF ? to - from : 0)
    other.push(0)
    if (to - from <= LEAF) return node
    const spread = sub(far, near)
    const axis = spread.indexOf(Math.max(...spread))
    order.splice(from, to - from, ...order.slice(from, to).sort((a, b) => middles[a][axis] - middles[b][axis] || a - b))
    const middle = (from + to) >> 1
    build(from, middle)
    other[node] = build(middle, to)
    return node
  }
  if (order.length > 0) build(0, order.length)
  const box = Float64Array.from(boxes)
  const faces = Float64Array.from(order.flatMap(i => {
    const [a, b, c] = corners[i]
    return [...a, ...sub(b, a), ...sub(c, a)]
  }))
  const owners = Int32Array.from(order, i => numbers[i])
  const [firsts, sizes, others] = [first, size, other].map(list => Int32Array.from(list))
  const waiting = new Int32Array(64)

  /** What the last ray met, and whether it came from the inside. */
  let met = NOTHING
  let isInside = false
  /** How far a ray gets before it meets something, at most FAR. Plain numbers only: this runs some million times for a hero. */
  const free = (ox, oy, oz, dx, dy, dz) => {
    let far = FAR
    met = NOTHING
    isInside = false
    const ix = 1 / (dx || 1e-9)
    const iy = 1 / (dy || 1e-9)
    const iz = 1 / (dz || 1e-9)
    let count = size.length > 0 ? 1 : 0
    waiting[0] = 0
    while (count > 0) {
      const node = waiting[--count]
      const at = 6 * node
      const x1 = (box[at] - ox) * ix
      const x2 = (box[at + 3] - ox) * ix
      const y1 = (box[at + 1] - oy) * iy
      const y2 = (box[at + 4] - oy) * iy
      const z1 = (box[at + 2] - oz) * iz
      const z2 = (box[at + 5] - oz) * iz
      const enter = Math.max(x1 < x2 ? x1 : x2, y1 < y2 ? y1 : y2, z1 < z2 ? z1 : z2)
      const leave = Math.min(x1 < x2 ? x2 : x1, y1 < y2 ? y2 : y1, z1 < z2 ? z2 : z1)
      if (enter > leave || leave < 0 || enter > far) continue
      const long = sizes[node]
      if (long === 0) {
        waiting[count++] = others[node]
        waiting[count++] = node + 1
        continue
      }
      const start = 9 * firsts[node]
      for (let i = start; i < start + 9 * long; i += 9) {
        const ux = faces[i + 3]
        const uy = faces[i + 4]
        const uz = faces[i + 5]
        const vx = faces[i + 6]
        const vy = faces[i + 7]
        const vz = faces[i + 8]
        const px = dy * vz - dz * vy
        const py = dz * vx - dx * vz
        const pz = dx * vy - dy * vx
        const area = ux * px + uy * py + uz * pz
        if (area > -1e-13 && area < 1e-13) continue
        const tx = ox - faces[i]
        const ty = oy - faces[i + 1]
        const tz = oz - faces[i + 2]
        const s = (tx * px + ty * py + tz * pz) / area
        if (s < 0 || s > 1) continue
        const qx = ty * uz - tz * uy
        const qy = tz * ux - tx * uz
        const qz = tx * uy - ty * ux
        const r = (dx * qx + dy * qy + dz * qz) / area
        if (r < 0 || s + r > 1) continue
        const t = (vx * qx + vy * qy + vz * qz) / area
        if (t > 1e-6 && t < far) {
          far = t
          met = owners[i / 9]
          isInside = area < 0
        }
      }
    }
    return far
  }

  return ([px, py, pz], [nx, ny, nz], mesh) => {
    const own = body.indexOf(mesh)
    const [ox, oy, oz] = [px + LIFT * nx, py + LIFT * ny, pz + LIFT * nz]
    let got = 0
    let all = 0
    let covered = 0
    for (let i = 0; i < WAYS.length; i += 4) {
      const facing = nx * WAYS[i] + ny * WAYS[i + 1] + nz * WAYS[i + 2]
      if (facing <= 0.04) continue
      const share = facing * WAYS[i + 3]
      all += share
      const far = free(ox, oy, oz, WAYS[i], WAYS[i + 1], WAYS[i + 2])
      const isLimb = met === own && own !== GEAR
      // In the rest pose the thighs of a broad hero lie a little inside each other: such a ray begins within the other leg.
      if (!isLimb || !isInside) got += share * Math.sqrt(far / FAR)
      if (met === GEAR || met !== NOTHING && isInside && !isLimb) covered += share
    }
    const share = got / all
    return lerp(share ** DEPTH, COVERED, ramp(0.24, 0.1, share) * ramp(0.45, 0.7, covered / all))
  }
}

/**
 * For blades, feathers and other thin things: the lighter one of both sides, because one of them may lie against the body or another
 * plate. Never for something closed, such as a pouch: its inside is COVERED and would take away the dark outside.
 */
export const eitherSide = open => (p, n) => Math.max(open(p, n), open(p, mul(n, -1)))

/**
 * Openness on a net over every triangle, whose points are at most `step` metres apart: a strap that crosses a large triangle leaves
 * its dark there as well. @returns `(face, shares)` => openness, for `trace` of canvas.mjs
 */
export function netOver(mesh, open, step = 0.012) {
  const known = new Map()
  const at = (corners, shares) => {
    const over = key => [0, 1, 2].map(axis => corners.reduce((sum, corner, i) => sum + corner[key][axis] * shares[i], 0))
    const [p, n] = [over('p'), unit(over('n'))]
    const key = `${p.map(x => Math.round(x * 5000))},${n.map(x => Math.round(x * 16))}`
    if (!known.has(key)) known.set(key, open(p, n, mesh))
    return known.get(key)
  }
  const nets = []
  const spin = index => {
    const corners = mesh.f[index].map(i => mesh.v[i])
    const long = Math.max(...[0, 1, 2].map(i => Math.hypot(...sub(corners[i].p, corners[(i + 1) % 3].p))))
    const count = Math.min(24, Math.max(1, Math.ceil(long / step)))
    const values = []
    for (let k = 0; k <= count; k++) for (let j = 0; j + k <= count; j++) values.push(at(corners, [(count - j - k) / count, j / count, k / count]))
    return { count, values }
  }
  return (index, [, j, k]) => {
    const { count, values } = nets[index] ??= spin(index)
    // Rows of the net get shorter by one point each.
    const value = (x, y) => values[y * (count + 1) - y * (y - 1) / 2 + x]
    let [a, b] = [clamp(j) * count, clamp(k) * count]
    if (a + b > count) [a, b] = [a * count / (a + b), b * count / (a + b)]
    const y = Math.min(count - 1, Math.floor(b))
    const x = Math.min(count - 1 - y, Math.floor(a))
    const [u, v] = [a - x, b - y]
    // On the outer edge both shares add up to 1, or by rounding to a little more, and there is no point beyond.
    if (u + v <= 1 || x + y + 1 >= count) return value(x, y) * (1 - u - v) + value(x + 1, y) * u + value(x, y + 1) * v
    return value(x + 1, y + 1) * (u + v - 1) + value(x, y + 1) * (1 - u) + value(x + 1, y) * (1 - v)
  }
}

/** Paint in the dark. */
export const inShade = (color, open, deepest = [0.24, 0.24, 0.26]) => color.map((value, i) => value * lerp(deepest[i], 1, open))
