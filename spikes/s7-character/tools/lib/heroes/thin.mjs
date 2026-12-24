// Fewer triangles where nobody misses them: corners inside a smooth surface move onto a neighbour, the cheapest first. Seams of
// the texture, hard edges and rims stay as they are, so pictures and weights stay exact.
import { cross, dot, length, sub, unit } from './maths.mjs'
import { places, tidy } from './mesh.mjs'

/** @param value how much a place matters: 1 by default, more for a face */
export function thin(mesh, target, value = () => 1) {
  const at = places(mesh)
  const spots = []
  mesh.v.forEach((corner, i) => (spots[at[i]] ??= []).push(i))
  const point = spots.map(([first]) => mesh.v[first].p)
  const worth = spots.map(([first]) => value(mesh.v[first]))
  const faces = mesh.f.map(face => [...face]).filter(([a, b, c]) => at[a] !== at[b] && at[b] !== at[c] && at[c] !== at[a])
  let alive = faces.length
  const fan = spots.map(() => new Set())
  faces.forEach((face, i) => face.forEach(corner => fan[at[corner]].add(i)))
  const normalOf = ([a, b, c]) => cross(sub(b, a), sub(c, a))
  const quadric = spots.map(() => new Float64Array(10))
  const uses = new Map()
  for (const face of faces) {
    const normal = normalOf(face.map(i => point[at[i]]))
    const area = length(normal)
    if (area < 1e-14) continue
    const [a, b, c] = unit(normal)
    const d = -dot([a, b, c], point[at[face[0]]])
    const terms = [a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d]
    for (const i of face) terms.forEach((term, k) => { quadric[at[i]][k] += term * area })
    for (let i = 0; i < 3; i++) {
      const [p, q] = [at[face[i]], at[face[(i + 1) % 3]]]
      const key = p < q ? p * 65536 + q : q * 65536 + p
      uses.set(key, (uses.get(key) ?? 0) + 1)
    }
  }
  const isFixed = spots.map(corners => corners.length > 1)
  for (const [key, times] of uses) {
    if (times === 2) continue
    isFixed[Math.floor(key / 65536)] = true
    isFixed[key % 65536] = true
  }
  const errorAt = (q, [x, y, z]) => q[0] * x * x + 2 * q[1] * x * y + 2 * q[2] * x * z + 2 * q[3] * x + q[4] * y * y + 2 * q[5] * y * z
    + 2 * q[6] * y + q[7] * z * z + 2 * q[8] * z + q[9]
  const unlike = (a, b) => {
    const other = new Map(b)
    return a.reduce((sum, [joint, weight]) => sum + Math.abs(weight - (other.get(joint) ?? 0)), 0)
  }

  /** The neighbour that a place can move onto with the least harm. */
  const best = place => {
    const neighbours = new Map()
    for (const i of fan[place]) {
      for (const corner of faces[i]) {
        if (at[corner] === place) continue
        const known = neighbours.get(at[corner])
        neighbours.set(at[corner], known === undefined || known === corner ? corner : -1)
      }
    }
    let found = null
    const own = mesh.v[spots[place][0]]
    for (const [other, corner] of neighbours) {
      if (corner < 0) continue
      const to = point[other]
      const far = length(sub(to, point[place]))
      const cost = worth[place] * (Math.max(0, errorAt(quadric[place], to)) + far * far * far * far * (0.4 + 3 * unlike(own.w, mesh.v[corner].w)))
      if (found && cost >= found.cost) continue
      const keepsShape = [...fan[place]].every(i => {
        const corners = faces[i].map(k => at[k])
        if (corners.includes(other)) return true
        const before = normalOf(corners.map(k => point[k]))
        const after = normalOf(corners.map(k => k === place ? to : point[k]))
        return dot(before, after) > 0.6 * length(before) * length(after) && length(after) > 1e-9
      })
      if (keepsShape) found = { place, other, corner, cost }
    }
    return found
  }

  while (alive > target) {
    const moves = spots.flatMap((_, place) => isFixed[place] || fan[place].size === 0 ? [] : best(place) ?? []).sort((a, b) => a.cost - b.cost || a.place - b.place)
    const touched = new Set()
    let done = 0
    for (const { place, other, corner } of moves.slice(0, Math.ceil(moves.length / 3))) {
      if (alive <= target) break
      const near = [...fan[place]].flatMap(i => faces[i].map(k => at[k]))
      if (near.some(spot => touched.has(spot))) continue
      near.forEach(spot => touched.add(spot))
      for (const i of [...fan[place]]) {
        if (faces[i].some(k => at[k] === other)) {
          faces[i].forEach(k => fan[at[k]].delete(i))
          faces[i] = null
          alive--
        } else {
          faces[i] = faces[i].map(k => at[k] === place ? corner : k)
          fan[other].add(i)
        }
      }
      fan[place].clear()
      quadric[place].forEach((term, k) => { quadric[other][k] += term })
      done++
    }
    if (done === 0) break
  }
  return tidy({ v: mesh.v, f: faces.filter(Boolean) })
}
