// With which key an app is signed, read out of the file itself: whoever tries out a phone need not have the tools of Android, nor Java. Between the
// files of an app and the list of them lies a block with its signatures (source.android.com, "APK signature scheme"), and there the certificate.
import { createHash } from 'node:crypto'
import { closeSync, fstatSync, openSync, readSync } from 'node:fs'

/** Versions 3.1, 3 and 2 of the scheme: a phone takes the newest one that it knows. */
const KINDS = [0x1b93ad61, 0xf05368c0, 0x7109871a]
const MAGIC = 'APK Sig Block 42'
const END = 0x06054b50
/** What every zip file ends with, without the comment that may follow. */
const END_BYTES = 22

/** The part at the beginning, which has its length in front of it, and whatever comes after that part. */
function split(bytes) {
  const end = 4 + bytes.readUInt32LE(0)
  if (end > bytes.length) throw new RangeError('it is longer than what it lies in')
  return [bytes.subarray(4, end), bytes.subarray(end)]
}
const first = bytes => split(bytes)[0]

/** Where the list of the files begins, which is where the signatures end. */
function listOf(read, size) {
  const length = Math.min(size, END_BYTES + 0xffff)
  const tail = read(size - length, length)
  for (let at = length - END_BYTES; at >= 0; at--) {
    if (tail.readUInt32LE(at) === END && tail.readUInt16LE(at + 20) === length - at - END_BYTES) return tail.readUInt32LE(at + 16)
  }
  throw new RangeError('this is no zip file')
}

function certificateOf(read, size) {
  const list = listOf(read, size)
  const foot = read(list - 24, 24)
  if (foot.toString('latin1', 8) !== MAGIC) return null
  const found = new Map()
  // The length of the block does not count itself.
  for (let at = list - Number(foot.readBigUInt64LE(0)); at < list - 24;) {
    const head = read(at, 12)
    const length = Number(head.readBigUInt64LE(0))
    found.set(head.readUInt32LE(8), [at + 12, length - 4])
    at += 8 + length
  }
  const kind = KINDS.find(kind => found.has(kind))
  if (!kind) return null
  const signer = first(first(read(...found.get(kind))))
  const [, afterDigests] = split(first(signer))
  return first(first(afterDigests))
}

/**
 * The certificate of the first signer: `sha256`, as `apksigner verify --print-certs` shows it, and whether it belongs to a key that the tools of
 * Android have made for trials. Null if there is none, or none that can be read.
 */
export function signerOf(file) {
  let handle = null
  try {
    handle = openSync(file, 'r')
    // Only what is asked for: an app has more than 100 MB.
    const read = (from, length) => {
      const bytes = Buffer.alloc(length)
      if (from < 0 || readSync(handle, bytes, 0, length, from) !== length) throw new RangeError('the file ends before')
      return bytes
    }
    const certificate = certificateOf(read, fstatSync(handle).size)
    return certificate && { sha256: createHash('sha256').update(certificate).digest('hex'), isForTrials: certificate.includes('Android Debug') }
  } catch {
    return null
  } finally {
    if (handle !== null) closeSync(handle)
  }
}
