// Obtains the characters: archives by SHA-256, extraction, preparation, the heroes of the game, and a check of the files on disk.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { checkFiles, fetchCharacters, hash, makeProducts, productsOf } from './lib/characters.mjs'

const ASSETS = resolve(import.meta.dirname, '../../../assets')
const PINS = join(import.meta.dirname, 'characters.json')
const USAGE = `Usage: node fetch.mjs                  downloads what is missing in assets/vendor/characters/ and prepares it, and makes
                                       the heroes of the game and their movements in assets/characters/
       node fetch.mjs --from <folder>  the same with archives downloaded by hand, under their original names
       node fetch.mjs --check          compares the files with their SHA-256; changes nothing, uses no network
       node fetch.mjs --make <names>   after a change of the clothes, weapons or clips: makes ambra,toro,iara,zeno,female,male
                                       anew (or all) and writes their new SHA-256 to characters.json and assets/LICENSES.md
With --folder <folder> it works on another folder than assets/vendor/characters/, and the heroes go to <folder>/heroes/.
Sources, checksums and the choice of files are in characters.json.`

function readCall() {
  try {
    const { values } = parseArgs({
      options: {
        check: { type: 'boolean' }, folder: { type: 'string' }, from: { type: 'string' }, help: { type: 'boolean' },
        make: { type: 'string' },
      },
    })
    if ([values.check, values.from, values.make].filter(Boolean).length < 2 && !(values.make && values.folder)) return values
  } catch {
    // Unknown options and stray words get the usage text as well.
  }
  console.error(USAGE)
  process.exit(2)
}

/** Makes products anew and pins them. */
async function make(names) {
  const { prepared } = JSON.parse(readFileSync(PINS))
  const pins = productsOf(prepared).filter(({ file }) => names === 'all' || names.split(',').includes(file.split('.')[0]))
  for (const { pin, bytes } of await makeProducts(prepared, pins, join(ASSETS, 'vendor/characters'))) {
    mkdirSync(join(ASSETS, 'characters'), { recursive: true })
    writeFileSync(join(ASSETS, 'characters', pin.file), bytes)
    for (const list of [PINS, join(ASSETS, 'LICENSES.md')]) writeFileSync(list, readFileSync(list, 'utf8').replaceAll(pin.sha256, hash(bytes)))
    console.log(`${pin.file}  ${(bytes.length / 1e6).toFixed(2)} MB  ${hash(bytes)}`)
  }
}

const { check, folder = join(ASSETS, 'vendor/characters'), folder: other, from, help, make: names } = readCall()
if (help) {
  console.log(USAGE)
  process.exit()
}
try {
  if (names) await make(names)
  const products = other ? join(other, 'heroes') : join(ASSETS, 'characters')
  const pins = JSON.parse(readFileSync(PINS))
  if (!check && !names) await fetchCharacters(pins, folder, { from, products, log: line => console.log(line) })
  const files = checkFiles(pins, folder, products)
  const wrong = files.filter(({ state }) => state !== 'ok')
  for (const { file, state } of check ? files : wrong) console.log(`${state.padEnd(7)}  ${file}`)
  console.log(`${files.length - wrong.length} of ${files.length} files in ${folder} and ${products} are right`)
  process.exitCode = wrong.length > 0 ? 1 : 0
} catch (error) {
  console.error(error.cause ? `${error.message}: ${error.cause.message}` : error.message)
  process.exitCode = 1
}
