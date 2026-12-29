import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { WAY, WAY_IN_A_BROWSER, WAY_IN_SAFARI, handsOf, tryBrowser, tryGame, trySignatures } from '../tools/try-package.mjs'

const skip = process.platform === 'win32'

/** Hands without a screen. Whoever presses a key or closes the window waits until the game listens, and after a key until it was heard: how busy the computer is does not count. */
const PRESS = 'until [ -e "$1/listens" ]; do sleep 0.02; done; kill -USR2 "$2"; until [ -e "$1/heard-$3" ]; do sleep 0.02; done'
const CLOSE = 'until [ -e "$1/listens" ]; do sleep 0.02; done; kill -TERM "$2"'
const handsIn = (folder, isBlack = false) => {
  let presses = 0
  // A picture of 100 x 100 points: only its size says how much there is to see.
  const picture = Buffer.alloc(isBlack ? 900 : 9000)
  for (const at of [16, 20]) picture.writeUInt32BE(100, at)
  writeFileSync(join(folder, 'screen.png'), picture)
  return {
    picture: file => ['cp', join(folder, 'screen.png'), file],
    press: (key, hold, id) => ['sh', '-c', PRESS, 'sh', folder, String(id), String(++presses)],
    close: id => ['sh', '-c', CLOSE, 'sh', folder, String(id)],
  }
}

/** A program of this test, in a folder that is taken away afterwards. */
const programIn = (folder, name, text) => {
  writeFileSync(join(folder, name), `#!${process.execPath}\n${text}`)
  chmodSync(join(folder, name), 0o755)
  return join(folder, name)
}

const picturesIn = (folder, who, way) => way.filter(({ name }, i) => existsSync(join(folder, `${who}-0${i + 1}-${name}.png`))).length

/** A server that knows whether a page or a game has saved something. */
const serverIn = (folder, serves = true) => programIn(folder, 'server', `const { existsSync, writeFileSync } = require('node:fs')
const [port, data] = ['--port', '--data'].map(name => process.argv[process.argv.indexOf(name) + 1])
require('node:http').createServer((request, response) => {
  if (request.url === '/save') writeFileSync(data + '/thespade.db', 'game')
  const hasGame = existsSync(data + '/thespade.db')
  if (request.url === '/api/save' && !hasGame) response.writeHead(204).end()
  else response.writeHead(${serves} ? 200 : 404).end('here')
}).listen(Number(port), '127.0.0.1')
`)

/** A port that nobody uses. */
const freePort = () => new Promise(resolve => {
  const server = createServer().listen(0, '127.0.0.1', () => {
    const { port } = server.address()
    server.close(() => resolve(port))
  })
})

/**
 * A game that behaves as told, tried with hands that leave a trace of everything they do. Keys come to it as signals: the second one makes it save. It
 * ends as the real one does when its window is closed.
 */
