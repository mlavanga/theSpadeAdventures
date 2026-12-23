import assert from 'node:assert/strict'
import test from 'node:test'
import { decodePng, encodePng, probePicture, shrinkPng } from '../lib/image.mjs'
import { WEBP, ktx2 } from './helpers.mjs'

// 7 x 5 pixels, value (37x + 91y + 53c + 7xy) mod 256, written by ImageMagick (rows without and with "sub" filter) and by
// ffmpeg (every other row filter). They check the reader against programs that are not ours.
const RAW = Buffer.from(Array.from({ length: 5 * 7 * 4 }, (_, i) => {
  const [y, x, c] = [Math.floor(i / 28), Math.floor(i / 4) % 7, i % 4]
  return (37 * x + 91 * y + 53 * c + 7 * x * y) % 256
}))
const FOREIGN = {
  none: 'iVBORw0KGgoAAAANSUhEUgAAAAcAAAAFCAYAAACJmvbYAAAARklEQVQI12NkMM2ar4oDMEZPOPpLBwdg3PZaIdQYB2AUdKveYIUDMOQsvMa99pG4z' +
    'zvliF79lJnnCpbe4t/4TDrgk3rMRAA4ZicrqjzJtgAAAABJRU5ErkJggg==',
  sub: 'iVBORw0KGgoAAAANSUhEUgAAAAcAAAAFCAYAAACJmvbYAAAAMElEQVR42mNkMM2ar4oDMEZPOPpLBwdg3PZaIdQYB2AUdKveYIUDMOYsvMbtiAMAAO6a' +
    'IVzaE6DWAAAAAElFTkSuQmCC',
  up: 'iVBORw0KGgoAAAANSUhEUgAAAAcAAAAFCAYAAACJmvbYAAAAJElEQVR42mNkMM2ar4oDMEUDQRIQZAJBARCUA0EdELQCAY0kAVrfNcBJ5OQHAAAAAElF' +
    'TkSuQmCC',
  average: 'iVBORw0KGgoAAAANSUhEUgAAAAcAAAAFCAYAAACJmvbYAAAAc0lEQVR42mNkMM2ar4oDMEeXTVjtDgTe3t6n/fzO+QVduhR09Wpo6M3IyEjmzsX7bgDF' +
    'vYHifpeCgoJCgQAofjMm5k4M87aL2W1Acb8giMRVoHgkUDzmQUJCAnNK3czNQPFLQPFQoHgkUDwGKP4gOflxMgBUfDmwQ6R9jgAAAABJRU5ErkJggg==',
  paeth: 'iVBORw0KGgoAAAANSUhEUgAAAAcAAAAFCAYAAACJmvbYAAAAU0lEQVR42nXJIQ6AMBBEUUi4Cm7dBDNuzoGrK2pdXd2eg6tCtklRPDOZ/HU5rnv/sZ0v+' +
    '/iYbhZmGQEUoAIONEyRkYWsnBrZySAzaqiSS03q48cD/vEjQINiBCMAAAAASUVORK5CYII=',
}
const JPEG = Buffer.from(
  '/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDABALDA4MChAODQ4SERATGCgaGBYWGDEjJR0oOjM9PDkzODdASFxOQERXRTc4UG1RV19iZ2hnPk1xeXBkeFxl' +
  'Z2P/2wBDARESEhgVGC8aGi9jQjhCY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2P/wAARCAAFAAcDASIAAhEB' +
  'AxEB/8QAFQABAQAAAAAAAAAAAAAAAAAAAAL/xAAbEAACAwEBAQAAAAAAAAAAAAABAgADESExUf/EABUBAQEAAAAAAAAAAAAAAAAAAAIF/8QAGhEAAgID' +
  'AAAAAAAAAAAAAAAAAQIAAwVBwf/aAAwDAQACEQMRAD8ApkCV3V5grVSVXikHMAXzn06YiIA7Svj6Ueolhvgn/9k=', 'base64')

test('recognises formats by content and reads their size', () => {
  assert.deepEqual(probePicture(Buffer.from(FOREIGN.up, 'base64')), { format: 'png', width: 7, height: 5 })
  assert.deepEqual(probePicture(JPEG), { format: 'jpeg', width: 7, height: 5 })
  assert.deepEqual(probePicture(ktx2(43, 2)), { format: 'ktx2', width: 1024, height: 512 })
  // Basis Universal inside KTX2: the engine is built without a transcoder.
  assert.equal(probePicture(ktx2(0, 1)).format, 'ktx2-basis')
  assert.equal(probePicture(ktx2(0, 0)).format, 'ktx2-basis')
  for (const [kind, file] of Object.entries(WEBP)) {
    assert.deepEqual(probePicture(file), { format: 'webp', width: 300, height: 5 }, kind)
  }
  // The two highest bits of both numbers in a lossy picture ask for a larger display; they do not belong to its size.
  const enlarged = Buffer.from(WEBP.lossy)
  enlarged[27] |= 0x40
  enlarged[29] |= 0x80
  assert.deepEqual(probePicture(enlarged), { format: 'webp', width: 300, height: 5 })
  assert.equal(probePicture(Buffer.from('BM not a picture we know')).format, 'unknown')
  assert.equal(probePicture(Buffer.alloc(0)).format, 'unknown')
})

