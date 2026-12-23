// Pictures without any image program: recognises formats, reads and writes 8-bit PNG and reduces textures. The result has to
// match a pinned SHA-256 with every build of Node, so sums are exact and the compressor uses run lengths only: searching for
// longer matches differs between the variants of zlib.
import { constants, crc32, deflateSync, inflateSync } from 'node:zlib'

const PNG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])
const KTX2 = Buffer.from([0xab, 0x4b, 0x54, 0x58, 0x20, 0x32, 0x30, 0xbb, 0x0d, 0x0a, 0x1a, 0x0a])
const CHANNELS = { 0: 1, 2: 3, 4: 2, 6: 4 }
const COLOUR_TYPE = { 1: 0, 2: 4, 3: 2, 4: 6 }
const MAX_PIXELS = 8192 * 8192

/** Format and size of a picture, from its content. The format is `unknown` when it is none that the tools know. */
export function probePicture(bytes) {
  if (bytes.length >= 24 && bytes.subarray(0, 8).equals(PNG)) {
    return { format: 'png', width: bytes.readUInt32BE(16), height: bytes.readUInt32BE(20) }
  }
  if (bytes.length >= 48 && bytes.subarray(0, 12).equals(KTX2)) {
    const basis = bytes.readUInt32LE(12) === 0 || bytes.readUInt32LE(44) === 1
    return { format: basis ? 'ktx2-basis' : 'ktx2', width: bytes.readUInt32LE(20), height: bytes.readUInt32LE(24) }
  }
  if (bytes.length >= 4 && bytes.readUInt16BE(0) === 0xffd8) return probeJpeg(bytes)
  if (bytes.subarray(0, 4).toString('latin1') === 'RIFF' && bytes.subarray(8, 12).toString('latin1') === 'WEBP') {
    return probeWebp(bytes)
  }
  return { format: 'unknown', width: null, height: null }
}

function probeJpeg(bytes) {
  for (let position = 2; position + 9 <= bytes.length && bytes[position] === 0xff;) {
    const marker = bytes[position + 1]
    const isFrame = marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)
    if (isFrame) return { format: 'jpeg', width: bytes.readUInt16BE(position + 7), height: bytes.readUInt16BE(position + 5) }
    position += 2 + bytes.readUInt16BE(position + 2)
  }
  return { format: 'unknown', width: null, height: null }
}

/** Each of the three kinds of WebP keeps its size in another way: lossy, lossless, and extended by a head for both. */
function probeWebp(bytes) {
  const found = (width, height) => ({ format: 'webp', width, height })
  const kind = bytes.toString('latin1', 12, 16)
  if (kind === 'VP8 ' && bytes.length >= 30 && bytes.readUIntBE(23, 3) === 0x9d012a) {
    return found(bytes.readUInt16LE(26) & 0x3fff, bytes.readUInt16LE(28) & 0x3fff)
  }
  if (kind === 'VP8L' && bytes.length >= 25) {
    const bits = bytes.readUInt32LE(21)
    return found((bits & 0x3fff) + 1, (bits >>> 14 & 0x3fff) + 1)
  }
  if (kind === 'VP8X' && bytes.length >= 30) return found(bytes.readUIntLE(24, 3) + 1, bytes.readUIntLE(27, 3) + 1)
  return found(null, null)
}

/** @returns {{width: number, height: number, channels: number, data: Uint8Array}} */
export function decodePng(bytes) {
  const { format, width, height } = probePicture(bytes)
  if (format !== 'png' || bytes.length < 33 || width * height === 0 || width * height > MAX_PIXELS) {
    throw new Error('damaged PNG header')
  }
  const channels = CHANNELS[bytes[25]]
  if (bytes[24] !== 8 || !channels || bytes[28] !== 0) {
    throw new Error(`PNG with ${bytes[24]} bits, colour type ${bytes[25]}, interlacing ${bytes[28]} is not supported`)
  }
  const parts = []
  for (let position = 33; position + 12 <= bytes.length;) {
    const end = position + 8 + bytes.readUInt32BE(position)
    if (bytes.toString('latin1', position + 4, position + 8) === 'IDAT') parts.push(bytes.subarray(position + 8, end))
    position = end + 4
  }
  const stride = width * channels
  const rows = unpackRows(parts, (stride + 1) * height)
  const data = new Uint8Array(stride * height)
  for (let y = 0; y < height; y++) {
    const filter = rows[y * (stride + 1)]
    if (filter > 4) throw new Error(`PNG row filter ${filter} does not exist`)
    const target = y * stride
    const source = target + y + 1
    for (let i = 0; i < stride; i++) {
      const left = i >= channels ? data[target + i - channels] : 0
      const up = y > 0 ? data[target + i - stride] : 0
      const corner = y > 0 && i >= channels ? data[target + i - stride - channels] : 0
      data[target + i] = rows[source + i] + predict(filter, left, up, corner)
    }
  }
  return { width, height, channels, data }
}

function unpackRows(parts, size) {
  let rows
  try {
    rows = inflateSync(Buffer.concat(parts), { maxOutputLength: size })
  } catch (error) {
    throw new Error(`damaged PNG data: ${error.message}`)
  }
  if (rows.length !== size) throw new Error('damaged PNG data: too short')
  return rows
}

