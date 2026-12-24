// Reads, describes and compares glTF files. They come from strangers, so an address inside a file may only name a file
// beside it. A valid file may leave out what other files have: an extension takes its place, or all numbers are zero. Such a
// file is described as far as glTF alone can tell, and `problems` says what the engine misses in it.
import { existsSync, readFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { probePicture } from './image.mjs'
import { isPlainPath } from './zip.mjs'

// Limits of the pinned engine, from bevy_gltf, gltf-json and bevy_image with the features of the root Cargo.toml.
const MAX_JOINTS = 256
const PICTURE_FORMATS = ['png', 'jpeg', 'ktx2']
const EXTENSIONS = [
  'KHR_lights_punctual', 'KHR_materials_emissive_strength', 'KHR_materials_ior', 'KHR_materials_transmission',
  'KHR_materials_unlit', 'KHR_texture_transform',
]

const GLB_MAGIC = 0x46546c67
const JSON_CHUNK = 0x4e4f534a
const BINARY_CHUNK = 0x004e4942
const SIZES = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 }
const COMPONENTS = {
  5120: { bytes: 1, read: 'readInt8', one: 127 },
  5121: { bytes: 1, read: 'readUInt8', one: 255 },
  5122: { bytes: 2, read: 'readInt16LE', one: 32767 },
  5123: { bytes: 2, read: 'readUInt16LE', one: 65535 },
  5125: { bytes: 4, read: 'readUInt32LE' },
  5126: { bytes: 4, read: 'readFloatLE' },
}

/** @returns {{json: object, buffers: (Buffer | null)[], folder: string}} a buffer that only an extension can fill is null */
export const loadGltf = file => parseGltf(readFileSync(file), file)

/** The same with bytes that are not on the disk yet. `file` gives the name for messages and the folder for addresses. */
export function parseGltf(bytes, file) {
  const folder = dirname(file)
  const isGlb = bytes.length >= 12 && bytes.readUInt32LE(0) === GLB_MAGIC
  let { json, binary } = isGlb ? splitGlb(bytes, file) : { json: bytes }
  try {
    json = JSON.parse(json)
  } catch (error) {
    throw new Error(`${basename(file)} is no glTF: ${error.message}`)
  }
  const buffers = (json.buffers ?? []).map(({ uri }, index) => {
    if (uri !== undefined) return readAddress(folder, uri)
    // The binary part is the first buffer of a GLB and no other. Any other buffer without an address is a stand-in for data
    // that an extension such as meshopt keeps packed elsewhere.
    if (!isGlb || index > 0) return null
    if (!binary) throw new Error(`${basename(file)} has no binary part`)
    return binary
  })
  return { json, buffers, folder }
}

function splitGlb(bytes, file) {
  const chunks = {}
  for (let position = 12; position + 8 <= bytes.length;) {
    const end = position + 8 + bytes.readUInt32LE(position)
    if (end > bytes.length) throw new Error(`${basename(file)} is cut short`)
    chunks[bytes.readUInt32LE(position + 4)] ??= bytes.subarray(position + 8, end)
    position = end
  }
  return { json: chunks[JSON_CHUNK] ?? '', binary: chunks[BINARY_CHUNK] }
}

function readAddress(folder, uri) {
  const data = /^data:[^,]*;base64,(.*)$/s.exec(uri)
  if (data) return Buffer.from(data[1], 'base64')
  if (!isPlainPath(pathOf(uri))) throw new Error(`${uri} leads outside its folder`)
  return readFileSync(join(folder, pathOf(uri)))
}

const pathOf = uri => decodeURIComponent(uri).replace(/^(\.\/)+/, '')

/**
 * True if the data of an accessor or a picture lie in their view as they are. They do not if they are sparse, if there is no
 * view, if its buffer is only a stand-in, or if the file requires an extension to read the view.
 */
function hasPlainData({ json, buffers }, { bufferView, sparse }) {
  const { buffer, extensions = {} } = json.bufferViews?.[bufferView] ?? {}
  return !sparse && Boolean(buffers[buffer]) && !Object.keys(extensions).some(name => json.extensionsRequired?.includes(name))
}

