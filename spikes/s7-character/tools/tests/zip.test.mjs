import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readFileSync, readdirSync, symlinkSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { ArchiveError, extractEntries, openArchive } from '../lib/zip.mjs'
import { buildZip, temporaryFolder } from './helpers.mjs'

// Made with Info-ZIP 3.0: `zip -X -y`. The second one also holds folder/link.txt -> ../../../../etc/hostname.
const GOOD = Buffer.from(
  'UEsDBAoAAAAAAExjl111g/EGDgAAAA4AAAAQAAAAZm9sZGVyL3BsYWluLnR4dGhlbGxvIGFyY2hpdmUKUEsBAh4DCgAAAAAATGOXXXWD8QYOAAAADgAA' +
  'ABAAAAAAAAAAAQAAAKSBAAAAAGZvbGRlci9wbGFpbi50eHRQSwUGAAAAAAEAAQA+AAAAPAAAAAAA', 'base64')
const LINK = Buffer.from(
  'UEsDBAoAAAAAAExjl111g/EGDgAAAA4AAAAQAAAAZm9sZGVyL3BsYWluLnR4dGhlbGxvIGFyY2hpdmUKUEsDBAoAAAAAAExjl13cATP6GAAAABgAAAAP' +
  'AAAAZm9sZGVyL2xpbmsudHh0Li4vLi4vLi4vLi4vZXRjL2hvc3RuYW1lUEsBAh4DCgAAAAAATGOXXXWD8QYOAAAADgAAABAAAAAAAAAAAQAAAKSBAAAA' +
  'AGZvbGRlci9wbGFpbi50eHRQSwECHgMKAAAAAABMY5dd3AEz+hgAAAAYAAAADwAAAAAAAAAAAAAA/6E8AAAAZm9sZGVyL2xpbmsudHh0UEsFBgAAAAAC' +
  'AAIAewAAAIEAAAAAAA==', 'base64')

const refuses = (bytes, pattern) =>
  assert.throws(() => openArchive(bytes), error => error instanceof ArchiveError && pattern.test(error.message))

test('reads an archive written by Info-ZIP', () => {
  const archive = openArchive(GOOD)
  assert.deepEqual(archive.entries.map(entry => entry.name), ['folder/plain.txt'])
  assert.equal(archive.read('folder/plain.txt').toString(), 'hello archive\n')
})

test('reads stored and compressed entries, folders and a comment', () => {
  const text = 'the forest '.repeat(500)
  const archive = openArchive(buildZip([
    { name: 'pack[Standard]/', mode: 0o040755 },
    { name: 'pack[Standard]/stored.txt', data: text },
    { name: 'pack[Standard]/squeezed.txt', data: text, method: 8 },
    { name: 'pack[Standard]/empty.txt' },
  ], { comment: 'a comment' }))
  assert.equal(archive.entries.length, 4)
  assert.equal(archive.entries[0].isFolder, true)
  assert.equal(archive.read('pack[Standard]/stored.txt').toString(), text)
  assert.equal(archive.read('pack[Standard]/squeezed.txt').toString(), text)
  assert.equal(archive.read('pack[Standard]/empty.txt').length, 0)
  assert.throws(() => archive.read('pack[Standard]/missing.txt'), /missing\.txt/)
  assert.throws(() => archive.read('pack[Standard]/'), /folder/)
})

test('refuses absolute paths', () => {
  for (const name of ['/etc/passwd', '//server/share/x', 'C:/x.txt', 'c:x.txt', '\\x.txt', '\\\\server\\share\\x', 'C:\\x.txt']) {
    refuses(buildZip([{ name: 'fine.txt', data: 'x' }, { name, data: 'x' }]), /path/)
  }
})

test('refuses paths that climb out of the folder', () => {
  for (const name of ['../x', '..', 'a/../x', 'a/../../x', 'a/..', 'a/../', '..\\x', 'a\\..\\..\\x']) {
    refuses(buildZip([{ name: 'fine.txt', data: 'x' }, { name, data: 'x' }]), /path/)
  }
})

test('refuses paths that are not plain', () => {
  for (const name of ['', '/', 'a//b', './a', 'a/./b', 'a\0b', 'a\nb', 'a\x7fb', 'file.txt:stream', 'a\\b']) {
    refuses(buildZip([{ name, data: 'x' }]), /path/)
  }
})

test('refuses links and special files', () => {
  refuses(LINK, /link/)
  refuses(buildZip([{ name: 'link', data: '/etc/passwd', mode: 0o120777 }]), /link/)
  // The type bits count whatever system the archive claims to come from.
  refuses(buildZip([{ name: 'link', data: '/etc/passwd', mode: 0o120777, madeBy: 20 }]), /link/)
  // A reparse point: how Windows archivers store links and junctions.
  refuses(buildZip([{ name: 'junction', data: 'C:/Windows', madeBy: 20, external: 0x400 }]), /link/)
  for (const type of [0o010000, 0o020000, 0o060000, 0o140000]) {
    refuses(buildZip([{ name: 'special', mode: type | 0o644 }]), /special file/)
  }
  // Extra fields that name a link target: PKWARE Unix (0x000d) and ASi Unix (0x756e).
  const pkware = Buffer.concat([Buffer.from([0x0d, 0x00, 12 + 6, 0x00]), Buffer.alloc(12), Buffer.from('/etc/x')])
  const asi = Buffer.concat([Buffer.from([0x6e, 0x75, 14 + 6, 0x00]), Buffer.alloc(14), Buffer.from('/etc/x')])
  asi.writeUInt16LE(0o120777, 8)
  refuses(buildZip([{ name: 'linked', data: 'x', extra: pkware }]), /link/)
  refuses(buildZip([{ name: 'linked', data: 'x', extra: asi }]), /link/)
})