function predict(filter, left, up, corner) {
  switch (filter) {
    case 0: return 0
    case 1: return left
    case 2: return up
    case 3: return (left + up) >> 1
    default: {
      const guess = left + up - corner
      const [a, b, c] = [Math.abs(guess - left), Math.abs(guess - up), Math.abs(guess - corner)]
      return a <= b && a <= c ? left : b <= c ? up : corner
    }
  }
}

/** Writes an 8-bit PNG. Every row takes the filter that leaves the smallest values, as the PNG specification suggests. */
export function encodePng({ width, height, channels, data }) {
  const stride = width * channels
  const rows = Buffer.alloc((stride + 1) * height)
  const candidate = Buffer.alloc(stride)
  for (let y = 0; y < height; y++) {
    const start = y * (stride + 1)
    let best = Infinity
    for (let filter = 0; filter < 5; filter++) {
      let sum = 0
      for (let i = 0; i < stride; i++) {
        const at = y * stride + i
        const left = i >= channels ? data[at - channels] : 0
        const up = y > 0 ? data[at - stride] : 0
        const corner = y > 0 && i >= channels ? data[at - stride - channels] : 0
        const value = (data[at] - predict(filter, left, up, corner)) & 255
        candidate[i] = value
        sum += value < 128 ? value : 256 - value
      }
      if (sum < best) {
        best = sum
        rows[start] = filter
        candidate.copy(rows, start + 1)
      }
    }
  }
  const header = Buffer.alloc(13)
  header.writeUInt32BE(width, 0)
  header.writeUInt32BE(height, 4)
  header.set([8, COLOUR_TYPE[channels], 0, 0, 0], 8)
  const packed = deflateSync(rows, { level: 9, memLevel: 9, strategy: constants.Z_RLE })
  return Buffer.concat([PNG, chunk('IHDR', header), chunk('IDAT', packed), chunk('IEND', Buffer.alloc(0))])
}

function chunk(type, content) {
  const out = Buffer.alloc(12 + content.length)
  out.writeUInt32BE(content.length, 0)
  out.write(type, 4, 'latin1')
  content.copy(out, 8)
  out.writeUInt32BE(crc32(out.subarray(4, 8 + content.length)), 8 + content.length)
  return out
}

/**
 * Reduces a PNG so that its longer side has at most `size` pixels, by averaging whole blocks.
 * @param {'color' | 'normal' | 'data'} kind colours are averaged in linear light, normals get unit length again
 */
export function shrinkPng(bytes, size, kind) {
  const source = decodePng(bytes)
  const { channels, data } = source
  const factor = Math.max(1, Math.max(source.width, source.height) / size)
  const [width, height] = [source.width / factor, source.height / factor]
  if (![factor, width, height].every(Number.isInteger)) {
    throw new Error(`${source.width} x ${source.height} cannot be reduced to ${size} by a whole number`)
  }
  const colours = channels - (channels % 2 === 0 ? 1 : 0)
  const kept = colours < channels && opaque(data, channels) ? colours : channels
  const out = new Uint8Array(width * height * kept)
  const sums = new Float64Array(channels)
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      sums.fill(0)
      for (let j = 0; j < factor; j++) {
        for (let i = 0; i < factor; i++) {
          const at = ((y * factor + j) * source.width + x * factor + i) * channels
          for (let c = 0; c < channels; c++) sums[c] += kind === 'color' && c < colours ? TO_LINEAR[data[at + c]] : data[at + c]
        }
      }
      for (let c = 0; c < channels; c++) sums[c] /= factor * factor
      if (kind === 'normal') straighten(sums)
      const at = (y * width + x) * kept
      for (let c = 0; c < kept; c++) out[at + c] = kind === 'color' && c < colours ? toSrgb(sums[c]) : Math.round(sums[c])
    }
  }
  return encodePng({ width, height, channels: kept, data: out })
}

function opaque(data, channels) {
  for (let at = channels - 1; at < data.length; at += channels) if (data[at] !== 255) return false
  return true
}

// Brightness of every 8-bit value in whole steps of 2^-32. Whole numbers keep the sums exact: with fractions the last bit of
// `**`, which differs between versions of Node, would decide between two values that are equally near.
const TO_LINEAR = Float64Array.from({ length: 256 }, (_, value) => {
  const share = value / 255
  return Math.round(2 ** 32 * (share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4))
})

/** The 8-bit value whose brightness lies nearest; the darker one of two. */
function toSrgb(linear) {
  let [low, high] = [0, 255]
  while (high - low > 1) {
    const middle = (low + high) >> 1
    if (TO_LINEAR[middle] <= linear) low = middle
    else high = middle
  }
  return linear - TO_LINEAR[low] <= TO_LINEAR[high] - linear ? low : high
}

function straighten(sums) {
  const [x, y, z] = [sums[0] / 127.5 - 1, sums[1] / 127.5 - 1, sums[2] / 127.5 - 1]
  const length = Math.sqrt(x * x + y * y + z * z) || 1
  sums[0] = 127.5 + 127.5 * x / length
  sums[1] = 127.5 + 127.5 * y / length
  sums[2] = 127.5 + 127.5 * z / length
}
