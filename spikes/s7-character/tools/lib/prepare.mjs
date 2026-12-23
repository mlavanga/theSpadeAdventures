// Turns the files of the packs into the two files that the game loads: a body, and clips that fit this body. Both are in metres
// with +Y up; the body looks along +Z, as glTF prescribes, and the clips move on the spot.
import { glbWriter } from './glb.mjs'
import { compareRigs, readAccessor, readPicture } from './gltf.mjs'
import { shrinkPng } from './image.mjs'

const ASSET = {
  version: '2.0', generator: 'spikes/s7-character/tools/fetch.mjs',
  copyright: 'CC0 1.0 Universal, by Quaternius (https://quaternius.com)',
}
const HIPS = 'pelvis'
const ATTRIBUTES = ['POSITION', 'NORMAL', 'TEXCOORD_0', 'JOINTS_0', 'WEIGHTS_0']
const PICTURE_SIZES = { color: 1024, normal: 1024, data: 512 }
const VERTICES = 34962
const INDICES = 34963

/**
 * One file with joints, skin, materials and reduced pictures. `pieces` are hair or beards from the same pack: they use the
 * same joints and are bound to the same rest pose, so their meshes can hang on the skin of the body.
 */
export function prepareBody(body, pieces) {
  const { json } = body
  const file = glbWriter()
  const nodes = json.nodes.map(({ name, children, translation, rotation, scale, mesh, skin }) =>
    ({ name, children: children && [...children], translation, rotation, scale, mesh, skin }))
  const materials = json.materials.map(material => withAuthorColour(body, material))
  const meshes = json.meshes.map(mesh => copyMesh(file, body, mesh, materials))
  for (const piece of pieces) {
    const { name, mesh } = piece.json.nodes.find(node => node.mesh !== undefined)
    nodes[json.scenes[0].nodes[0]].children.push(nodes.length)
    nodes.push({ name, mesh: meshes.length, skin: 0 })
    meshes.push(copyMesh(file, piece, piece.json.meshes[mesh], materials))
  }
  const images = json.images.map(({ name }, index) => {
    const kind = pictureKind(json, index)
    const picture = shrinkPng(readPicture(body, index), PICTURE_SIZES[kind], kind)
    return { name, mimeType: 'image/png', bufferView: file.addBytes(picture) }
  })
  return file.finish({
    asset: ASSET, scene: 0, scenes: json.scenes, nodes, meshes, materials, images, samplers: json.samplers,
    textures: json.textures.map(({ sampler, source }) => ({ sampler, source })),
    skins: json.skins.map(({ name, joints, inverseBindMatrices }) =>
      ({ name, joints, inverseBindMatrices: file.copy(body, inverseBindMatrices) })),
    animations: [restClip(file, nodes)],
  })
}

function copyMesh(file, source, { name, primitives }, materials) {
  return {
    name,
    primitives: primitives.map(({ attributes, indices, material }) => ({
      attributes: Object.fromEntries(ATTRIBUTES.map(attribute => [attribute, file.copy(source, attributes[attribute], VERTICES)])),
      indices: file.copy(source, indices, INDICES),
      material: materials.findIndex(({ name }) => name === source.json.materials[material].name),
    })),
  }
}

/** The pack has grey hair textures and keeps the hair colour in a second set of vertex colours, which the engine ignores. */
function withAuthorColour(body, material) {
  const { attributes } = body.json.meshes.flatMap(({ primitives }) => primitives)
    .find(primitive => body.json.materials[primitive.material] === material)
  const colour = attributes.COLOR_1 === undefined ? [] : [...readAccessor(body, attributes.COLOR_1).subarray(0, 4)]
  if (colour.every(value => value === 1)) return material
  return { ...material, pbrMetallicRoughness: { ...material.pbrMetallicRoughness, baseColorFactor: colour } }
}