test('accepts harmless extra fields', () => {
  const times = Buffer.from([0x55, 0x54, 5, 0, 3, 1, 2, 3, 4])
  const pkwareTimes = Buffer.concat([Buffer.from([0x0d, 0x00, 12, 0x00]), Buffer.alloc(12)])
  const archive = openArchive(buildZip([{ name: 'a', data: 'x', extra: Buffer.concat([times, pkwareTimes]) }]))
  assert.equal(archive.read('a').toString(), 'x')
})

test('refuses extra fields that are cut short', () => {
  // The field claims more bytes than there are, so nobody can say what it names.
  refuses(buildZip([{ name: 'a', data: 'x', extra: Buffer.from([0x6e, 0x75, 14, 0]) }]), /damaged/)
  refuses(buildZip([{ name: 'a', data: 'x', extra: Buffer.from([0x55, 0x54, 9, 0, 1, 2]) }]), /damaged/)
})

test('refuses names that collide', () => {
  refuses(buildZip([{ name: 'a', data: '1' }, { name: 'a', data: '2' }]), /twice/)
  refuses(buildZip([{ name: 'Readme.txt', data: '1' }, { name: 'README.TXT', data: '2' }]), /twice/)
  refuses(buildZip([{ name: 'a', data: '1' }, { name: 'a/b', data: '2' }]), /both a file and a folder/)
})

test('refuses archives whose two directories disagree', () => {
  refuses(buildZip([{ name: 'fine.txt', localName: '../evil.txt', data: 'x' }]), /disagree/)
  refuses(buildZip([{ name: 'a', data: 'x' }], { count: 2 }), /damaged|count/)
  refuses(buildZip([{ name: 'a', data: 'xxxx' }, { name: 'b', data: 'yyyy', offset: 0 }]), /disagree|overlap/)
  refuses(buildZip([{ name: 'a', data: 'xxxx' }, { name: 'a2', data: 'y', offset: 33 }]), /damaged/)
})

test('refuses overlapping entries', () => {
  // Two directory entries that share one stretch of data: the trick behind archives that unpack to absurd sizes.
  refuses(buildZip([{ name: 'a', data: 'xxxx' }, { name: 'a', data: 'xxxx', offset: 0 }]), /twice|overlap/)
  refuses(buildZip([{ name: 'a', data: 'xxxx', packedSize: 20, size: 20 }, { name: 'b', data: 'yyyy' }]), /overlap/)
})

test('refuses encrypted, split, oversized and truncated archives', () => {
  refuses(buildZip([{ name: 'a', data: 'x', flags: 1 }]), /encrypted/)
  refuses(buildZip([{ name: 'a', data: 'x' }], { disk: 1 }), /split/)
  refuses(buildZip([{ name: 'a', data: 'x' }], { count: 0xffff }), /ZIP64/)
  refuses(buildZip([{ name: 'a', data: 'x', size: 0xffffffff }]), /ZIP64/)
  refuses(GOOD.subarray(0, GOOD.length - 30), /not a ZIP|damaged/)
  refuses(Buffer.from('<!doctype html><title>Too many requests</title>'), /not a ZIP/)
  refuses(Buffer.alloc(0), /not a ZIP/)
})

test('checks size and checksum of what it reads', () => {
  const text = 'x'.repeat(100_000)
  const read = entry => () => openArchive(buildZip([{ name: 'a', data: text, ...entry }])).read('a')
  assert.equal(read({ method: 8 })().length, text.length)
  assert.throws(read({ method: 8, size: 10 }), ArchiveError)
  assert.throws(read({ method: 8, size: 200_000 }), ArchiveError)
  assert.throws(read({ method: 8, crc: 1 }), /checksum/)
  assert.throws(read({ crc: 1 }), /checksum/)
  assert.throws(read({ method: 12 }), /method 12/)
  assert.throws(() => openArchive(buildZip([{ name: 'a', data: text }]), { maxEntryBytes: 99_999 }), /larger than/)
})

test('extracts only the listed files into a new empty folder', t => {
  const root = temporaryFolder(t)
  const archive = openArchive(buildZip([
    { name: 'pack/body.gltf', data: '{}', method: 8 },
    { name: 'pack/textures/skin.png', data: 'png' },
    { name: 'pack/setup.sh', data: 'rm -rf /', mode: 0o100755 },
  ]))
  const target = join(root, 'new')
  extractEntries(archive, ['pack/body.gltf', 'pack/textures/skin.png'], target)
  assert.deepEqual(readdirSync(join(target, 'pack')).sort(), ['body.gltf', 'textures'])
  assert.equal(readFileSync(join(target, 'pack/textures/skin.png'), 'utf8'), 'png')
})

test('extraction refuses a folder that is in use, a link and an unknown entry', t => {
  const root = temporaryFolder(t)
  const archive = openArchive(buildZip([{ name: 'a.txt', data: 'x' }]))
  mkdirSync(join(root, 'used'))
  writeFileSync(join(root, 'used/other.txt'), 'mine')
  assert.throws(() => extractEntries(archive, ['a.txt'], join(root, 'used')), /not empty/)
  mkdirSync(join(root, 'elsewhere'))
  symlinkSync(join(root, 'elsewhere'), join(root, 'link'))
  assert.throws(() => extractEntries(archive, ['a.txt'], join(root, 'link')), /not empty|link/)
  assert.deepEqual(readdirSync(join(root, 'elsewhere')), [])
  assert.throws(() => extractEntries(archive, ['b.txt'], join(root, 'fresh')), /b\.txt/)
  assert.equal(existsSync(join(root, 'fresh')), false)
})