test('knows a damaged WebP picture, but not its size', () => {
  const noSize = { format: 'webp', width: null, height: null }
  for (const [kind, end] of [['lossy', 30], ['lossless', 25], ['extended', 30]]) {
    for (let length = 12; length < end; length++) {
      assert.deepEqual(probePicture(WEBP[kind].subarray(0, length)), noSize, `${kind} ${length}`)
    }
  }
  assert.deepEqual(probePicture(Buffer.concat([WEBP.lossy.subarray(0, 20), Buffer.alloc(20)])), noSize)
})

test('reads PNG files of other programs with every row filter', () => {
  for (const [filter, file] of Object.entries(FOREIGN)) {
    const picture = decodePng(Buffer.from(file, 'base64'))
    assert.deepEqual([picture.width, picture.height, picture.channels], [7, 5, 4], filter)
    assert.ok(RAW.equals(Buffer.from(picture.data)), filter)
  }
})

test('refuses damaged and unsupported PNG files', () => {
  const file = Buffer.from(FOREIGN.up, 'base64')
  assert.throws(() => decodePng(file.subarray(0, 60)), /PNG/)
  const deep = Buffer.from(file)
  deep[24] = 16
  assert.throws(() => decodePng(deep), /not supported/)
  const huge = Buffer.from(file)
  huge.writeUInt32BE(1 << 30, 16)
  assert.throws(() => decodePng(huge), /PNG/)
})

test('writes PNG files that read back unchanged', () => {
  for (const channels of [1, 2, 3, 4]) {
    const picture = { width: 7, height: 5, channels, data: Uint8Array.from(RAW.subarray(0, 35 * channels)) }
    const again = decodePng(encodePng(picture))
    assert.deepEqual([again.width, again.height, again.channels], [7, 5, channels])
    assert.deepEqual([...again.data], [...picture.data])
  }
})

const flat = (width, height, pixels) => encodePng({ width, height, channels: pixels[0].length, data: Uint8Array.from(pixels.flat()) })

test('shrinks data by plain averages', () => {
  const small = decodePng(shrinkPng(flat(4, 2, [[0], [10], [100], [100], [20], [30], [100], [104]]), 2, 'data'))
  assert.deepEqual([small.width, small.height, [...small.data]], [2, 1, [15, 101]])
})

test('shrinks colours in linear light', () => {
  // Half black and half white is as bright as sRGB 188, not 128.
  const small = decodePng(shrinkPng(flat(2, 2, [[0, 0, 0], [255, 255, 255], [255, 255, 255], [0, 0, 0]]), 1, 'color'))
  assert.deepEqual([...small.data], [188, 188, 188])
  const same = decodePng(shrinkPng(flat(2, 2, Array(4).fill([12, 130, 201])), 1, 'color'))
  assert.deepEqual([...same.data], [12, 130, 201])
})

test('gives the same pixels with every version of Node', () => {
  // Halfway between two neighbours nothing but rounding noise could decide, and that noise differs between versions. The rule
  // is: take the darker one.
  const row = Array.from({ length: 255 }, (_, value) => [[value], [value + 1]]).flat()
  const small = decodePng(shrinkPng(flat(510, 2, [...row, ...row]), 255, 'color'))
  assert.deepEqual([...small.data], Array.from({ length: 255 }, (_, value) => value))
})

test('shrinks normals to unit length', () => {
  // Two slopes that lean 45 degrees to opposite sides average to a flat surface.
  const lean = Math.round(127.5 + 127.5 * Math.SQRT1_2)
  const [right, left] = [[lean, 128, lean], [255 - lean, 128, lean]]
  const small = decodePng(shrinkPng(flat(2, 2, [right, left, left, right]), 1, 'normal'))
  assert.deepEqual([...small.data], [128, 128, 255])
})

test('drops an alpha channel that says nothing and keeps one that does', () => {
  assert.equal(decodePng(shrinkPng(flat(2, 2, Array(4).fill([1, 2, 3, 255])), 1, 'color')).channels, 3)
  assert.equal(decodePng(shrinkPng(flat(2, 2, Array(4).fill([1, 2, 3, 100])), 1, 'color')).channels, 4)
})

test('leaves small pictures at their size and refuses uneven factors', () => {
  const picture = decodePng(shrinkPng(flat(2, 2, [[1], [2], [3], [4]]), 1024, 'data'))
  assert.deepEqual([picture.width, [...picture.data]], [2, [1, 2, 3, 4]])
  assert.throws(() => shrinkPng(flat(3, 3, Array(9).fill([1])), 2, 'data'), /whole number/)
})
