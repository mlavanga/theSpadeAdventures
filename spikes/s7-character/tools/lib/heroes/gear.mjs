// Parts that are built and not copied from the body: bands, boots, skirts, straps, boxes, feathers. Each takes its place on the
// sheet of patches and comes in metres in the rest pose; whoever calls says which joints it follows.
import { add, between, cross, distance, dot, lerp, mul, rotate, sub, turnTimes, turnUnit, unit } from './maths.mjs'
import { facet, join, loft, outline, put, shade } from './mesh.mjs'

/** The turn that brings +Z to `out` and +Y as near as possible to `up`. */
export function facing(out, up = [0, 1, 0]) {
  const z = unit(out)
  const first = between([0, 0, 1], z)
  const y = rotate(first, [0, 1, 0])
  const wanted = unit(sub(up, mul(z, dot(up, z))))
  const angle = Math.atan2(dot(cross(y, wanted), z), dot(y, wanted))
  return turnUnit(turnTimes([...mul(z, Math.sin(angle / 2)), Math.cos(angle / 2)], first))
}
export const set = (mesh, at, turn, size) => put(mesh, { at, turn, size }, rotate)
export const mirror = mesh => put(mesh, { size: [-1, 1, 1] }, rotate)

/**
 * The place on a loft for the shares `u` and `v` of its patch. The patch is a rectangle and the loft is not, so a painter that wants
 * straight folds or combed hair asks for the place and not for the metres of the patch.
 */
function onLoft({ v: corners }, columns) {
  const rows = corners.length / columns
  const along = (row, u) => {
    let j = 1
    while (j < columns - 1 && corners[row * columns + j].t[0] < u) j++
    const [a, b] = [corners[row * columns + j - 1], corners[row * columns + j]]
    const long = b.t[0] - a.t[0]
    const share = long > 1e-9 ? (u - a.t[0]) / long : 0
    return a.p.map((x, axis) => lerp(x, b.p[axis], share))
  }
  return (u, v) => {
    let row = 1
    while (row < rows - 1 && corners[row * columns].t[1] < v) row++
    const [from, to] = [corners[(row - 1) * columns].t[1], corners[row * columns].t[1]]
    const [a, b] = [along(row - 1, u), along(row, u)]
    return a.map((x, axis) => lerp(x, b[axis], to - from > 1e-9 ? (v - from) / (to - from) : 0))
  }
}

