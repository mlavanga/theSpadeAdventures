// Writes pictures as JPEG, about a sixth of the same PNG. The bytes have to match a pinned SHA-256 with every build of Node, so
// all sums are whole numbers.

const ZIGZAG = [
  0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
  35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
]
// Tables of the JPEG standard, annex K.
const LUMA = [
  16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62,
  18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
]
const CHROMA = [
  17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99, 99, 99, 99,
  ...Array(32).fill(99),
]
const DC = [[0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0], [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0]]
const DC_VALUES = '000102030405060708090a0b'
const AC = [
  [[0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125],
    '01020300041105122131410613516107227114328191a1082342b1c11552d1f02433627282090a161718191a25262728292a3435363738393a43444546474849'
    + '4a535455565758595a636465666768696a737475767778797a838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5'
    + 'c6c7c8c9cad2d3d4d5d6d7d8d9dae1e2e3e4e5e6e7e8e9eaf1f2f3f4f5f6f7f8f9fa'],
  [[0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 119],
    '0001020311040521310612415107617113223281081442 91a1b1c109233352f0156272d10a162434e125f11718191a262728292a35363738393a434445464748'
      .replace(' ', '')
    + '494a535455565758595a636465666768696a737475767778797a82838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3'
    + 'c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae2e3e4e5e6e7e8e9eaf2f3f4f5f6f7f8f9fa'],
]
const FINE = 2 ** 13
const COSINES = Array.from({ length: 8 }, (_, k) => Array.from({ length: 8 }, (_, n) =>
  Math.round(FINE * (k === 0 ? Math.SQRT1_2 : 1) * Math.cos((2 * n + 1) * k * Math.PI / 16))))

function codes([lengths, values]) {
  const table = []
  const bytes = Buffer.from(values, 'hex')
  let code = 0
  let next = 0
  lengths.forEach((count, index) => {
    for (let i = 0; i < count; i++) table[bytes[next++]] = [code++, index + 1]
    code <<= 1
  })
  return table
}
const TABLES = [0, 1].map(kind => ({ dc: codes([DC[kind], DC_VALUES]), ac: codes(AC[kind]) }))

/**
 * @param {{width: number, height: number, data: Uint8Array}} picture red, green and blue, 8 bits each; both sides whole blocks of 8
 * @param {number} quality from 1 to 100
 */
export function encodeJpeg({ width, height, data }, quality) {
  if (width % 8 || height % 8 || data.length !== width * height * 3) throw new Error('the picture does not consist of blocks of 8')
  const scale = quality < 50 ? Math.floor(5000 / quality) : 200 - 2 * quality
  const steps = [LUMA, CHROMA].map(table => table.map(step => Math.min(255, Math.max(1, Math.floor((step * scale + 50) / 100)))))
  const out = new Bits()
  const before = [0, 0, 0]
  const planes = toPlanes(data)
  const block = new Float64Array(64)
  for (let y = 0; y < height; y += 8) {
    for (let x = 0; x < width; x += 8) {
      planes.forEach((plane, index) => {
        for (let i = 0; i < 64; i++) block[i] = plane[(y + (i >> 3)) * width + x + (i & 7)]
        before[index] = writeBlock(out, transform(block, steps[index && 1]), before[index], TABLES[index && 1])
      })
    }
  }
  const tables = [0, 1].flatMap(kind => [
    [kind, ...DC[kind], ...Buffer.from(DC_VALUES, 'hex')], [16 + kind, ...AC[kind][0], ...Buffer.from(AC[kind][1], 'hex')],
  ])
  return Buffer.concat([
    Buffer.from([0xff, 0xd8]),
    segment(0xe0, [...Buffer.from('JFIF\0'), 1, 1, 0, 0, 1, 0, 1, 0, 0]),
    ...steps.map((table, kind) => segment(0xdb, [kind, ...ZIGZAG.map(at => table[at])])),
    segment(0xc0, [8, height >> 8, height & 255, width >> 8, width & 255, 3, 1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1]),
    ...tables.map(table => segment(0xc4, table)),
    segment(0xda, [3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]),
    out.finish(),
    Buffer.from([0xff, 0xd9]),
  ])
}

function segment(marker, content) {
  return Buffer.from([0xff, marker, (content.length + 2) >> 8, (content.length + 2) & 255, ...content])
}

/** Brightness and the two colour differences, in 65536ths. */
function toPlanes(data) {
  const planes = [0, 1, 2].map(() => new Float64Array(data.length / 3))
  for (let i = 0; i < data.length; i += 3) {
    const [r, g, b] = [data[i], data[i + 1], data[i + 2]]
    planes[0][i / 3] = 19595 * r + 38470 * g + 7471 * b - 128 * 65536
    planes[1][i / 3] = -11056 * r - 21712 * g + 32768 * b
    planes[2][i / 3] = 32768 * r - 27440 * g - 5328 * b
  }
  return planes
}

const half = new Float64Array(64)
const result = new Int32Array(64)

function transform(block, steps) {
  for (let y = 0; y < 8; y++) {
    for (let k = 0; k < 8; k++) {
      let sum = 0
      for (let n = 0; n < 8; n++) sum += COSINES[k][n] * block[y * 8 + n]
      half[y * 8 + k] = sum
    }
  }
  for (let k = 0; k < 8; k++) {
    for (let x = 0; x < 8; x++) {
      let sum = 0
      for (let n = 0; n < 8; n++) sum += COSINES[k][n] * half[n * 8 + x]
      result[k * 8 + x] = Math.round(sum / (4 * FINE * FINE * 65536 * steps[k * 8 + x]))
    }
  }
  return result
}

function writeBlock(out, values, before, { dc, ac }) {
  writeValue(out, values[0] - before, 0, dc)
  let zeros = 0
  let last = 63
  while (last > 0 && values[ZIGZAG[last]] === 0) last--
  for (let i = 1; i <= last; i++) {
    const value = values[ZIGZAG[i]]
    if (value === 0) {
      zeros++
      continue
    }
    for (; zeros > 15; zeros -= 16) out.write(...ac[0xf0])
    writeValue(out, value, zeros << 4, ac)
    zeros = 0
  }
  if (last < 63) out.write(...ac[0])
  return values[0]
}

function writeValue(out, value, run, table) {
  const size = 32 - Math.clz32(Math.abs(value))
  out.write(...table[run | size])
  if (size > 0) out.write(value < 0 ? value + (1 << size) - 1 : value, size)
}

class Bits {
  #bytes = Buffer.alloc(1 << 20)
  #length = 0
  #waiting = 0
  #count = 0

  write(value, size) {
    this.#waiting = (this.#waiting << size) | value
    this.#count += size
    while (this.#count >= 8) {
      this.#count -= 8
      this.#push(this.#waiting >> this.#count & 255)
      this.#waiting &= (1 << this.#count) - 1
    }
  }

  #push(byte) {
    if (this.#length + 2 > this.#bytes.length) this.#bytes = Buffer.concat([this.#bytes, Buffer.alloc(this.#bytes.length)])
    this.#bytes[this.#length++] = byte
    if (byte === 0xff) this.#bytes[this.#length++] = 0
  }

  finish() {
    if (this.#count > 0) this.write((1 << (8 - this.#count)) - 1, 8 - this.#count)
    return this.#bytes.subarray(0, this.#length)
  }
}
