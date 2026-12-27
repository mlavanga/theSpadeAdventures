import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join, relative } from 'node:path'
import test from 'node:test'
import { productsOf } from '../lib/characters.mjs'

const ROOT = join(import.meta.dirname, '../../../..')
const { archives, prepared } = JSON.parse(readFileSync(join(import.meta.dirname, '../characters.json')))
const text = readFileSync(join(ROOT, 'assets/LICENSES.md'), 'utf8')

/** `file or pack` -> the cells of its row. The table of the photographs is another one, with three columns. */
const rows = new Map(text.split('\n').filter(line => line.startsWith('| `') && line.split('|').length === 8).map(line => {
  const [file, author, source, sha256, licence, use] = line.split('|').slice(1, -1).map(cell => cell.trim())
  return [/^`([^`]+)`/.exec(file)[1], { author, source, sha256: sha256.replaceAll('`', ''), licence, use }]
}))

function assertRow(name, sha256, licence) {
  const row = rows.get(name)
  assert.ok(row, `${name} has no row`)
  assert.equal(row.sha256, sha256, name)
  assert.match(row.licence, licence, name)
  assert.match(row.source, /https:\/\//, name)
  assert.ok(row.author && row.use, `${name} needs an author and a use`)
}

test('assets/LICENSES.md has a row for every archive and every character file', () => {
  for (const { name, sha256, files } of archives) {
    assertRow(name, sha256, /^CC0 1\.0/)
    for (const { file, sha256: own } of files) assertRow(`assets/vendor/characters/${file}`, own, /^CC0 1\.0/)
  }
  for (const { file, sha256 } of [prepared.body, prepared.clips]) assertRow(`assets/vendor/characters/${file}`, sha256, /^CC0 1\.0/)
  for (const { file, sha256 } of productsOf(prepared)) assertRow(`assets/characters/${file}`, sha256, /^CC0 1\.0/)
})

test('every font has a row and the licence text beside it', () => {
  const files = readdirSync(join(ROOT, 'assets/fonts')).filter(name => name.startsWith('Cantarell'))
  assert.deepEqual(files.toSorted(), ['Cantarell-Bold.otf', 'Cantarell-OFL.txt', 'Cantarell-Regular.otf'])
  for (const file of files) assertRow(`assets/fonts/${file}`, hash(`assets/fonts/${file}`), /^OFL-1\.1/)
  assert.match(readFileSync(join(ROOT, 'assets/fonts/Cantarell-OFL.txt'), 'utf8'), /SIL OPEN FONT LICENSE Version 1\.1/)
})

/** Written or made by this repository. `vendor` is raw material, which is checked where it is fetched. */
const OURS = ['LICENSES.md', 'data', 'enemies', 'i18n', 'vendor']

test('every file that others have a part in has a row', () => {
  const files = readdirSync(join(ROOT, 'assets'), { recursive: true, withFileTypes: true }).filter(entry => entry.isFile())
  const names = files.map(({ parentPath, name }) => relative(ROOT, join(parentPath, name)).replaceAll('\\', '/'))
  const others = names.filter(name => !OURS.includes(name.split('/')[1]))
  assert.ok(others.length > 10, `${others.length} files`)
  assert.deepEqual(others.filter(name => !rows.has(name)), [])
})

test('the rows equal the files on disk', () => {
  for (const [file, { sha256 }] of rows) if (existsSync(join(ROOT, file))) assert.equal(sha256, hash(file), file)
})

test('every photograph has a row with its authors and its page', () => {
  const sources = JSON.parse(readFileSync(join(ROOT, 'tools/surfaces/sources.json'), 'utf8'))
  for (const name of new Set(sources.map(({ file }) => file.split('.')[0]))) {
    assert.match(text, new RegExp(`^\\| \`${name}\` \\| [^|]{4,} \\| https://polyhaven\\.com/a/${name} \\|$`, 'm'), name)
  }
})

test('the licence of each pack is quoted from its page and from its archive', () => {
  for (const { page, licence, files } of archives) {
    const [licenceFile] = files.map(({ entry }) => entry.split('/').at(-1)).filter(name => /^License.*\.txt$/.test(name))
    const [section] = text.split(/^### /m).filter(part => part.includes(`${page},`))
    assert.ok(section, `${page} is not quoted`)
    assert.ok(section.includes(licence), licence)
    assert.ok(section.includes(`\`${licenceFile}\``), licenceFile)
    assert.match(section, /^> CC0 1\.0 Universal \(CC0 1\.0\)\n> Public Domain Dedication\n/m)
    assert.match(section, /\b20\d\d-\d\d-\d\d\b/)
  }
})

function hash(file) {
  return createHash('sha256').update(readFileSync(join(ROOT, file))).digest('hex')
}