export function workshop(sheet) {
  const measure = ring => ring.reduce((sum, p, i) => sum + distance(p, ring[(i + 1) % ring.length]), 0)
  const run = rings => rings.slice(1).reduce((sum, ring, i) => sum + distance(ring[0], rings[i][0]), 0)

  const shop = {
    /**
     * Skin over rings, painted as one piece. Its painter also gets `p`, the place on the piece before it is put to the body, and
     * `isRound` if the left edge of the paint meets the right one.
     */
    hull(rings, paint, { density = 1, isOpen = false } = {}) {
      const wide = Math.max(...rings.map(ring => isOpen
        ? ring.slice(1).reduce((sum, p, i) => sum + distance(p, ring[i]), 0) : measure(ring)))
      let find
      const patch = sheet.patch(wide, Math.max(0.01, run(rings)), place => paint({ ...place, isRound: !isOpen, get p() { return find(place.u, place.v) } }), density)
      const mesh = loft(rings, { patch, isOpen })
      find = onLoft(mesh, isOpen ? rings[0].length : rings[0].length + 1)
      return mesh
    },

    /** A round bar along a path. `radius` may depend on the share of the way; `flat` presses it together. */
    tube(path, radius, paint, { sides = 8, flat = 1, up = [0, 0, 1], isClosed = true, density = 1 } = {}) {
      const size = typeof radius === 'function' ? radius : () => radius
      const ways = path.map((p, i) => unit(sub(path[Math.min(i + 1, path.length - 1)], path[Math.max(i - 1, 0)])))
      let e = unit(cross(Math.abs(dot(up, ways[0])) > 0.95 ? [1, 0, 0] : up, ways[0]))
      const rings = path.map((p, i) => {
        e = unit(sub(e, mul(ways[i], dot(e, ways[i]))))
        const d = cross(ways[i], e)
        const r = size(i / (path.length - 1))
        return Array.from({ length: sides }, (_, k) => {
          const angle = 2 * Math.PI * k / sides
          return add(p, add(mul(e, r * Math.cos(angle)), mul(d, r * flat * Math.sin(angle))))
        })
      })
      if (isClosed) {
        rings.unshift(rings[0].map(() => path[0]))
        rings.push(rings[0].map(() => path.at(-1)))
      }
      return shop.hull(rings, paint, { density })
    },

    /** Turned on a lathe around Y: `profile` lists [radius, height] from the bottom to the top. */
    lathe(profile, paint, { sides = 12, density = 1, isHard = false } = {}) {
      const rings = profile.map(([r, y]) => Array.from({ length: sides }, (_, k) => {
        const angle = -2 * Math.PI * k / sides
        return [r * Math.cos(angle), y, r * Math.sin(angle)]
      }))
      const mesh = shop.hull(rings, paint, { density })
      return isHard ? facet(mesh) : mesh
    },

    /**
     * A plate that follows `at(u, v)` with a thickness, seen from the side to which u × v points... with v running down. Without a
     * thickness it is one layer that is seen from both sides, and its corners say so: `isThin`.
     */
    plate(at, { across = 4, down = 4, thick = 0.004, paint, w, h, density = 1, isHard = false }) {
      const patch = sheet.patch(w, h, paint, density)
      const grid = (lift, flip) => {
        const v = []
        const f = []
        for (let j = 0; j <= down; j++) for (let i = 0; i <= across; i++) v.push({ p: at(i / across, j / down), n: [0, 0, 1], t: [i / across, j / down], w: [], k: patch })
        for (let j = 0; j < down; j++) {
          for (let i = 0; i < across; i++) {
            const a = j * (across + 1) + i
            f.push([a, a + across + 1, a + 1], [a + 1, a + across + 1, a + across + 2])
          }
        }
        const mesh = shade({ v, f })
        const moved = { v: mesh.v.map(corner => ({ ...corner, p: add(corner.p, mul(corner.n, lift)) })), f: mesh.f }
        return flip ? { v: moved.v.map(corner => ({ ...corner, n: mul(corner.n, -1) })), f: moved.f.map(([a, b, c]) => [a, c, b]) } : moved
      }
      const front = grid(thick / 2, false)
      if (thick === 0) return { v: front.v.map(corner => ({ ...corner, isThin: true })), f: front.f }
      const back = grid(-thick / 2, true)
      const rim = { v: [], f: [] }
      const edge = [
        ...Array.from({ length: across + 1 }, (_, i) => i),
        ...Array.from({ length: down }, (_, j) => (j + 1) * (across + 1) + across),
        ...Array.from({ length: across }, (_, i) => down * (across + 1) + across - 1 - i),
        ...Array.from({ length: down }, (_, j) => (down - 1 - j) * (across + 1)),
      ]
      for (let i = 0; i + 1 < edge.length; i++) {
        const start = rim.v.length
        rim.v.push(...[front.v[edge[i]], front.v[edge[i + 1]], back.v[edge[i]], back.v[edge[i + 1]]].map(corner => ({ ...corner })))
        rim.f.push([start, start + 1, start + 2], [start + 1, start + 3, start + 2])
      }
      return join([isHard ? facet(front) : front, isHard ? facet(back) : back, facet(rim)])
    },

    /** A box with its middle in the origin. The front, +Z, gets the paint in full size. */
    box([w, h, d], paint, { round = 0.15, density = 1 } = {}) {
      const r = round * Math.min(w, h, d)
      const ring = (z, less) => {
        const [x, y] = [w / 2 - less, h / 2 - less]
        const c = Math.min(r, x * 0.9, y * 0.9)
        return [[x, y - c], [x - c, y], [-x + c, y], [-x, y - c], [-x, -y + c], [-x + c, -y], [x - c, -y], [x, -y + c]].map(([a, b]) => [a, b, z])
      }
      const shell = facet(shop.hull([ring(-d / 2, r), ring(-d / 2 + r, 0), ring(d / 2 - r, 0), ring(d / 2, r)], paint, { density: 0.6 * density }))
      const patch = sheet.patch(w, h, paint, density)
      const lid = (z, side) => {
        const points = ring(z, r)
        const v = points.map(p => ({ p, n: [0, 0, side], t: [0.5 + side * p[0] / w, 0.5 - p[1] / h], w: [], k: patch }))
        return { v, f: points.slice(2).map((_, i) => side > 0 ? [0, i + 1, i + 2] : [0, i + 2, i + 1]) }
      }
      return join([shell, lid(d / 2, 1), lid(-d / 2, -1)])
    },

    /** A closed band around a limb or the waist, with edges. `axis` is the way across its width. */
    band(mesh, { origin, axis, side, width, gap = 0.004, thick = 0.005, count = 24, isTight = true, wants, bulge = 0 }, paint, options) {
      const up = unit(axis)
      const at = (share, lift) => outline(mesh, { origin: add(origin, mul(up, (share - 0.5) * width)), axis: up, side, count, gap: gap + lift, isTight, wants })
      const [low, high] = [at(0, 0), at(1, 0)]
      const [outLow, outHigh] = [at(0.06, thick), at(0.94, thick)]
      const middle = at(0.5, thick + bulge)
      return shop.hull([low, outLow, middle, outHigh, high], paint, options)
    },

    /** Rings around the body at several stations: { origin, axis, side, gap }. */
    sleeve(mesh, stations, { count = 20, isTight = true, wants }, paint, options) {
      return shop.hull(stations.map(station => outline(mesh, { side: [0, 0, 1], count, isTight, wants, ...station })), paint, options)
    },

    /** A feather that starts at `at`, points along `way` and shows its flat side to `out`. */
    feather({ at, way, out, long = 0.16, wide = 0.035, bend = 0.03 }, paint) {
      const y = unit(way)
      const x = unit(cross(y, out))
      const z = cross(x, y)
      const half = v => wide / 2 * Math.min(1, 6 * v + 0.12) * Math.sqrt(Math.max(0.02, 1 - v ** 5))
      return shop.plate((u, v) => add(at, add(add(mul(y, v * long), mul(x, (2 * u - 1) * half(v))),
        mul(z, bend * v * v - 0.12 * wide * Math.abs(2 * u - 1)))), { across: 2, down: 5, thick: 0, paint, w: wide, h: long })
    },
  }
  return shop
}

/** Points of a curve through the given ones. */
export function curve(points, count) {
  const at = i => points[Math.min(points.length - 1, Math.max(0, i))]
  return Array.from({ length: count + 1 }, (_, k) => {
    const x = k / count * (points.length - 1)
    const i = Math.min(points.length - 2, Math.floor(x))
    const t = x - i
    const [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)]
    return a.map((_, axis) => 0.5 * (2 * b[axis] + (c[axis] - a[axis]) * t + (2 * a[axis] - 5 * b[axis] + 4 * c[axis] - d[axis]) * t * t
      + (3 * b[axis] - a[axis] - 3 * c[axis] + d[axis]) * t * t * t))
  })
}
