// The bodies of the pack: joints, skin, eyes, brows and hair, and how their proportions change from hero to hero.
import { readAccessor } from '../gltf.mjs'
import { add, inverse, mul, rotate, sub, turnTimes, turnUnit, unit } from './maths.mjs'

/** The last joints of fingers and toes never move by themselves. Their skin follows the joint before. */
const isEnd = name => name.includes('leaf')

/** @returns joints { name, parent, turn, at, world } with the place and the turn seen from outside, and meshes by their use */
export function readBody(gltf) {
  const { json } = gltf
  const joints = []
  const visit = (node, parent, above) => {
    const { name, rotation = [0, 0, 0, 1], translation = [0, 0, 0], children = [], mesh } = json.nodes[node]
    if (mesh !== undefined || isEnd(name)) return
    const turn = turnUnit(rotation)
    const joint = { name, parent, turn, at: add(above.at, rotate(above.world, translation)), world: turnTimes(above.world, turn) }
    joints.push(joint)
    const index = joints.length - 1
    for (const child of children) visit(child, index, joint)
  }
  const [top] = json.scenes[0].nodes
  for (const child of json.nodes[top].children) visit(child, -1, { at: [0, 0, 0], world: [0, 0, 0, 1] })
  const read = part => json.meshes.flatMap(({ primitives }) => primitives)
    .filter(({ material }) => json.materials[material].name.includes(part)).map(primitive => readMesh(gltf, primitive, joints))[0]
  return { joints, skin: read('Superhero'), eyes: read('Eyes'), brows: read('Hair') }
}

/** Hair or a beard, which hangs on the same joints. */
export const readPiece = (gltf, joints) => readMesh(gltf, gltf.json.meshes[0].primitives[0], joints)

function readMesh(gltf, { attributes, indices }, joints) {
  const { json } = gltf
  const names = json.skins[0].joints.map(node => json.nodes[node].name)
  const parents = new Map(json.nodes.flatMap(({ name, children = [] }) => children.map(child => [json.nodes[child].name, name])))
  const places = names.map(name => joints.findIndex(joint => joint.name === (isEnd(name) ? parents.get(name) : name)))
  const all = (key, size) => {
    const values = readAccessor(gltf, attributes[key])
    return Array.from({ length: values.length / size }, (_, i) => [...values.subarray(i * size, (i + 1) * size)])
  }
  const [p, n, t, j, w] = [all('POSITION', 3), all('NORMAL', 3), all('TEXCOORD_0', 2), all('JOINTS_0', 4), all('WEIGHTS_0', 4)]
  const corners = readAccessor(gltf, indices)
  return {
    v: p.map((place, i) => {
      const weights = new Map()
      j[i].forEach((joint, k) => {
        if (w[i][k] > 0) weights.set(places[joint], (weights.get(places[joint]) ?? 0) + w[i][k])
      })
      return { p: place, n: unit(n[i]), t: t[i], w: [...weights] }
    }),
    f: Array.from({ length: corners.length / 3 }, (_, i) => [...corners.subarray(3 * i, 3 * i + 3)]),
  }
}

/**
 * Other proportions with the same joints. `moves` shifts joints with everything that hangs on them, `sizes` makes what follows a
 * joint larger, `bulk(corner, share)` thickens: `share(name)` is how much of the corner follows joints whose name begins so.
 */
export function reshape(joints, meshes, { moves = {}, sizes = {}, bulk = () => 0 }) {
  const shifts = []
  joints.forEach(({ name, parent }, i) => { shifts[i] = add(parent < 0 ? [0, 0, 0] : shifts[parent], moves[name] ?? [0, 0, 0]) })
  const change = mesh => ({
    f: mesh.f,
    v: mesh.v.map(corner => {
      const share = name => corner.w.reduce((sum, [joint, weight]) => sum + (joints[joint].name.startsWith(name) ? weight : 0), 0)
      let p = add(corner.p, mul(corner.n, bulk(corner, share)))
      for (const [joint, weight] of corner.w) {
        const grow = (sizes[joints[joint].name] ?? 1) - 1
        p = add(p, mul(add(shifts[joint], mul(sub(corner.p, joints[joint].at), grow)), weight))
      }
      return { ...corner, p }
    }),
  })
  return [joints.map((joint, i) => ({ ...joint, at: add(joint.at, shifts[i]) })), meshes.map(change)]
}

/** The place of a joint seen from the joint above it. */
export function localPlace(joints, { parent, at }) {
  return parent < 0 ? at : rotate(inverse(joints[parent].world), sub(at, joints[parent].at))
}
