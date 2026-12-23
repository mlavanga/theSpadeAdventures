import assert from 'node:assert/strict'
import { test } from 'node:test'
import { crc32, deflateSync } from 'node:zlib'
import { compare, crop, decodePng, looksDrawn } from '../tools/png.mjs'

function chunk(type, body) {
  const head = Buffer.alloc(8)
  head.writeUInt32BE(body.length)
  head.write(type, 4, 'latin1')
  const sum = Buffer.alloc(4)
  sum.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), body])))
  return Buffer.concat([head, body, sum])
}

/** Writes an 8-bit PNG; every row uses the next of the five filters, so all of them are read back. */
function encode({ width, height, channels, pixel }) {
  const stride = width * channels
  const plain = Buffer.alloc(stride * height)
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) pixel(x, y).slice(0, channels).forEach((value, c) => (plain[y * stride + x * channels + c] = value))
  }
  const at = (row, i) => (row < 0 || i < 0 ? 0 : plain[row * stride + i])
  const rows = []
  for (let y = 0; y < height; y += 1) {
    const filter = y % 5
    const row = Buffer.alloc(stride + 1)
    row[0] = filter
    for (let i = 0; i < stride; i += 1) {
      const left = i < channels ? 0 : at(y, i - channels)
      const up = at(y - 1, i)
      const corner = i < channels ? 0 : at(y - 1, i - channels)
      const guess = left + up - corner
      const [a, b, c] = [left, up, corner].map(value => Math.abs(guess - value))
      const paeth = a <= b && a <= c ? left : b <= c ? up : corner
      row[i + 1] = plain[y * stride + i] - [0, left, up, (left + up) >> 1, paeth][filter]
    }
    rows.push(row)
  }
  const header = Buffer.alloc(13)
  header.writeUInt32BE(width, 0)
  header.writeUInt32BE(height, 4)
  header[8] = 8
  header[9] = channels === 4 ? 6 : 2
  const data = deflateSync(Buffer.concat(rows))
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', header), chunk('IDAT', data.subarray(0, 7)), chunk('IDAT', data.subarray(7)), chunk('IEND', Buffer.alloc(0)),
  ])
}

const pattern = (x, y) => [(x * 37 + y * 11) & 255, (x * 5 + y * 71) & 255, (x * y) & 255, 255]

test('pictures with and without transparency are read back exactly', () => {
  for (const channels of [3, 4]) {
    const image = decodePng(encode({ width: 23, height: 12, channels, pixel: pattern }))
    assert.deepEqual([image.width, image.height], [23, 12])
    for (let y = 0; y < 12; y += 1) {
      for (let x = 0; x < 23; x += 1) {
        assert.deepEqual([...image.data.subarray((y * 23 + x) * 4, (y * 23 + x) * 4 + 4)], pattern(x, y), `${channels} channels, ${x},${y}`)
      }
    }
  }
})

test('anything that is not such a picture is refused', () => {
  assert.throws(() => decodePng(Buffer.from('not a picture at all, just text')), /not a PNG/)
  const palette = encode({ width: 2, height: 2, channels: 3, pixel: pattern })
  palette[25] = 3
  assert.throws(() => decodePng(palette), /colour type 3/)
})

const flat = colour => decodePng(encode({ width: 40, height: 20, channels: 3, pixel: () => colour }))

test('the difference counts the pixels that visibly changed', () => {
  const plain = flat([100, 100, 100])
  assert.deepEqual(compare(plain, plain), { changed: 0, mean: 0, max: 0 })
  assert.equal(compare(plain, flat([102, 100, 100])).changed, 0, 'two steps of 255 are not visible')
  const quarter = decodePng(encode({ width: 40, height: 20, channels: 3, pixel: x => (x < 10 ? [160, 100, 100] : [100, 100, 100]) }))
  const difference = compare(plain, quarter)
  assert.equal(difference.changed, 0.25)
  assert.equal(difference.max, 60)
  assert.equal(difference.mean, 5)
  assert.throws(() => compare(plain, decodePng(encode({ width: 4, height: 4, channels: 3, pixel: pattern }))), /size/)
})

test('a picture is cut to its top left corner', () => {
  const image = decodePng(encode({ width: 23, height: 12, channels: 4, pixel: pattern }))
  const part = crop(image, { width: 5, height: 3 })
  assert.deepEqual(part, decodePng(encode({ width: 5, height: 3, channels: 4, pixel: pattern })))
  assert.throws(() => crop(image, { width: 24, height: 3 }), /23x12 is smaller than 24x3/)
})

test('an empty canvas does not look drawn', () => {
  assert.equal(looksDrawn(flat([12, 23, 16])), false)
  assert.equal(looksDrawn(decodePng(encode({ width: 64, height: 64, channels: 4, pixel: pattern }))), true)
  const text = decodePng(encode({ width: 64, height: 64, channels: 4, pixel: (x, y) => (y === 3 && x < 20 ? [x * 9, 200, 200, 255] : [12, 23, 16, 255]) }))
  assert.equal(looksDrawn(text), false, 'one line of text on an empty page is not a scene')
})
