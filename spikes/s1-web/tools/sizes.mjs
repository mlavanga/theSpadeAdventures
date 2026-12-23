// Download sizes of a bundle and the budget they are held against. Pure apart from the time that the compression takes.
import { promisify } from 'node:util'
import { brotliCompress, constants, gzip } from 'node:zlib'

/** Plan section 6.9: each WebAssembly bundle has at most 15 MB compressed. */
export const BUDGET_BYTES = 15_000_000

const [pressGzip, pressBrotli] = [promisify(gzip), promisify(brotliCompress)]

/** Sums over the files of a bundle, each packed on its own at the highest level, as the server will send them. */
export async function packedSizes(files) {
  const packed = await Promise.all(files.map(async file => {
    const [small, smaller] = await Promise.all([
      pressGzip(file, { level: 9 }),
      pressBrotli(file, {
        params: {
          [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_LGWIN]: 24,
          [constants.BROTLI_PARAM_SIZE_HINT]: file.length,
        },
      }),
    ])
    return { plain: file.length, gzip: small.length, brotli: smaller.length }
  }))
  const total = kind => packed.reduce((sum, file) => sum + file[kind], 0)
  return { plain: total('plain'), gzip: total('gzip'), brotli: total('brotli') }
}

export const againstBudget = bytes => ({ share: bytes / BUDGET_BYTES, within: bytes <= BUDGET_BYTES })

export function median(values) {
  const sorted = [...values].sort((a, b) => a - b)
  const middle = Math.floor(sorted.length / 2)
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2
}
