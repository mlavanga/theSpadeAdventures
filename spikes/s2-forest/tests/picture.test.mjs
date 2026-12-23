import assert from 'node:assert/strict'
import { test } from 'node:test'
import { deflateSync } from 'node:zlib'
import { compare, decodePng } from '../lib/picture.mjs'

const noise = (width, height, channels) =>
  Uint8Array.from({ length: width * height * channels }, (_, i) => (i * 2_654_435_761 >>> 13) & 255)

/** Encodes with another row filter in every row, so that the decoder meets all five. */
function encodePng(width, height, channels, pixels) {
  const stride = width * channels
  const rows = Buffer.alloc((stride + 1) * height)
  for (let y = 0; y < height; y++) {
    const filter = y % 5
    rows[y * (stride + 1)] = filter
    for (let i = 0; i < stride; i++) {
      const left = i >= channels ? pixels[y * stride + i - channels] : 0
      const up = y > 0 ? pixels[(y - 1) * stride + i] : 0
      const corner = i >= channels && y > 0 ? pixels[(y - 1) * stride + i - channels] : 0
      const [a, b, c] = [left, up, corner].map(value => Math.abs(left + up - corner - value))
      const paeth = a <= b && a <= c ? left : b <= c ? up : corner
      const guess = [0, left, up, (left + up) >> 1, paeth][filter]
      rows[y * (stride + 1) + 1 + i] = pixels[y * stride + i] - guess
    }
  }
  const chunk = (type, data) => {
    const head = Buffer.alloc(8)
    head.writeUInt32BE(data.length)
    head.write(type, 4, 'latin1')
    return Buffer.concat([head, data, Buffer.alloc(4)])
  }
  const header = Buffer.alloc(13)
  header.writeUInt32BE(width)
  header.writeUInt32BE(height, 4)
  header.set([8, channels === 4 ? 6 : 2], 8)
  const data = deflateSync(rows)
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', header), chunk('IDAT', data.subarray(0, 40)),
    chunk('IDAT', data.subarray(40)), chunk('IEND', Buffer.alloc(0)),
  ])
}

test('pictures with and without alpha come back unchanged', () => {
  for (const channels of [3, 4]) {
    const pixels = noise(23, 17, channels)
    const picture = decodePng(encodePng(23, 17, channels, pixels))
    assert.deepEqual([picture.width, picture.height, picture.channels], [23, 17, channels])
    assert.deepEqual(Uint8Array.from(picture.pixels), pixels)
  }
})

test('unsupported files are refused', () => {
  assert.throws(() => decodePng(Buffer.from('GIF89a')), /PNG/)
})

test('a difference is found where it is, inside or outside the region', () => {
  const picture = (channels, change) => {
    const pixels = new Uint8Array(20 * 10 * channels).fill(100)
    if (change) pixels[(change.y * 20 + change.x) * channels + 1] += change.by
    return { width: 20, height: 10, channels, pixels }
  }
  const region = [2, 3, 5, 4]
  const plain = picture(4)
  assert.deepEqual(compare(plain, picture(3), region), { inside: { largest: 0, share: 0 }, outside: { largest: 0, share: 0 } })
  const inside = compare(plain, picture(3, { x: 6, y: 6, by: 30 }), region)
  assert.deepEqual([inside.inside.largest, inside.outside.largest], [30, 0])
  assert.equal(inside.inside.share, 1 / 20)
  const outside = compare(plain, picture(4, { x: 7, y: 6, by: 2 }), region)
  assert.deepEqual([outside.inside.largest, outside.outside.largest, outside.outside.share], [0, 2, 0])
  assert.throws(() => compare(plain, { ...plain, width: 10 }, region), /size/)
})
