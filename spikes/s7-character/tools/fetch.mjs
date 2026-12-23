// Obtains the characters for spike S7: archives by SHA-256, extraction, preparation, and a check of the files on disk.
import { readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { checkFiles, fetchCharacters } from './lib/characters.mjs'

const FOLDER = resolve(import.meta.dirname, '../../../assets/vendor/characters')
const USAGE = `Usage: node fetch.mjs                  downloads what is missing in assets/vendor/characters/ and prepares it
       node fetch.mjs --from <folder>  the same with archives downloaded by hand, under their original names
       node fetch.mjs --check          compares the files with their SHA-256; changes nothing, uses no network
With --folder <folder> it works on another folder than assets/vendor/characters/.
Sources, checksums and the choice of files are in characters.json.`

function readCall() {
  try {
    const { values } = parseArgs({
      options: { check: { type: 'boolean' }, folder: { type: 'string' }, from: { type: 'string' }, help: { type: 'boolean' } },
    })
    if (!(values.check && values.from)) return values
  } catch {
    // Unknown options and stray words get the usage text as well.
  }
  console.error(USAGE)
  process.exit(2)
}

const { check, folder = FOLDER, from, help } = readCall()
if (help) {
  console.log(USAGE)
  process.exit()
}
try {
  const pins = JSON.parse(readFileSync(join(import.meta.dirname, 'characters.json')))
  if (!check) await fetchCharacters(pins, folder, { from, log: line => console.log(line) })
  const files = checkFiles(pins, folder)
  const wrong = files.filter(({ state }) => state !== 'ok')
  for (const { file, state } of check ? files : wrong) console.log(`${state.padEnd(7)}  ${file}`)
  console.log(`${files.length - wrong.length} of ${files.length} files in ${folder} are right`)
  process.exitCode = wrong.length > 0 ? 1 : 0
} catch (error) {
  console.error(error.cause ? `${error.message}: ${error.cause.message}` : error.message)
  process.exitCode = 1
}