/** The bytes of a picture, or null when nothing in the file or beside it holds them. */
export function readPicture(gltf, index) {
  const { json, buffers, folder } = gltf
  const { uri, bufferView } = json.images?.[index] ?? {}
  if (uri === undefined) {
    if (!hasPlainData(gltf, { bufferView })) return null
    const { buffer, byteOffset = 0, byteLength } = json.bufferViews[bufferView]
    return buffers[buffer].subarray(byteOffset, byteOffset + byteLength)
  }
  const isFile = !uri.startsWith('data:') && isPlainPath(pathOf(uri))
  return isFile && !existsSync(join(folder, pathOf(uri))) ? null : readAddress(folder, uri)
}

/** The bytes of an accessor without the gaps that a file may leave between elements. */
export function accessorBytes(gltf, index) {
  const { json, buffers } = gltf
  const { bufferView, byteOffset = 0, componentType, count, type } = json.accessors[index]
  if (!hasPlainData(gltf, json.accessors[index])) {
    throw new Error(`accessor ${index} has no plain data: they are packed, sparse or left out`)
  }
  const { buffer, byteOffset: start = 0, byteStride } = json.bufferViews[bufferView]
  const size = SIZES[type] * COMPONENTS[componentType].bytes
  const stride = byteStride ?? size
  const first = start + byteOffset
  if (count > 0 && first + (count - 1) * stride + size > buffers[buffer].length) {
    throw new Error(`accessor ${index} reads beyond the end of its buffer`)
  }
  const part = (from, length) => buffers[buffer].subarray(from, from + length)
  return stride === size ? part(first, count * size)
    : Buffer.concat(Array.from({ length: count }, (_, i) => part(first + i * stride, size)))
}

/** All numbers of an accessor, one after the other; normalised integers become fractions. */
export function readAccessor(gltf, index) {
  const { componentType, count, type, normalized } = gltf.json.accessors[index]
  const { bytes, read, one } = COMPONENTS[componentType]
  const data = accessorBytes(gltf, index)
  return Float64Array.from({ length: count * SIZES[type] }, (_, i) => {
    const value = data[read](i * bytes)
    return normalized ? Math.max(-1, value / one) : value
  })
}

/** The time of the last key. Where the keys cannot be read, `max` tells it, which glTF demands for times. Null if that fails. */
function lastTime(gltf, input) {
  const accessor = gltf.json.accessors[input]
  return hasPlainData(gltf, accessor) ? readAccessor(gltf, input).at(-1) : accessor.max?.[0] ?? null
}

/** Skins, clips, geometry and pictures of a file, and whatever in it the engine would refuse. */
export function describeGltf(gltf) {
  const { json } = gltf
  const problems = []
  const skins = (json.skins ?? []).map(({ name, joints }) => {
    if (joints.length > MAX_JOINTS) problems.push(`skin ${name} has ${joints.length} joints, the engine takes ${MAX_JOINTS}`)
    return { name, joints: joints.length, jointNames: joints.map(node => nodeName(json, node)) }
  })
  const clips = (json.animations ?? []).map(({ name, samplers, channels }) => {
    if (channels.some(({ target }) => target.node === undefined)) problems.push(`clip ${name} moves something that is no node`)
    if (samplers.some(({ input }) => json.accessors[input].sparse)) {
      problems.push(`clip ${name} has sparse times, which the engine skips`)
    }
    const times = samplers.map(({ input }) => lastTime(gltf, input))
    return { name, duration: times.includes(null) ? null : round(Math.max(0, ...times)), tracks: channels.length }
  })
  const meshes = (json.meshes ?? []).map(({ name, primitives }) => {
    const shapes = primitives.filter(({ attributes }) => attributes.POSITION !== undefined)
    if (shapes.length < primitives.length) problems.push(`mesh ${name} has a shape without positions`)
    return {
      name,
      triangles: sum(shapes.map(shape => countTriangles(json, shape))),
      vertices: sum(shapes.map(({ attributes }) => json.accessors[attributes.POSITION].count)),
      attributes: [...new Set(primitives.flatMap(({ attributes }) => Object.keys(attributes)))],
    }
  })
  const textures = (json.textures ?? []).map(({ source, extensions = {} }, index) => {
    // The engine reads `source` alone. glTF allows only PNG and JPEG there, so pictures in other formats hang on an extension.
    const found = source ?? Object.values(extensions).find(extension => extension?.source !== undefined)?.source
    const { name, uri } = json.images?.[found] ?? {}
    const label = name ?? uri ?? `texture ${index}`
    const bytes = readPicture(gltf, found)
    const picture = bytes ? probePicture(bytes) : { format: 'missing', width: null, height: null }
    if (!bytes) problems.push(uri ? `${uri} is missing` : `${label} has no picture`)
    else if (!PICTURE_FORMATS.includes(picture.format)) problems.push(`${label} has the unsupported format ${picture.format}`)
    else if (source === undefined) problems.push(`${label} hangs on an extension that the engine ignores`)
    return { name: label, ...picture, bytes: bytes?.length ?? 0, uses: textureUses(json, index) }
  })
  // The engine reads sparse accessors, except for times. A missing view is a mistake to it and does not stand for zeros.
  const unreadable = (json.accessors ?? []).filter(accessor => !accessor.sparse && !hasPlainData(gltf, accessor))
  if (unreadable.length > 0) problems.push(`accessors whose data the engine cannot read: ${unreadable.length}`)
  for (const extension of json.extensionsRequired ?? []) {
    if (!EXTENSIONS.includes(extension)) problems.push(`the engine does not support the required extension ${extension}`)
  }
  const [triangles, vertices] = ['triangles', 'vertices'].map(what => sum(meshes.map(mesh => mesh[what])))
  return {
    generator: json.asset?.generator, extensionsRequired: json.extensionsRequired ?? [],
    skins, clips, triangles, vertices, meshes, textures, problems,
  }
}

