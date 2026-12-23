// Reads the 8-bit PNG files that browsers and the engine write, and compares two pictures of the same size.
import { inflateSync } from 'node:zlib'

const SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])
const CHANNELS = { 2: 3, 6: 4 }
/** Steps of 255 that still count as the same colour: dithering and rounding stay below, an effect does not. */
const VISIBLE = 8

/** @returns {{ width: number, height: number, data: Uint8Array }} rows of red, green, blue and alpha */
export function decodePng(file) {
  if (!file.subarray(0, 8).equals(SIGNATURE)) throw new Error('not a PNG file')
  const parts = []
  let header
  for (let at = 8; at < file.length;) {
    const length = file.readUInt32BE(at)
    const type = file.toString('latin1', at + 4, at + 8)
    const body = file.subarray(at + 8, at + 8 + length)
    if (type === 'IHDR') header = body
    if (type === 'IDAT') parts.push(body)
    at += length + 12
  }
  const [width, height, depth, colour, interlaced] = [header.readUInt32BE(0), header.readUInt32BE(4), header[8], header[9], header[12]]
  const channels = CHANNELS[colour]
  if (!channels || depth !== 8 || interlaced) throw new Error(`unsupported PNG: ${depth} bits, colour type ${colour}, interlace ${interlaced}`)

  const packed = inflateSync(Buffer.concat(parts))
  const stride = width * channels
  const data = new Uint8Array(width * height * 4).fill(255)
  let above = new Uint8Array(stride)
  for (let y = 0; y < height; y += 1) {
    const filter = packed[y * (stride + 1)]
    const row = Uint8Array.from(packed.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)))
    unfilter(filter, row, above, channels)
    for (let x = 0; x < width; x += 1) {
      for (let c = 0; c < channels; c += 1) data[(y * width + x) * 4 + c] = row[x * channels + c]
    }
    above = row
  }
  return { width, height, data }
}

function unfilter(filter, row, above, channels) {
  for (let i = 0; i < row.length; i += 1) {
    const left = i < channels ? 0 : row[i - channels]
    const up = above[i]
    const corner = i < channels ? 0 : above[i - channels]
    if (filter === 1) row[i] += left
    else if (filter === 2) row[i] += up
    else if (filter === 3) row[i] += (left + up) >> 1
    else if (filter === 4) {
      const guess = left + up - corner
      const [a, b, c] = [Math.abs(guess - left), Math.abs(guess - up), Math.abs(guess - corner)]
      row[i] += a <= b && a <= c ? left : b <= c ? up : corner
    }
  }
}

/** The top left corner of a picture, which is where the page puts its stage. */
export function crop(image, { width, height }) {
  if (image.width < width || image.height < height) throw new Error(`${image.width}x${image.height} is smaller than ${width}x${height}`)
  const data = new Uint8Array(width * height * 4)
  for (let y = 0; y < height; y += 1) data.set(image.data.subarray(y * image.width * 4, (y * image.width + width) * 4), y * width * 4)
  return { width, height, data }
}

/** Share of the pixels that visibly changed, mean and largest difference of a colour channel (0 to 255). */
export function compare(a, b) {
  if (a.width !== b.width || a.height !== b.height) {
    throw new Error(`pictures of different size: ${a.width}x${a.height} and ${b.width}x${b.height}`)
  }
  let [changed, sum, max] = [0, 0, 0]
  for (let at = 0; at < a.data.length; at += 4) {
    let largest = 0
    for (let c = 0; c < 3; c += 1) {
      const difference = Math.abs(a.data[at + c] - b.data[at + c])
      sum += difference
      largest = Math.max(largest, difference)
    }
    if (largest > VISIBLE) changed += 1
    max = Math.max(max, largest)
  }
  const pixels = a.width * a.height
  return { changed: changed / pixels, mean: sum / (pixels * 3), max }
}

/** False for a picture that is one plain colour, perhaps with some text on it. */
export function looksDrawn({ data }) {
  const colours = new Map()
  for (let at = 0; at < data.length; at += 4) {
    const colour = (data[at] << 16) | (data[at + 1] << 8) | data[at + 2]
    colours.set(colour, (colours.get(colour) ?? 0) + 1)
  }
  return colours.size >= 16 && Math.max(...colours.values()) < 0.9 * (data.length / 4)
}
