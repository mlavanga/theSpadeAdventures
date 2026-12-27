// Writes a picture as a PNG file. It needs nothing that has to be installed.
import { crc32, deflateSync } from 'node:zlib'

/** `pixels` has red, green, blue and opacity of every pixel, from the top row to the lowest. The opacity is left out. */
export function toPng(width, height, pixels) {
  // Every row begins with the number of its filter: none.
  const rows = Buffer.alloc((width * 3 + 1) * height)
  for (let y = 0, to = 0, from = 0; y < height; y++) {
    to++
    for (let x = 0; x < width; x++, from += 4) {
      rows[to++] = pixels[from]
      rows[to++] = pixels[from + 1]
      rows[to++] = pixels[from + 2]
    }
  }
  const chunk = (name, data) => {
    const body = Buffer.concat([Buffer.from(name, 'latin1'), data])
    const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)]
    length.writeUInt32BE(data.length)
    sum.writeUInt32BE(crc32(body))
    return Buffer.concat([length, body, sum])
  }
  const head = Buffer.alloc(13)
  head.writeUInt32BE(width, 0)
  head.writeUInt32BE(height, 4)
  // Eight bits for each of three colours
  head.set([8, 2, 0, 0, 0], 8)
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])
  return Buffer.concat([signature, chunk('IHDR', head), chunk('IDAT', deflateSync(rows, { level: 3 })), chunk('IEND', Buffer.alloc(0))])
}
