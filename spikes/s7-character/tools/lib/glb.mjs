import { accessorBytes } from './gltf.mjs'

const FLOAT = 5126
const SIZES = { SCALAR: 1, VEC3: 3, VEC4: 4 }

/** Collects the data of a new glTF and packs everything into one GLB. Equal data is stored once. */
export function glbWriter() {
  const parts = []
  const bufferViews = []
  const accessors = []
  const known = new Map()
  let length = 0

  function addBytes(bytes, target) {
    const padding = -bytes.length & 3
    bufferViews.push({ buffer: 0, byteOffset: length, byteLength: bytes.length, target })
    parts.push(bytes, Buffer.alloc(padding))
    length += bytes.length + padding
    return bufferViews.length - 1
  }

  function addAccessor(bytes, description, target) {
    const key = `${JSON.stringify(description)} ${target} ${bytes.toString('latin1')}`
    if (!known.has(key)) {
      accessors.push({ bufferView: addBytes(bytes, target), ...description })
      known.set(key, accessors.length - 1)
    }
    return known.get(key)
  }

  return {
    /** Stores a picture and returns the index of its buffer view. */
    addBytes,
    /** Stores numbers as 32-bit floats and returns the index of the accessor. */
    addFloats(values, type, bounds) {
      const floats = Float32Array.from(values)
      const description = { componentType: FLOAT, count: floats.length / SIZES[type], type, ...bounds?.(floats) }
      return addAccessor(Buffer.from(floats.buffer), description)
    },
    /** Copies an accessor of another file bit by bit. */
    copy(gltf, index, target) {
      const { componentType, normalized, count, type, min, max } = gltf.json.accessors[index]
      return addAccessor(accessorBytes(gltf, index), { componentType, normalized, count, type, min, max }, target)
    },
    finish(json) {
      const whole = { ...json, accessors, bufferViews, buffers: [{ byteLength: length }] }
      const text = Buffer.from(JSON.stringify(whole))
      const padded = Buffer.concat([text, Buffer.alloc(-text.length & 3, ' ')])
      const header = Buffer.alloc(12)
      header.write('glTF')
      header.writeUInt32LE(2, 4)
      header.writeUInt32LE(12 + 8 + padded.length + 8 + length, 8)
      return Buffer.concat([header, chunkHead('JSON', padded.length), padded, chunkHead('BIN\0', length), ...parts])
    },
  }
}

function chunkHead(type, length) {
  const head = Buffer.alloc(8)
  head.writeUInt32LE(length)
  head.write(type, 4, 'latin1')
  return head
}
