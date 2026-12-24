// Shapes for the tailoring. A mesh is { v, f }: corners { p, n, t, w } with place, normal, place in the texture and
// [joint, weight] pairs, and triangles of corner numbers. Everything is in metres in the rest pose, which looks along +Z.
import { add, cross, distance, dot, length, lerp, mix, mul, sub, unit } from './maths.mjs'

export const join = meshes => {
  const all = { v: [], f: [] }
  for (const { v, f } of meshes) {
    const start = all.v.length
    for (const corner of v) all.v.push(corner)
    for (const [a, b, c] of f) all.f.push([a + start, b + start, c + start])
  }
  return all
}

/** The corners that triangles still use. */
export function tidy({ v, f }) {
  const places = new Map()
  const kept = []
  const place = i => {
    if (!places.has(i)) {
      places.set(i, kept.length)
      kept.push(v[i])
    }
    return places.get(i)
  }
  return { f: f.map(face => face.map(place)), v: kept }
}

export const only = (mesh, isWanted) => tidy({ v: mesh.v, f: mesh.f.filter(face => isWanted(face.map(i => mesh.v[i]))) })

function between(a, b, t) {
  const weights = new Map(a.w.map(([joint, weight]) => [joint, weight * (1 - t)]))
  for (const [joint, weight] of b.w) weights.set(joint, (weights.get(joint) ?? 0) + weight * t)
  const corner = { ...a, p: mix(a.p, b.p, t), n: unit(mix(a.n, b.n, t)), t: mix(a.t, b.t, t), w: [...weights] }
  if (a.o) corner.o = mix(a.o, b.o, t)
  if (a.e !== undefined) corner.e = lerp(a.e, b.e, t)
  return corner
}

/** Cuts a mesh along the line where `value` of a corner is zero and keeps what lies above. */
export function cut(mesh, value) {
  const values = mesh.v.map(value)
  const v = mesh.v.map((corner, i) => ({ ...corner, e: Math.min(corner.e ?? Infinity, values[i]) }))
  const crossings = new Map()
  const crossing = (a, b) => {
    const key = a < b ? `${a} ${b}` : `${b} ${a}`
    if (!crossings.has(key)) {
      const [i, j] = a < b ? [a, b] : [b, a]
      crossings.set(key, v.length)
      v.push({ ...between(v[i], v[j], values[i] / (values[i] - values[j])), e: 0 })
    }
    return crossings.get(key)
  }
  const f = []
  for (const face of mesh.f) {
    const polygon = []
    face.forEach((a, i) => {
      const b = face[(i + 1) % 3]
      if (values[a] >= 0) polygon.push(a)
      if (values[a] >= 0 !== values[b] >= 0) polygon.push(crossing(a, b))
    })
    for (let i = 2; i < polygon.length; i++) f.push([polygon[0], polygon[i - 1], polygon[i]])
  }
  return tidy({ v, f })
}

/** For every corner the number of its place: corners that differ only in the texture share one. */
export function places(mesh) {
  const known = new Map()
  return mesh.v.map(({ p }) => {
    const key = p.map(x => Math.round(x * 20000)).join()
    if (!known.has(key)) known.set(key, known.size)
    return known.get(key)
  })
}

/** Smooth normals from the triangles. */
export function shade(mesh) {
  const at = places(mesh)
  const sums = []
  for (const [a, b, c] of mesh.f) {
    const normal = cross(sub(mesh.v[b].p, mesh.v[a].p), sub(mesh.v[c].p, mesh.v[a].p))
    for (const i of [a, b, c]) sums[at[i]] = add(sums[at[i]] ?? [0, 0, 0], normal)
  }
  mesh.v.forEach((corner, i) => { corner.n = unit(sums[at[i]] ?? [0, 1, 0]) })
  return mesh
}

/** Every triangle gets corners of its own, so that edges look hard. */
export function facet({ v, f }) {
  const corners = f.flatMap(face => {
    const [a, b, c] = face.map(i => v[i])
    const n = unit(cross(sub(b.p, a.p), sub(c.p, a.p)))
    return [a, b, c].map(corner => ({ ...corner, n }))
  })
  return { v: corners, f: f.map((_, i) => [3 * i, 3 * i + 1, 3 * i + 2]) }
}

