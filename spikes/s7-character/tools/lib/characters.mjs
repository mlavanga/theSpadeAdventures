// Fills a folder with the pinned files: originals from the archives, then the files that are prepared from them. Every file
// is compared with its SHA-256 before it takes its place, so the folder never holds anything unchecked.
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { loadGltf } from './gltf.mjs'
import { downloadFreeFile } from './itch.mjs'
import { prepareBody, prepareClips } from './prepare.mjs'
import { extractEntries, openArchive } from './zip.mjs'

const NEW_VERSION = '. The author may have published a new version: check its licence and contents before you pin it'

/** The state of every pinned file: `ok`, `missing` or `changed`. */
export function checkFiles({ archives, prepared }, folder) {
  return [prepared.body, prepared.clips, ...archives.flatMap(({ files }) => files)]
    .map(({ file, sha256 }) => ({ file, state: stateOf(join(folder, file), sha256) }))
}

/**
 * Downloads and prepares whatever is missing or changed.
 * @param {{from?: string, log?: (line: string) => void}} options `from` is a folder with archives downloaded by hand
 */
export async function fetchCharacters({ archives, prepared }, folder, { from, log = () => {} } = {}) {
  const isRight = ({ file, sha256 }) => stateOf(join(folder, file), sha256) === 'ok'
  mkdirSync(folder, { recursive: true })
  const work = mkdtempSync(join(folder, '.new-'))
  const place = (path, file) => {
    mkdirSync(dirname(join(folder, file)), { recursive: true })
    renameSync(path, join(folder, file))
    log(`${file} is in place`)
  }
  try {
    for (const [index, archive] of archives.entries()) {
      if (archive.files.every(isRight)) continue
      const { name, page, licence } = archive
      const bytes = from ? readFileSync(join(from, name)) : (await downloadFreeFile(page, name, { licence, log })).bytes
      compare(name, bytes, archive.sha256, NEW_VERSION)
      const extracted = join(work, `${index}`)
      extractEntries(openArchive(bytes), archive.files.map(({ entry }) => entry), extracted)
      for (const { file, entry, sha256 } of archive.files) compare(file, readFileSync(join(extracted, entry)), sha256)
      for (const { file, entry } of archive.files) place(join(extracted, entry), file)
    }
    const load = file => loadGltf(join(folder, file))
    const recipes = [
      [prepared.body, ({ source, pieces }) => prepareBody(load(source), pieces.map(load))],
      [prepared.clips, ({ source }) => prepareClips(load(source), load(prepared.body.source))],
    ]
    for (const [pin, prepare] of recipes) {
      if (isRight(pin)) continue
      const bytes = prepare(pin)
      compare(pin.file, bytes, pin.sha256)
      writeFileSync(join(work, pin.file), bytes)
      place(join(work, pin.file), pin.file)
    }
  } finally {
    rmSync(work, { recursive: true, force: true })
  }
}

function stateOf(path, sha256) {
  if (!existsSync(path)) return 'missing'
  return hash(readFileSync(path)) === sha256 ? 'ok' : 'changed'
}

function compare(name, bytes, sha256, hint = '') {
  if (hash(bytes) !== sha256) throw new Error(`${name} has the SHA-256 ${hash(bytes)}, not the pinned ${sha256}${hint}`)
}

const hash = bytes => createHash('sha256').update(bytes).digest('hex')
