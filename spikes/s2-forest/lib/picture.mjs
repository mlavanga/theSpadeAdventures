// Reads screenshots and compares them pixel by pixel.
import { inflateSync } from 'node:zlib'

const SIGNATURE = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10])
/** Channel differences up to this count as equal: rounding, not another picture. */
export const TOLERANCE = 2

/** Decodes a PNG with 8 bits per channel, RGB or RGBA, not interlaced: what Chrome and the engine write. */
export function decodePng(file) {
  if (!file.subarray(0, 8).equals(SIGNATURE)) throw new Error('not a PNG file')
  const data = []
  let header
  for (let at = 8; at < file.length;) {
    const length = file.readUInt32BE(at)
    const type = file.toString('latin1', at + 4, at + 8)
    const body = file.subarray(at + 8, at + 8 + length)
    if (type === 'IHDR') header = body
    if (type === 'IDAT') data.push(body)
    at += length + 12
  }
  const [width, height] = [header.readUInt32BE(0), header.readUInt32BE(4)]
  const [depth, color, , , interlace] = header.subarray(8)
  const channels = { 2: 3, 6: 4 }[color]
  if (depth !== 8 || !channels || interlace) throw new Error(`unsupported PNG: depth ${depth}, colour type ${color}`)

  const rows = inflateSync(Buffer.concat(data))
  const stride = width * channels
  const pixels = Buffer.alloc(stride * height)
  for (let y = 0; y < height; y++) {
    const from = y * (stride + 1)
    const to = y * stride
    const filter = rows[from]
    for (let i = 0; i < stride; i++) {
      const left = i >= channels ? pixels[to + i - channels] : 0
      const up = y > 0 ? pixels[to + i - stride] : 0
      const corner = i >= channels && y > 0 ? pixels[to + i - stride - channels] : 0
      pixels[to + i] = rows[from + 1 + i] + predict(filter, left, up, corner)
    }
  }
  return { width, height, channels, pixels }
}

function predict(filter, left, up, corner) {
  switch (filter) {
    case 0: return 0
    case 1: return left
    case 2: return up
    case 3: return (left + up) >> 1
    default: {
      const [a, b, c] = [Math.abs(up - corner), Math.abs(left - corner), Math.abs(left + up - 2 * corner)]
      return a <= b && a <= c ? left : b <= c ? up : corner
    }
  }
}

/**
 * Compares two pictures of the same size, separately inside and outside of `region` (left, top, width, height).
 * `largest` is the largest difference of a colour channel, `share` the share of pixels beyond the tolerance.
 */
export function compare(a, b, [left, top, width, height]) {
  if (a.width !== b.width || a.height !== b.height) {
    throw new Error(`the pictures differ in size: ${a.width}x${a.height} and ${b.width}x${b.height}`)
  }
  const parts = { inside: { largest: 0, changed: 0, pixels: 0 }, outside: { largest: 0, changed: 0, pixels: 0 } }
  for (let y = 0; y < a.height; y++) {
    for (let x = 0; x < a.width; x++) {
      const isInside = x >= left && x < left + width && y >= top && y < top + height
      const part = isInside ? parts.inside : parts.outside
      const [i, k] = [(y * a.width + x) * a.channels, (y * a.width + x) * b.channels]
      const difference = Math.max(
        Math.abs(a.pixels[i] - b.pixels[k]), Math.abs(a.pixels[i + 1] - b.pixels[k + 1]),
        Math.abs(a.pixels[i + 2] - b.pixels[k + 2]))
      part.largest = Math.max(part.largest, difference)
      part.pixels++
      if (difference > TOLERANCE) part.changed++
    }
  }
  const result = ({ largest, changed, pixels }) => ({ largest, share: pixels ? changed / pixels : 0 })
  return { inside: result(parts.inside), outside: result(parts.outside) }
}