function countTriangles(json, { indices, attributes, mode = 4 }) {
  const { count } = json.accessors[indices ?? attributes.POSITION]
  return mode === 4 ? count / 3 : mode > 4 ? count - 2 : 0
}

function textureUses(json, texture) {
  const uses = []
  for (const { name, pbrMetallicRoughness: pbr = {}, normalTexture, occlusionTexture, emissiveTexture } of json.materials ?? []) {
    const slots = {
      baseColor: pbr.baseColorTexture, metallicRoughness: pbr.metallicRoughnessTexture, normal: normalTexture,
      occlusion: occlusionTexture, emissive: emissiveTexture,
    }
    for (const [slot, info] of Object.entries(slots)) if (info?.index === texture) uses.push(`${name} ${slot}`)
  }
  return uses
}

/**
 * Animated nodes that the body does not have. The engine finds the target of a track by the names of all nodes from the top
 * of the scene down to the joint, so a joint with the right name in another place does not move either.
 */
export function compareRigs(body, animations) {
  const [bodyPaths, paths] = [body, animations].map(({ json }) => nodePaths(json))
  const places = new Map([...bodyPaths].map(([node, path]) => [nodeName(body.json, node), path]))
  const known = new Set(bodyPaths.values())
  const targets = (animations.json.animations ?? []).flatMap(({ channels }) => channels.map(({ target }) => target.node))
  const animated = new Set(targets.filter(node => node !== undefined))
  const report = { animatedJoints: animated.size, missing: [], otherPath: [] }
  for (const node of animated) {
    const joint = nodeName(animations.json, node)
    const path = paths.get(node)
    if (!places.has(joint)) report.missing.push(joint)
    else if (!known.has(path)) report.otherPath.push({ joint, animations: path, body: places.get(joint) })
  }
  return report
}

/** Maps every node of the scenes to the names from the top down to it, such as `Armature/root/pelvis`. */
export function nodePaths(json) {
  const paths = new Map()
  const visit = (node, above) => {
    if (paths.has(node)) throw new Error('the nodes form no tree')
    paths.set(node, [...above, nodeName(json, node)].join('/'))
    for (const child of json.nodes[node].children ?? []) visit(child, [...above, nodeName(json, node)])
  }
  for (const { nodes = [] } of json.scenes ?? []) for (const node of nodes) visit(node, [])
  return paths
}

// The engine gives nameless nodes the same stand-in.
const nodeName = (json, node) => json.nodes[node].name ?? `GltfNode${node}`
const sum = values => values.reduce((total, value) => total + value, 0)
const round = value => Number(value.toFixed(3))
