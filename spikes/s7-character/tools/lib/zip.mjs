// Reads ZIP archives made by strangers. One unsafe entry refuses the whole archive, even if nobody asked for that entry:
// absolute paths, `..`, links, special files, colliding names, overlapping data. Nothing is ever executed.
import { lstatSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { crc32, inflateRawSync } from 'node:zlib'

export class ArchiveError extends Error {}

const LOCAL_RECORD = 0x04034b50
const DIRECTORY_RECORD = 0x02014b50
const END_RECORD = 0x06054b50
const REPARSE_POINT = 0x400
const TYPE_MASK = 0o170000
const TYPE_LINK = 0o120000
const PLAIN_TYPES = [0, 0o040000, 0o100000]

/** True for a relative path that stays below its folder on every operating system. */
export function isPlainPath(path) {
  return !/[\\:\x00-\x1f\x7f]/.test(path) && path.split('/').every(part => part !== '' && !/[. ]$/.test(part))
}

/**
 * Checks the whole archive and returns its entries and a reader.
 * @param {Buffer} bytes the archive
 * @returns {{entries: {name: string, size: number, isFolder: boolean}[], read: (name: string) => Buffer}}
 */
export function openArchive(bytes, { maxEntryBytes = 512 * 1024 * 1024 } = {}) {
  const entries = readDirectory(bytes)
  refuseCollisions(entries)
  refuseOverlaps(entries)
  for (const entry of entries) {
    if (entry.size > maxEntryBytes) throw new ArchiveError(`${entry.name} is larger than ${maxEntryBytes} bytes`)
  }
  const byName = new Map(entries.map(entry => [entry.name, entry]))
  return {
    entries,
    read(name) {
      const entry = byName.get(name)
      if (!entry) throw new ArchiveError(`the archive has no entry ${name}`)
      if (entry.isFolder) throw new ArchiveError(`${name} is a folder`)
      return unpack(bytes, entry)
    },
  }
}

/** Writes the listed entries, and only those, into a folder that must not exist yet or must be empty. */
export function extractEntries(archive, names, folder) {
  const contents = names.map(name => [name, archive.read(name)])
  const existing = lstatSync(folder, { throwIfNoEntry: false })
  if (existing && (!existing.isDirectory() || readdirSync(folder).length > 0)) {
    throw new ArchiveError(`${folder} is not empty`)
  }
  for (const [name, content] of contents) {
    const file = join(folder, ...name.split('/'))
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, content, { flag: 'wx' })
  }
}

function readDirectory(bytes) {
  const end = findEnd(bytes)
  if (bytes.readUInt16LE(end + 4) !== 0 || bytes.readUInt16LE(end + 6) !== 0) {
    throw new ArchiveError('split archives are not supported')
  }
  const count = bytes.readUInt16LE(end + 10)
  const start = bytes.readUInt32LE(end + 16)
  if (count === 0xffff || start === 0xffffffff) throw new ArchiveError('ZIP64 archives are not supported')
  if (start + bytes.readUInt32LE(end + 12) !== end) throw new ArchiveError('damaged archive: the directory does not fit')
  const entries = []
  let position = start
  while (position < end) {
    if (position + 46 > end || bytes.readUInt32LE(position) !== DIRECTORY_RECORD) {
      throw new ArchiveError('damaged archive: bad directory record')
    }
    const nameEnd = position + 46 + bytes.readUInt16LE(position + 28)
    const extraEnd = nameEnd + bytes.readUInt16LE(position + 30)
    const next = extraEnd + bytes.readUInt16LE(position + 32)
    if (next > end) throw new ArchiveError('damaged archive: bad directory record')
    entries.push(readEntry(bytes, position, bytes.subarray(position + 46, nameEnd), bytes.subarray(nameEnd, extraEnd), start))
    position = next
  }
  if (entries.length !== count) throw new ArchiveError('damaged archive: the entry count is wrong')
  return entries
}

function findEnd(bytes) {
  for (let position = bytes.length - 22; position >= Math.max(0, bytes.length - 22 - 0xffff); position--) {
    const fits = bytes.readUInt32LE(position) === END_RECORD
      && position + 22 + bytes.readUInt16LE(position + 20) === bytes.length
    if (fits) return position
  }
  throw new ArchiveError('not a ZIP archive, or it is cut short')
}