/** Neighbours of every place and whether it lies on the rim. */
function network(mesh, at) {
  const count = Math.max(...at) + 1
  const near = Array.from({ length: count }, () => new Set())
  const uses = new Map()
  for (const face of mesh.f) {
    for (let i = 0; i < 3; i++) {
      const [a, b] = [at[face[i]], at[face[(i + 1) % 3]]]
      if (a === b) continue
      near[a].add(b)
      near[b].add(a)
      const key = a < b ? `${a} ${b}` : `${b} ${a}`
      uses.set(key, (uses.get(key) ?? 0) + 1)
    }
  }
  const rim = Array.from({ length: count }, () => [])
  for (const [key, times] of uses) {
    if (times !== 1) continue
    const [a, b] = key.split(' ').map(Number)
    rim[a].push(b)
    rim[b].push(a)
  }
  return { near: near.map(set => [...set]), rim }
}

/**
 * Cloth over a piece of the body: a copy of its faces that lies `gap(corner)` metres above them and spans the hollows instead of
 * following every muscle. `rounds` says how far it smooths them. `fold(corner)` adds folds. The rim is closed towards the body.
 */
export function cloth(piece, { gap, rounds = 14, fold = () => 0, isOpen = false }) {
  const at = places(piece)
  const { near, rim } = network(piece, at)
  const base = []
  piece.v.forEach((corner, i) => {
    const known = base[at[i]]
    if (known) known.n = add(known.n, corner.n)
    else base[at[i]] = { ...corner }
  })
  const gaps = base.map(corner => gap({ ...corner, n: unit(corner.n) }))
  const normals = base.map(({ n }) => unit(n))
  let now = base.map(({ p }) => p)
  const lift = strength => now.map((p, i) => {
    const height = dot(sub(p, base[i].p), normals[i])
    return height < gaps[i] ? add(p, mul(normals[i], (gaps[i] - height) * strength)) : p
  })
  for (let round = 0; round < rounds; round++) {
    now = now.map((p, i) => {
      const group = rim[i].length >= 2 ? rim[i] : near[i]
      const middle = mul(group.reduce((sum, j) => add(sum, now[j]), [0, 0, 0]), 1 / group.length)
      return mix(p, middle, 0.5)
    })
    if (round % 3 === 2) now = lift(0.8)
  }
  now = lift(1)
  const shell = {
    v: piece.v.map((corner, i) => ({ ...corner, o: corner.p, p: now[at[i]], w: smoothWeights(base, near, at[i]) })),
    f: piece.f.map(face => [...face]),
  }
  shade(shell)
  shell.v.forEach(corner => { corner.p = add(corner.p, mul(corner.n, fold(corner))) })
  shade(shell)
  return isOpen ? shell : join([shell, hem(shell, at, rim)])
}

/** Weights averaged with the neighbours: cloth bends more softly than skin. */
function smoothWeights(base, near, place) {
  const weights = new Map()
  const share = 0.5 / near[place].length
  for (const [joint, weight] of base[place].w) weights.set(joint, weight * 0.5)
  for (const other of near[place]) {
    for (const [joint, weight] of base[other].w) weights.set(joint, (weights.get(joint) ?? 0) + weight * share)
  }
  return [...weights]
}

/** A band from the rim of the cloth down to the skin, so that one never sees into the sleeve. */
function hem(shell, at, rim) {
  const v = []
  const f = []
  for (const face of shell.f) {
    for (let i = 0; i < 3; i++) {
      const [a, b] = [face[i], face[(i + 1) % 3]]
      if (!rim[at[a]].includes(at[b])) continue
      const [first, second] = [shell.v[a], shell.v[b]]
      const inner = corner => ({ ...corner, p: add(corner.o, mul(unit(sub(corner.p, corner.o)), -0.002)) })
      const start = v.length
      v.push(first, second, inner(first), inner(second))
      f.push([start + 1, start, start + 2], [start + 1, start + 2, start + 3])
    }
  }
  const band = { v: v.map(corner => ({ ...corner })), f }
  const flat = facet(band)
  return flat
}

