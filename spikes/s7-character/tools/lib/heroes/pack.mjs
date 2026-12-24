// Writes a dressed hero as one GLB with one skin and three meshes: flesh, cloth and kit, each with a material of its own.
import { glbWriter } from '../glb.mjs'
import { encodeJpeg } from '../jpeg.mjs'
import { localPlace } from './body.mjs'
import { inverse, rotate } from './maths.mjs'
import { places } from './mesh.mjs'

const CORNERS = 34962
const TRIANGLES = 34963
const LINEAR = 9729
const SMOOTH = 9987
const REPEAT = 10497

/** `parts`: { name, mesh, pictures: { color, relief, gloss, glow }, material } */
export function packHero({ asset, joints, parts }) {
  const file = glbWriter()
  const images = []
  const textures = []
  const texture = (name, picture, quality) => {
    images.push({ name, mimeType: 'image/jpeg', bufferView: file.addBytes(encodeJpeg(picture, quality)) })
    textures.push({ sampler: 0, source: images.length - 1 })
    return { index: textures.length - 1 }
  }
  const nodes = joints.map((joint, i) => ({
    name: joint.name,
    children: joints.flatMap(({ parent }, child) => parent === i ? [child] : []),
    translation: localPlace(joints, joint).map(x => neat(x)), rotation: joint.turn,
  })).map(({ children, ...node }) => children.length > 0 ? { ...node, children } : node)
  const top = { name: 'figure', children: joints.flatMap(({ parent }, i) => parent < 0 ? [i] : []) }
  const materials = []
  const meshes = []
  for (const { name, mesh, pictures, material = {} } of parts) {
    const { color, relief, gloss, glow } = pictures
    materials.push({
      name, doubleSided: true, ...material,
      pbrMetallicRoughness: {
        baseColorTexture: texture(`${name}_color`, color, 86),
        metallicRoughnessTexture: gloss && texture(`${name}_gloss`, gloss, 80),
        metallicFactor: gloss ? 1 : 0, roughnessFactor: 1,
      },
      normalTexture: relief && texture(`${name}_relief`, relief, 88),
      ...glow && { emissiveTexture: texture(`${name}_glow`, glow, 85), emissiveFactor: [1, 1, 1] },
    })
    top.children.push(nodes.length)
    nodes.push({ name, mesh: meshes.length, skin: 0 })
    meshes.push({ name, primitives: [writeMesh(file, mesh, materials.length - 1)] })
  }
  nodes.push(top)
  const matrices = joints.flatMap(({ at, world }) => {
    const back = inverse(world)
    const columns = [[1, 0, 0], [0, 1, 0], [0, 0, 1]].map(axis => rotate(back, axis))
    return [...columns.flatMap(column => [...column, 0]), ...rotate(back, at.map(x => -x)), 1]
  })
  return file.finish({
    asset, scene: 0, scenes: [{ nodes: [nodes.length - 1] }], nodes, meshes, materials, images, textures,
    samplers: [{ magFilter: LINEAR, minFilter: SMOOTH, wrapS: REPEAT, wrapT: REPEAT }],
    skins: [{ name: 'figure', joints: joints.map((_, i) => i), inverseBindMatrices: file.addNumbers(Float32Array.from(matrices), 'MAT4') }],
  })
}

function writeMesh(file, mesh, material) {
  const { v, f } = shareCorners(mesh)
  const joints = new Uint8Array(4 * v.length)
  // Weights stay 16-bit numbers: the tests of `ts_animation` read them out of the file themselves (`dress/film.rs`).
  const weights = new Uint16Array(4 * v.length)
  // The engine makes 32-bit numbers of these. A step of 16 bits is a sixtieth of a pixel, and the file is 60 KB smaller.
  const spots = new Uint16Array(2 * v.length)
  v.forEach(({ w }, i) => fourWeights(w).forEach(([joint, weight], k) => {
    joints[4 * i + k] = joint
    weights[4 * i + k] = weight
  }))
  v.forEach(({ t }, i) => t.forEach((x, axis) => {
    if (!(x >= 0 && x <= 1)) throw new Error(`a corner lies outside its picture: ${t}`)
    spots[2 * i + axis] = Math.round(65535 * x)
  }))
  const flat = (key, digits) => Float32Array.from(v.flatMap(corner => corner[key].map(x => neat(x, digits))))
  return {
    attributes: {
      POSITION: file.addNumbers(flat('p', 17), 'VEC3', { target: CORNERS, hasBounds: true }),
      NORMAL: file.addNumbers(flat('n', 12), 'VEC3', { target: CORNERS }),
      TEXCOORD_0: file.addNumbers(spots, 'VEC2', { target: CORNERS, normalized: true }),
      JOINTS_0: file.addNumbers(joints, 'VEC4', { target: CORNERS }),
      WEIGHTS_0: file.addNumbers(weights, 'VEC4', { target: CORNERS, normalized: true }),
    },
    indices: file.addNumbers(Uint16Array.from(f.flat()), 'SCALAR', { target: TRIANGLES }),
    material,
  }
}

/** Rounds to whole steps of 2^-digits, so that the last bit of a sine never decides about the file. */
const neat = (x, digits = 17) => Math.round(x * 2 ** digits) / 2 ** digits + 0

/** Corners that agree in everything are stored once. */
function shareCorners(mesh) {
  const at = places(mesh)
  const known = new Map()
  const v = []
  const index = mesh.v.map((corner, i) => {
    const key = [at[i], ...corner.n.map(x => Math.round(x * 200)), ...corner.t.map(x => Math.round(x * 8000)), corner.w.map(String)].join()
    if (!known.has(key)) {
      known.set(key, v.length)
      v.push(corner)
    }
    return known.get(key)
  })
  if (v.length > 65535) throw new Error('too many corners for one mesh')
  const f = mesh.f.map(face => face.map(i => index[i])).filter(([a, b, c]) => a !== b && b !== c && c !== a)
  return { v, f }
}

/** The four strongest weights in 65535ths, exactly 65535 together. */
function fourWeights(w) {
  const strongest = w.toSorted((a, b) => b[1] - a[1] || a[0] - b[0]).slice(0, 4)
  const total = strongest.reduce((sum, [, weight]) => sum + weight, 0)
  if (!(total > 0)) throw new Error('a corner follows no joint')
  const whole = strongest.map(([joint, weight]) => [joint, Math.round(65535 * weight / total)])
  whole[0][1] += 65535 - whole.reduce((sum, [, weight]) => sum + weight, 0)
  return whole
}