function pictureKind({ materials, textures }, image) {
  const isUsedAs = slot => materials.some(material => textures[slot(material)?.index]?.source === image)
  if (isUsedAs(material => material.normalTexture)) return 'normal'
  return isUsedAs(material => material.pbrMetallicRoughness.baseColorTexture) ? 'color' : 'data'
}

/** The engine adds its animation player and the joint ids only to files that hold a clip, so the body gets a still one. */
function restClip(file, nodes) {
  const node = nodes.findIndex(({ name }) => name === HIPS)
  const sampler = { input: file.addFloats([0], 'SCALAR', bounds), output: file.addFloats(nodes[node].translation, 'VEC3') }
  return { name: 'Rest', samplers: [sampler], channels: [{ sampler: 0, target: { node, path: 'translation' } }] }
}

/**
 * All clips of the library for the proportions and the rest pose of the body. Seen from outside, every joint turns away from
 * its rest pose as in the library, and the legs carry the body so that its feet touch the ground when the library's do. The
 * library also stores its own bone lengths in every clip, which would deform the body, so all other movements are left out.
 */
export function prepareClips(library, body) {
  const { missing } = compareRigs(body, library)
  if (missing.length > 0) throw new Error(`the body lacks the animated joints ${missing.join(', ')}`)
  const file = glbWriter()
  const [from, to] = [library, body].map(restPose)
  const clips = library.json.animations.map(clip => ({ name: clip.name, tracks: fitTracks(readTracks(library, clip), from, to) }))
  const turning = new Set(clips.flatMap(({ tracks }) => tracks.filter(track => track.isAtRest === false).map(({ joint }) => joint)))
  const { nodes, indexOf } = skeleton(body.json)
  const animations = clips.map(({ name, tracks }) => {
    // A joint without a track stays where the clip before left it, so joints that turn in any clip have a track in all.
    const kept = tracks.filter(({ joint, path }) => path === 'translation' || turning.has(joint))
    return {
      name,
      samplers: kept.map(({ times, values, path }) => ({
        input: file.addFloats(times, 'SCALAR', bounds),
        output: file.addFloats(values.flat(), path === 'translation' ? 'VEC3' : 'VEC4'),
      })),
      channels: kept.map(({ joint, path }, sampler) => ({ sampler, target: { node: indexOf(to.get(joint).index), path } })),
    }
  })
  return file.finish({ asset: ASSET, scene: 0, scenes: [{ nodes: [indexOf(body.json.scenes[0].nodes[0])] }], nodes, animations })
}

/** The turns of all joints and the way of the hips: `{ joint, path, times, values }`, one value per key. */
function readTracks(library, { name, samplers, channels }) {
  return channels.flatMap(({ sampler, target: { node, path } }) => {
    const joint = library.json.nodes[node].name
    if (path !== 'rotation' && !(path === 'translation' && joint === HIPS)) return []
    const { input, output, interpolation = 'LINEAR' } = samplers[sampler]
    if (interpolation !== 'LINEAR') throw new Error(`${name} uses the unsupported interpolation ${interpolation}`)
    const [times, values] = [readAccessor(library, input), readAccessor(library, output)]
    const size = values.length / times.length
    const valueOf = (_, key) => [...values.subarray(key * size, (key + 1) * size)]
    return [{ joint, path, times: [...times], values: Array.from(times, valueOf) }]
  })
}

function fitTracks(tracks, from, to) {
  const hipTurns = tracks.find(({ joint, path }) => joint === HIPS && path === 'rotation')
  return tracks.map(track => {
    if (track.path === 'translation') return fitHips(track, hipTurns, from, to)
    const [source, target] = [from.get(track.joint), to.get(track.joint)]
    const before = multiply(invert(target.above), source.above)
    const after = multiply(invert(source.turn), target.turn)
    const values = track.values.map(value => normalise(multiply(multiply(before, value), after)))
    const isStill = values.every(value => isSameTurn(value, values[0]))
    const isAtRest = isStill && isSameTurn(values[0], target.rotation)
    return isStill ? { ...track, isAtRest, times: [0], values: [values[0]] } : { ...track, isAtRest, values }
  })
}

