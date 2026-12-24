// Fills a folder with the pinned files: originals from the archives, then the files that are prepared from them, and another
// folder with the products that the game loads: heroes and their movements. Every file is compared with its SHA-256 before it
// takes its place, so the folders never hold anything unchecked.
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { Worker } from 'node:worker_threads'
import { loadGltf, parseGltf } from './gltf.mjs'
import { packClips } from './heroes/clips.mjs'
import { downloadFreeFile } from './itch.mjs'
import { prepareBody, prepareClips } from './prepare.mjs'
import { extractEntries, openArchive } from './zip.mjs'

const NEW_VERSION = '. The author may have published a new version: check its licence and contents before you pin it'

/** Everything that the game loads, as pins. */
export const productsOf = ({ heroes = [], movements }) => [...heroes, ...movements?.files ?? []]

/** The state of every pinned file: `ok`, `missing` or `changed`. `products` is the folder of the heroes. */
export function checkFiles({ archives, prepared }, folder, products = join(folder, 'heroes')) {
  const states = (pins, place) => pins.map(({ file, sha256 }) => ({ file, state: stateOf(join(place, file), sha256) }))
  return [
    ...states([prepared.body, prepared.clips, ...archives.flatMap(({ files }) => files)], folder),
    ...states(productsOf(prepared), products),
  ]
}

/**
 * Downloads and prepares whatever is missing or changed.
 * @param {{from?: string, products?: string, log?: (line: string) => void}} options `from` is a folder with archives downloaded
 *   by hand, `products` the folder of the heroes
 */
export async function fetchCharacters({ archives, prepared }, folder, { from, products = join(folder, 'heroes'), log = () => {} } = {}) {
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
    const missing = productsOf(prepared).filter(({ file, sha256 }) => stateOf(join(products, file), sha256) !== 'ok')
    for (const { pin, bytes } of await makeProducts(prepared, missing, folder)) {
      compare(pin.file, bytes, pin.sha256, '. After a change of the clothes, use --make')
      mkdirSync(products, { recursive: true })
      writeFileSync(join(products, pin.file), bytes)
      log(`${pin.file} is in place`)
    }
  } finally {
    rmSync(work, { recursive: true, force: true })
  }
}

/** Makes some of the products from the files in `folder`. */
export async function makeProducts({ movements }, pins, folder) {
  const load = file => loadGltf(join(folder, file))
  const movementFile = ({ file, body }) => packClips(parseGltf(prepareClips(load(movements.source), load(body)), file), movements.clips)
  return Promise.all(pins.map(async pin => ({ pin, bytes: Buffer.from(pin.name ? await heroOnThread(pin, folder) : movementFile(pin)) })))
}

function heroOnThread(pin, folder) {
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL('heroes/worker.mjs', import.meta.url), { workerData: { pin, folder } })
    worker.once('message', resolve).once('error', reject).once('exit', () => reject(new Error(`${pin.file} was not made`)))
  })
}

/** The SHA-256 of some bytes. */
export const hash = bytes => createHash('sha256').update(bytes).digest('hex')

function stateOf(path, sha256) {
  if (!existsSync(path)) return 'missing'
  return hash(readFileSync(path)) === sha256 ? 'ok' : 'changed'
}

function compare(name, bytes, sha256, hint = '') {
  if (hash(bytes) !== sha256) throw new Error(`${name} has the SHA-256 ${hash(bytes)}, not the pinned ${sha256}${hint}`)
}
