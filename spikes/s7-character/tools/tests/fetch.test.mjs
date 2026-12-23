import assert from 'node:assert/strict'
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import test from 'node:test'
import { runTool, temporaryFolder } from './helpers.mjs'

const CHARACTERS = join(import.meta.dirname, '../../../../assets/vendor/characters')
const { archives, prepared } = JSON.parse(readFileSync(join(import.meta.dirname, '../characters.json')))
const FILES = [prepared.body, prepared.clips, ...archives.flatMap(({ files }) => files)].map(({ file }) => file)
const skip = !existsSync(join(CHARACTERS, prepared.body.file)) && 'the characters are not here: run fetch.mjs first'

// Every connection, including those of fetch(), goes through one of these two.
const NO_NETWORK = `data:text/javascript,${encodeURIComponent(`
  import dns from 'node:dns'
  import net from 'node:net'
  dns.lookup = net.Socket.prototype.connect = () => { console.error('NETWORK USED'); process.exit(99) }
`)}`
const run = args => runTool('fetch.mjs', args, { env: { ...process.env, NODE_OPTIONS: `--import=${NO_NETWORK}` } })

test('the network guard of these tests works', t => {
  const { status, stderr } = run(['--folder', temporaryFolder(t)])
  assert.match(stderr, /NETWORK USED/)
  assert.equal(status, 99)
})

test('explains itself and refuses calls that make no sense', () => {
  const help = run(['--help'])
  assert.equal(help.status, 0)
  assert.match(help.stdout, /--check/)
  for (const args of [['--unknown'], ['extra'], ['--check', '--from', 'x']]) {
    const { status, stderr } = run(args)
    assert.equal(status, 2, args.join(' '))
    assert.match(stderr, /Usage/)
  }
})

test('--check fails for an empty folder, names every file and does not fill it', t => {
  const folder = temporaryFolder(t)
  const { status, stdout, stderr } = run(['--check', '--folder', folder])
  assert.equal(status, 1, stderr)
  for (const file of FILES) assert.ok(stdout.includes(`missing  ${file}\n`), file)
  assert.deepEqual(readdirSync(folder), [])
})

test('--from says which archive it lacks', t => {
  const { status, stderr } = run(['--from', temporaryFolder(t), '--folder', temporaryFolder(t)])
  assert.equal(status, 1)
  assert.match(stderr, /Universal Base Characters\[Standard\]\.zip/)
  assert.doesNotMatch(stderr, /at .*\.mjs/)
})

test('--check passes for the real files and fails when one byte of any of them changes', { skip }, t => {
  const folder = temporaryFolder(t)
  for (const file of FILES) {
    mkdirSync(dirname(join(folder, file)), { recursive: true })
    cpSync(join(CHARACTERS, file), join(folder, file))
  }
  const good = run(['--check', '--folder', folder])
  assert.equal(good.status, 0, good.stdout + good.stderr)
  for (const file of FILES) {
    const bytes = readFileSync(join(folder, file))
    const changed = Buffer.from(bytes)
    changed[Math.floor(bytes.length / 3)] ^= 1
    writeFileSync(join(folder, file), changed)
    const { status, stdout } = run(['--check', '--folder', folder])
    assert.equal(status, 1, file)
    assert.match(stdout, new RegExp(`^changed  ${file.replaceAll('.', '\\.')}$`, 'm'))
    writeFileSync(join(folder, file), bytes)
  }
  assert.equal(run(['--check', '--folder', folder]).status, 0)
})
