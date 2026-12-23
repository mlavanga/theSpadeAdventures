// Shows what is in a glTF or GLB file, and whether the clips of one file fit the body in another.
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { compareRigs, describeGltf, loadGltf } from './lib/gltf.mjs'

const USAGE = `Usage: node inspect.mjs <file>                         prints JSON about a glTF or GLB file
       node inspect.mjs --compare <body> <animations>  lists animated joints that the body lacks`

function readCall() {
  try {
    const { values, positionals } = parseArgs({ allowPositionals: true, options: { compare: { type: 'boolean' } } })
    if (positionals.length === (values.compare ? 2 : 1)) return { compare: values.compare, files: positionals }
  } catch {
    // An unknown option gets the same answer as a wrong number of files.
  }
  console.error(USAGE)
  process.exit(2)
}

const { compare, files } = readCall()
try {
  const [first, second] = files.map(loadGltf)
  const report = compare
    ? { body: files[0], animations: files[1], ...compareRigs(first, second) }
    : { file: files[0], ...fingerprint(files[0]), ...describeGltf(first) }
  console.log(JSON.stringify(report, null, 2))
} catch (error) {
  console.error(error.message)
  process.exit(1)
}

function fingerprint(file) {
  const bytes = readFileSync(file)
  return { bytes: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex') }
}