/**
 * Outline of a mesh where a plane cuts it, as `count` points around `origin`. The first one lies in the direction `side`, the
 * next ones turn around `axis`. `isTight` pulls the outline straight over hollows, like a belt.
 */
export function outline(mesh, { origin, axis, side, count, gap = 0, isTight = false, wants = () => true }) {
  const [e, d] = [unit(side), unit(cross(axis, side))]
  const segments = []
  const heights = mesh.v.map(({ p }) => dot(sub(p, origin), axis))
  for (const face of mesh.f) {
    const points = []
    for (let i = 0; i < 3; i++) {
      const [a, b] = [face[i], face[(i + 1) % 3]]
      if (heights[a] >= 0 === heights[b] >= 0) continue
      const p = mix(mesh.v[a].p, mesh.v[b].p, heights[a] / (heights[a] - heights[b]))
      if (wants(p)) points.push([dot(sub(p, origin), e), dot(sub(p, origin), d)])
    }
    if (points.length === 2) segments.push(points)
  }
  if (segments.length === 0) throw new Error(`nothing to measure at ${origin}`)
  const lines = isTight ? closed(hull(segments.flat())) : segments
  return Array.from({ length: count }, (_, i) => {
    const angle = 2 * Math.PI * i / count
    const [x, y] = [Math.cos(angle), Math.sin(angle)]
    let reach = 0
    for (const [a, b] of lines) {
      const [sx, sy] = [b[0] - a[0], b[1] - a[1]]
      const down = x * sy - y * sx
      if (Math.abs(down) < 1e-12) continue
      const far = (a[0] * sy - a[1] * sx) / down
      const along = (a[0] * y - a[1] * x) / down
      if (far > reach && along >= -1e-6 && along <= 1 + 1e-6) reach = far
    }
    const radius = reach + (typeof gap === 'function' ? gap(angle) : gap)
    return add(origin, add(mul(e, x * radius), mul(d, y * radius)))
  })
}

const closed = points => points.map((point, i) => [point, points[(i + 1) % points.length]])

function hull(points) {
  const sorted = points.toSorted((a, b) => a[0] - b[0] || a[1] - b[1])
  const half = list => {
    const chain = []
    for (const p of list) {
      while (chain.length > 1) {
        const [a, b] = chain.slice(-2)
        if ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0) break
        chain.pop()
      }
      chain.push(p)
    }
    return chain.slice(0, -1)
  }
  return [...half(sorted), ...half(sorted.toReversed())]
}

/**
 * Skin over a row of rings with the same number of points. Across runs from 0 to 1 around the ring, down from 0 to 1 from the first
 * ring to the last. The outside is where the ring turns anticlockwise around the way from the first ring to the last.
 */
export function loft(rings, { patch, isOpen = false, w = [] }) {
  const count = rings[0].length
  const columns = isOpen ? count : count + 1
  const steps = rings.map((ring, i) => i === 0 ? 0
    : ring.reduce((sum, p, j) => sum + distance(p, rings[i - 1][j]), 0) / count)
  const total = steps.reduce((a, b) => a + b, 0) || 1
  let down = 0
  const v = rings.flatMap((ring, i) => {
    down += steps[i]
    const arcs = [0]
    for (let j = 1; j < columns; j++) arcs.push(arcs[j - 1] + distance(ring[j % count], ring[j - 1]))
    const around = arcs.at(-1) || 1
    return arcs.map((arc, j) => ({ p: ring[j % count], n: [0, 1, 0], t: [around < 1e-6 ? j / (columns - 1) : arc / around, down / total], w, k: patch }))
  })
  const f = []
  for (let i = 0; i + 1 < rings.length; i++) {
    for (let j = 0; j + 1 < columns; j++) {
      const [a, b] = [i * columns + j, i * columns + j + 1]
      const [c, d] = [a + columns, b + columns]
      if (distance(v[a].p, v[b].p) > 1e-6) f.push([a, b, c])
      if (distance(v[c].p, v[d].p) > 1e-6) f.push([b, d, c])
    }
  }
  return shade({ v, f })
}