/**
 * Moves the point between the hip joints, on which the legs hang, in proportion to the length of the legs. The hips
 * themselves are the wrong measure: they sit at another height above the hip joints in every body.
 */
function fitHips(track, turns, from, to) {
  const [source, target] = [from, to].map(joints => {
    const middle = name => add(joints.get(`${name}_l`).position, joints.get(`${name}_r`).position).map(part => part / 2)
    const [hips, legs] = [joints.get(HIPS), middle('thigh')]
    return { ...hips, legs: subtract(legs, hips.position), length: legs[1] - middle('foot')[1] }
  })
  const scale = target.length / source.length
  const places = track.values.map((place, key) => {
    const turn = multiply(multiply(source.above, turns.values[key]), invert(source.turn))
    const swing = legs => subtract(rotate(turn, legs), legs)
    const moved = add(rotate(source.above, subtract(place, source.translation)), swing(source.legs))
    return add(target.translation, rotate(invert(target.above), subtract(moved.map(part => scale * part), swing(target.legs))))
  })
  // The first and the last key stay even if nothing moves: they give the clip its length.
  const isStill = places.every(place => subtract(place, places[0]).every(part => Math.abs(part) < 1e-6))
  const keys = isStill ? [0, places.length - 1] : [...places.keys()]
  return { ...track, times: keys.map(key => track.times[key]), values: keys.map(key => places[key]) }
}

/** Maps the name of every node to its place in the rest pose; `above` and `turn` are seen from outside the rig. */
function restPose({ json }) {
  const joints = new Map()
  const visit = (index, above) => {
    const { name, rotation = [0, 0, 0, 1], translation = [0, 0, 0], children = [] } = json.nodes[index]
    const local = normalise(rotation)
    const joint = {
      index, translation, rotation: local, above: above.turn, turn: multiply(above.turn, local),
      position: add(above.position, rotate(above.turn, translation)),
    }
    joints.set(name, joint)
    for (const child of children) visit(child, joint)
  }
  for (const node of json.scenes[0].nodes) visit(node, { turn: [0, 0, 0, 1], position: [0, 0, 0] })
  return joints
}

/** The nodes without meshes, and where each of them went. */
function skeleton({ nodes }) {
  const kept = nodes.flatMap(({ mesh }, index) => mesh === undefined ? [index] : [])
  const indexOf = index => kept.indexOf(index)
  return {
    indexOf,
    nodes: kept.map(index => {
      const { name, children, translation, rotation, scale } = nodes[index]
      return { name, children: children?.map(indexOf).filter(child => child >= 0), translation, rotation, scale }
    }),
  }
}

const bounds = values => ({ min: [Math.min(...values)], max: [Math.max(...values)] })
const add = (a, b) => a.map((part, axis) => part + b[axis])
const subtract = (a, b) => a.map((part, axis) => part - b[axis])

const invert = ([x, y, z, w]) => [-x, -y, -z, w]
const multiply = ([x, y, z, w], [a, b, c, d]) => [
  w * a + x * d + y * c - z * b, w * b - x * c + y * d + z * a, w * c + x * b - y * a + z * d, w * d - x * a - y * b - z * c,
]
const rotate = (turn, [x, y, z]) => multiply(multiply(turn, [x, y, z, 0]), invert(turn)).slice(0, 3)
const normalise = turn => {
  const length = Math.sqrt(turn.reduce((sum, part) => sum + part * part, 0))
  return turn.map(part => part / length)
}
/** True below a hundredth of a degree. */
const isSameTurn = (a, b) => Math.abs(a.reduce((sum, part, i) => sum + part * b[i], 0)) > 1 - 1e-9