async function trial(behaviour) {
  // A game that ends by itself is waited for, but no longer than it takes.
  const way = [{ name: 'start', after: 0 }, { name: 'title', after: 0, key: 'Enter' }, { name: 'menu', after: behaviour.endsAtFirstKey ? 60 : 0, key: 'Enter' }, { name: 'forest', after: 0 }]
  const folder = mkdtempSync(join(tmpdir(), 'try-package-'))
  const game = programIn(folder, 'game', `const { mkdirSync, writeFileSync } = require('node:fs')
let keys = 0
process.on('SIGUSR2', () => {
  const saved = process.env.THESPADE_STORAGE_FOLDER ?? ${JSON.stringify(join(folder, 'home/Library/Application Support/TheSpade Adventures'))}
  if (++keys === 2 && ${!behaviour.savesNothing}) mkdirSync(saved, { recursive: true }), writeFileSync(saved + '/thespade.db', 'game')
  writeFileSync(${JSON.stringify(folder)} + '/heard-' + keys, '')
  if (${Boolean(behaviour.endsAtFirstKey)}) process.exit(3)
})
process.on('SIGTERM', () => { if (${!behaviour.staysOpen}) process.exit(${behaviour.code ?? 0}) })
console.error(${JSON.stringify(behaviour.says ?? '')})
setInterval(() => {}, 1000)
writeFileSync(${JSON.stringify(folder)} + '/listens', '')
`)
  const said = []
  const hands = { ...handsIn(folder, behaviour.isBlack), game, server: serverIn(folder), ...behaviour.isInSandbox ? { home: join(folder, 'home') } : {} }
  try {
    // Whoever waits for a window that never closes waits half a minute, so there the clock runs faster.
    const wrong = await tryGame({ hands, results: folder, patience: behaviour.staysOpen ? 0.05 : 1, say: line => said.push(line), way, port: await freePort() })
    return { wrong, said, pictures: picturesIn(folder, 'game', way) }
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
}

test('a package that starts, saves and closes passes, and the busy sound card is excused', { skip }, async () => {
  const says = '\u001b[2m2026-12-27T15:42:22Z\u001b[0m \u001b[31mERROR\u001b[0m \u001b[2mrodio::stream\u001b[0m: audio stream error: Buffer underrun'
  const { wrong, said, pictures } = await trial({ says })
  assert.deepEqual([wrong, pictures], [[], 4], said.join('\n'))
})

test('an app in a sandbox has to find its own place for the saved game, and is looked for there', { skip }, async () => {
  assert.deepEqual((await trial({ isInSandbox: true })).wrong, [])
  const { wrong, said } = await trial({ isInSandbox: true, savesNothing: true })
  assert.match(wrong.join(), /^the game has saved nothing/)
  assert.ok(said.some(line => line.includes('looking into the sandbox failed')), said.join('\n'))
  const [usual, store] = [{}, { app: '/stage/TheSpade Adventures.app' }].map(options => handsOf('darwin', '/package', options))
  assert.deepEqual([usual.home, usual.game], [undefined, '/package/TheSpade Adventures.app/Contents/MacOS/thespade'])
  assert.ok(store.home.endsWith('/Library/Containers/thespade.adventures/Data'))
  assert.equal(store.game, '/stage/TheSpade Adventures.app/Contents/MacOS/thespade')
  assert.deepEqual(store.signatures.map(words => words.at(-1)), ['/stage/TheSpade Adventures.app', '/package/thespade-server'])
})

test('whatever goes wrong with a package is named', { skip }, async () => {
  const cases = [
    [{ endsAtFirstKey: true }, /ended by itself after \d+ s with exit code 3/],
    [{ savesNothing: true }, /has saved nothing/],
    [{ isBlack: true }, /the forest cannot be seen \(game\)/],
    [{ staysOpen: true }, /does not end when its window is closed/],
    [{ code: 7 }, /ended with exit code 7 when its window was closed/],
    [{ says: '2026-12-27T15:42:22Z ERROR wgpu: the device is lost' }, /reports: ERROR wgpu: the device is lost/],
    [{ says: "thread 'main' panicked at src/main.rs:1:1:" }, /reports: thread 'main' panicked at/],
  ]
  await Promise.all(cases.map(async ([behaviour, reason]) => {
    const { wrong } = await trial(behaviour)
    assert.equal(wrong.length, 1, `${JSON.stringify(behaviour)}: ${wrong.join(' | ')}`)
    assert.match(wrong[0], reason)
  }))
})

/** A server and a browser that behave as told. The page saves through the server when it is closed. */
async function trialInTheBrowser({ savesNothing = false, isPassedOn = false, serves = true, isThere = true, isBlack = false, hasWayOfItsOwn = false }) {
  const way = [{ name: 'title', after: 0, key: 'Enter' }, { name: 'menu', after: 0, key: 'Enter' }, { name: 'forest', after: 0 }]
  const folder = mkdtempSync(join(tmpdir(), 'try-browser-'))
  const server = serverIn(folder, serves)
  const browser = programIn(folder, 'browser', `const { writeFileSync } = require('node:fs')
let keys = 0
process.on('SIGUSR2', () => writeFileSync(${JSON.stringify(folder)} + '/heard-' + ++keys, ''))
process.on('SIGTERM', async () => {
  if (${!savesNothing}) await fetch(process.argv[2] + 'save')
  process.exit()
})
setInterval(() => {}, 1000)
writeFileSync(${JSON.stringify(folder)} + '/listens', '')
`)
  // Windows starts the browser itself, a Mac asks another program to do it and then looks for it.
  const hands = {
    ...handsIn(folder, isBlack),
    server,
    browse: url => isPassedOn ? ['sh', '-c', '"$1" "$2" & echo $! > "$3"', 'sh', browser, url, join(folder, 'number')] : [isThere ? browser : join(folder, 'nowhere'), url],
    ...isPassedOn ? { browser: ['cat', join(folder, 'number')] } : {},
    ...hasWayOfItsOwn ? { wayInABrowser: [{ name: 'mine', after: 0, key: 'Enter' }] } : {},
  }
  try {
    const said = []
    // Whoever waits for a game that never comes waits half a minute, so there the clock runs faster.
    const wrong = await tryBrowser({ hands, results: folder, patience: savesNothing ? 0.05 : 1, say: line => said.push(line), way: hasWayOfItsOwn ? undefined : way, port: await freePort() })
    return { wrong, said, pictures: picturesIn(folder, 'browser', way) }
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
}

test('the browser of the system comes as far as the game in its window, however it is started', { skip }, async () => {
  for (const isPassedOn of [false, true]) {
    const { wrong, said, pictures } = await trialInTheBrowser({ isPassedOn })
    assert.deepEqual([wrong, pictures], [[], 3], said.join('\n'))
  }
})

test('whatever goes wrong in the browser is named', { skip }, async () => {
  const cases = [
    [{ savesNothing: true }, /the game in the browser has saved nothing/],
    [{ isBlack: true }, /the forest cannot be seen \(browser\)/],
    [{ serves: false }, /the server: \/ answers 404 with 4 bytes/],
    [{ isThere: false }, /the browser does not start: .*ENOENT/],
  ]
  await Promise.all(cases.map(async ([behaviour, reason]) => {
    const { wrong } = await trialInTheBrowser(behaviour)
    assert.equal(wrong.length, 1, `${JSON.stringify(behaviour)}: ${wrong.join(' | ')}`)
    assert.match(wrong[0], reason)
  }))
})

test('a package that has changed after it was signed is named', { skip }, () => {
  const said = []
  const signatures = [['sh', '-c', 'echo "valid on disk" >&2'], ['sh', '-c', 'echo "a sealed resource is missing" >&2; exit 1'], ['no-such-command']]
  const wrong = trySignatures({ hands: { signatures }, say: line => said.push(line) })
  assert.deepEqual([wrong.length, said[0], wrong[0]], [2, 'signature: valid on disk', 'the signature: a sealed resource is missing'])
  assert.match(wrong[1], /ENOENT/)
  // Windows starts programs without one.
  assert.deepEqual(trySignatures({ hands: handsOf('win32', 'package'), say: line => said.push(line) }), [])
  assert.equal(handsOf('darwin', 'package').signatures.length, 2)
})

test('in Safari somebody clicks into the page before the first key, and nobody presses Tab, which does not lead to buttons there', async () => {
  const { wayInABrowser, click } = handsOf('darwin', 'package')
  assert.equal(wayInABrowser, WAY_IN_SAFARI)
  assert.ok(click(42).join(' ').includes('42'))
  const keys = way => way.filter(({ key }) => key).map(({ key }) => key)
  assert.ok(wayInABrowser.findIndex(({ hasClick }) => hasClick) < wayInABrowser.findIndex(({ key }) => key))
  assert.deepEqual([keys(wayInABrowser), keys(WAY_IN_A_BROWSER).slice(0, 2)], [keys(WAY), ['Tab', 'Enter']])
  // Whoever has a way of their own in a browser goes it.
  const { said } = await trialInTheBrowser({ hasWayOfItsOwn: true })
  assert.deepEqual(said.filter(line => line.startsWith('browser: ')).map(line => line.split(' ')[1]), ['mine', 'closed,'])
})

test('a Mac can take the next Safari instead of its own, and finds the right one of the two', { skip }, async () => {
  const [usual, next] = [undefined, { safari: 'Safari Technology Preview' }].map(options => handsOf('darwin', 'package', options))
  assert.deepEqual(usual.browse('http://127.0.0.1:1/'), ['open', '-a', 'Safari', 'http://127.0.0.1:1/'])
  assert.deepEqual(next.browse('http://127.0.0.1:1/'), ['open', '-a', 'Safari Technology Preview', 'http://127.0.0.1:1/'])
  // A Mac cuts the name of a program after 16 letters, so only its path is sure. Two programs called like that stand for the two browsers.
  const started = ['Safari', 'Safari Technology Preview'].map(name =>
    spawn(process.execPath, ['-e', 'console.log("here"); setTimeout(() => {}, 60_000)'], { argv0: `/Applications/${name}.app/Contents/MacOS/${name}`, stdio: ['ignore', 'pipe', 'ignore'] }))
  try {
    await Promise.all(started.map(({ stdout }) => once(stdout, 'data')))
    const find = ({ browser: [program, ...words] }) => spawnSync(program, words, { encoding: 'utf8' }).stdout.trim().split('\n').map(Number)
    assert.deepEqual([usual, next].map(hands => find(hands).filter(id => started.some(({ pid }) => pid === id))), started.map(({ pid }) => [pid]))
  } finally {
    for (const program of started) program.kill()
  }
})

test('Windows and macOS have hands for every key of the way, and Linux says what it has instead', () => {
  for (const platform of ['win32', 'darwin']) {
    const { press, picture, close, browse, wayInABrowser = WAY_IN_A_BROWSER } = handsOf(platform, 'package')
    for (const { key, hold = 0.09 } of [...WAY, ...wayInABrowser].filter(({ key }) => key)) assert.ok(press(key, hold, 42).join(' ').includes('42'), `${platform}: ${key}`)
    assert.ok(picture('a.png').includes('a.png') && close(42).join(' ').includes('42'))
    assert.equal(browse('http://127.0.0.1:1/', 'profile').at(-1), 'http://127.0.0.1:1/')
  }
  assert.throws(() => handsOf('linux', 'package'), /cargo xtask dist/)
  // What the script asks of Windows is there.
  const windows = readFileSync(new URL('../tools/windows.ps1', import.meta.url), 'utf8')
  for (const action of ['picture', 'press', 'close']) assert.ok(windows.includes(`'${action}' {`), action)
})