function readEntry(bytes, record, rawName, extra, directoryStart) {
  const flags = bytes.readUInt16LE(record + 8)
  const packedSize = bytes.readUInt32LE(record + 20)
  const size = bytes.readUInt32LE(record + 24)
  const external = bytes.readUInt32LE(record + 38)
  const offset = bytes.readUInt32LE(record + 42)
  const name = rawName.toString(flags & 0x800 ? 'utf8' : 'latin1')
  const isFolder = name.endsWith('/')
  if (!isPlainPath(isFolder ? name.slice(0, -1) : name)) throw new ArchiveError(`unsafe path ${JSON.stringify(name)}`)
  const type = (external >>> 16) & TYPE_MASK
  if (type === TYPE_LINK || external & REPARSE_POINT || namesLink(extra)) throw new ArchiveError(`${name} is a link`)
  if (!PLAIN_TYPES.includes(type)) throw new ArchiveError(`${name} is a special file`)
  if (flags & 1) throw new ArchiveError(`${name} is encrypted`)
  if ([packedSize, size, offset].includes(0xffffffff)) throw new ArchiveError('ZIP64 archives are not supported')

  if (offset + 30 > directoryStart || bytes.readUInt32LE(offset) !== LOCAL_RECORD) {
    throw new ArchiveError(`damaged archive: ${name} has no data record`)
  }
  const localNameEnd = offset + 30 + bytes.readUInt16LE(offset + 26)
  const dataStart = localNameEnd + bytes.readUInt16LE(offset + 28)
  if (!bytes.subarray(offset + 30, localNameEnd).equals(rawName)) {
    throw new ArchiveError(`the two directories of the archive disagree about ${name}`)
  }
  if (namesLink(bytes.subarray(localNameEnd, dataStart))) throw new ArchiveError(`${name} is a link`)
  if (dataStart + packedSize > directoryStart) throw new ArchiveError(`damaged archive: ${name} is cut short`)
  return {
    name, size, isFolder, packedSize, offset, dataStart,
    method: bytes.readUInt16LE(record + 10), checksum: bytes.readUInt32LE(record + 16),
  }
}

/** Two old Unix extra fields can carry the target of a link next to an entry that looks like a normal file. */
function namesLink(extra) {
  for (let position = 0; position + 4 <= extra.length;) {
    const id = extra.readUInt16LE(position)
    const size = extra.readUInt16LE(position + 2)
    if (position + 4 + size > extra.length) throw new ArchiveError('damaged archive: an extra field is cut short')
    if (id === 0x000d && size > 12) return true
    if (id === 0x756e && (size > 14 || (size >= 6 && (extra.readUInt16LE(position + 8) & TYPE_MASK) === TYPE_LINK))) return true
    position += 4 + size
  }
  return false
}

function refuseCollisions(entries) {
  const seen = new Set()
  const folders = new Set()
  for (const { name, isFolder } of entries) {
    // Case-insensitive file systems would write both entries to one file.
    const key = (isFolder ? name.slice(0, -1) : name).toLowerCase()
    if (seen.has(key)) throw new ArchiveError(`the archive holds ${name} twice`)
    seen.add(key)
    if (isFolder) folders.add(key)
    for (let slash = key.lastIndexOf('/'); slash > 0; slash = key.lastIndexOf('/', slash - 1)) folders.add(key.slice(0, slash))
  }
  for (const { name, isFolder } of entries) {
    if (!isFolder && folders.has(name.toLowerCase())) throw new ArchiveError(`${name} is both a file and a folder`)
  }
}

function refuseOverlaps(entries) {
  let previousEnd = 0
  for (const entry of entries.toSorted((a, b) => a.offset - b.offset)) {
    if (entry.offset < previousEnd) throw new ArchiveError(`${entry.name} overlaps another entry`)
    previousEnd = entry.dataStart + entry.packedSize
  }
}

function unpack(bytes, { name, method, size, checksum, dataStart, packedSize }) {
  const packed = bytes.subarray(dataStart, dataStart + packedSize)
  if (method !== 0 && method !== 8) throw new ArchiveError(`${name} uses the unsupported compression method ${method}`)
  let content = packed
  if (method === 8) {
    try {
      content = inflateRawSync(packed, { maxOutputLength: Math.max(1, size) })
    } catch (error) {
      throw new ArchiveError(`${name} cannot be unpacked: ${error.message}`)
    }
  }
  if (content.length !== size) throw new ArchiveError(`${name} has ${content.length} bytes instead of ${size}`)
  if (crc32(content) !== checksum) throw new ArchiveError(`${name} has a wrong checksum`)
  return content
}