const measured = new WeakMap()
/** The numbers of a mesh side by side, because millions of distances are measured. */
function flat(mesh) {
  if (!measured.has(mesh)) {
    const corners = Float64Array.from(mesh.v.flatMap(({ p }) => p))
    const faces = Float64Array.from(mesh.f.flatMap(([i, j, k]) => {
      const [a, b, c] = [mesh.v[i].p, mesh.v[j].p, mesh.v[k].p]
      return [...a, ...sub(b, a), ...sub(c, a)]
    }))
    measured.set(mesh, { corners, faces })
  }
  return measured.get(mesh)
}

/** The farthest surface of a mesh from a place in one direction, or 0. */
export function reach(mesh, [ox, oy, oz], [dx, dy, dz]) {
  const { faces } = flat(mesh)
  let far = 0
  for (let i = 0; i < faces.length; i += 9) {
    const [ux, uy, uz, vx, vy, vz] = [faces[i + 3], faces[i + 4], faces[i + 5], faces[i + 6], faces[i + 7], faces[i + 8]]
    const px = dy * vz - dz * vy
    const py = dz * vx - dx * vz
    const pz = dx * vy - dy * vx
    const area = ux * px + uy * py + uz * pz
    if (area > -1e-12 && area < 1e-12) continue
    const [tx, ty, tz] = [ox - faces[i], oy - faces[i + 1], oz - faces[i + 2]]
    const s = (tx * px + ty * py + tz * pz) / area
    if (s < -1e-5 || s > 1 + 1e-5) continue
    const qx = ty * uz - tz * uy
    const qy = tz * ux - tx * uz
    const qz = tx * uy - ty * ux
    const r = (dx * qx + dy * qy + dz * qz) / area
    if (r < -1e-5 || s + r > 1 + 1e-5) continue
    const t = (vx * qx + vy * qy + vz * qz) / area
    if (t > far) far = t
  }
  return far
}

/** Weights of the nearest corners of the body, softened over `count` of them. */
export function follow(mesh, body, count = 6) {
  const { corners } = flat(body)
  const known = new Map()
  const [near, who] = [new Float64Array(count), new Int32Array(count)]
  for (const corner of mesh.v) {
    const key = corner.p.map(x => Math.round(x * 1000)).join()
    if (!known.has(key)) {
      const [x, y, z] = corner.p
      near.fill(Infinity)
      for (let i = 0; i < corners.length; i += 3) {
        const [a, b, c] = [corners[i] - x, corners[i + 1] - y, corners[i + 2] - z]
        const far = a * a + b * b + c * c
        if (far >= near[count - 1]) continue
        let at = count - 1
        for (; at > 0 && near[at - 1] > far; at--) {
          near[at] = near[at - 1]
          who[at] = who[at - 1]
        }
        near[at] = far
        who[at] = i / 3
      }
      const weights = new Map()
      near.forEach((far, i) => {
        for (const [joint, weight] of body.v[who[i]].w) weights.set(joint, (weights.get(joint) ?? 0) + weight / (far + 1e-5))
      })
      known.set(key, [...weights])
    }
    corner.w = known.get(key)
  }
  return mesh
}

/** Moves and turns a mesh. */
export function put(mesh, { at = [0, 0, 0], turn, size = 1 }, rotate) {
  const grow = Array.isArray(size) ? size : [size, size, size]
  const flips = grow[0] * grow[1] * grow[2] < 0
  const placed = {
    v: mesh.v.map(corner => {
      const p = corner.p.map((x, i) => x * grow[i])
      const n = unit(corner.n.map((x, i) => x / grow[i]))
      return { ...corner, p: add(turn ? rotate(turn, p) : p, at), n: turn ? rotate(turn, n) : n }
    }),
    f: flips ? mesh.f.map(([a, b, c]) => [a, c, b]) : mesh.f,
  }
  return placed
}

export const stick = (mesh, joint) => {
  for (const corner of mesh.v) corner.w = [[joint, 1]]
  return mesh
}

export const sizeOf = mesh => {
  const low = [Infinity, Infinity, Infinity]
  const high = [-Infinity, -Infinity, -Infinity]
  for (const { p } of mesh.v) {
    p.forEach((x, i) => {
      low[i] = Math.min(low[i], x)
      high[i] = Math.max(high[i], x)
    })
  }
  return { low, high }
}
