import assert from 'node:assert/strict'
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { WAY, handsOf, tryGame } from '../tools/try-package.mjs'

const skip = process.platform === 'win32'

/** Whoever presses a key or closes the window waits until the game listens, and after a key until it was heard: how busy the computer is does not count. */
const PRESS = 'until [ -e "$1/listens" ]; do sleep 0.02; done; kill -USR2 "$2"; until [ -e "$1/heard-$3" ]; do sleep 0.02; done'
const CLOSE = 'until [ -e "$1/listens" ]; do sleep 0.02; done; kill -TERM "$2"'

/**
 * A game that behaves as told, tried with hands that leave a trace of everything they do. Keys come to it as signals: the second one makes it save. It
 * ends as the real one does when its window is closed.
 */
async function trial(behaviour) {
  // A game that ends by itself is waited for, but no longer than it takes.
  const way = [{ name: 'start', after: 0 }, { name: 'title', after: 0, key: 'Enter' }, { name: 'menu', after: behaviour.endsAtFirstKey ? 60 : 0, key: 'Enter' }, { name: 'forest', after: 0 }]
  const folder = mkdtempSync(join(tmpdir(), 'try-package-'))
  const program = join(folder, 'game')
  writeFileSync(program, `#!${process.execPath}
const { writeFileSync } = require('node:fs')
let keys = 0
process.on('SIGUSR2', () => {
  if (++keys === 2 && ${!behaviour.savesNothing}) writeFileSync(process.env.THESPADE_STORAGE_FOLDER + '/thespade.db', 'saved')
  writeFileSync(${JSON.stringify(folder)} + '/heard-' + keys, '')
  if (${Boolean(behaviour.endsAtFirstKey)}) process.exit(3)
})
process.on('SIGTERM', () => { if (${!behaviour.staysOpen}) process.exit(${behaviour.code ?? 0}) })
console.error(${JSON.stringify(behaviour.says ?? '')})
setInterval(() => {}, 1000)
writeFileSync(${JSON.stringify(folder)} + '/listens', '')
`)
  chmodSync(program, 0o755)
  const said = []
  let presses = 0
  const hands = {
    game: program,
    picture: file => ['touch', file],
    press: (key, hold, id) => ['sh', '-c', PRESS, 'sh', folder, String(id), String(++presses)],
    close: id => ['sh', '-c', CLOSE, 'sh', folder, String(id)],
  }
  try {
    // Whoever waits for a window that never closes waits half a minute, so there the clock runs faster.
    const wrong = await tryGame({ hands, results: folder, patience: behaviour.staysOpen ? 0.05 : 1, say: line => said.push(line), way })
    return { wrong, said, pictures: way.filter(({ name }, i) => existsSync(join(folder, `0${i + 1}-${name}.png`))).length }
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
}

test('a package that starts, saves and closes passes, and the busy sound card is excused', { skip }, async () => {
  const says = '\u001b[2m2026-12-27T15:42:22Z\u001b[0m \u001b[31mERROR\u001b[0m \u001b[2mrodio::stream\u001b[0m: audio stream error: Buffer underrun'
  const { wrong, said, pictures } = await trial({ says })
  assert.deepEqual([wrong, pictures], [[], 4], said.join('\n'))
})

test('whatever goes wrong with a package is named', { skip }, async () => {
  const cases = [
    [{ endsAtFirstKey: true }, /ended by itself after \d+ s with exit code 3/],
    [{ savesNothing: true }, /has saved nothing/],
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

test('Windows and macOS have hands for every key of the way, and Linux says what it has instead', () => {
  for (const platform of ['win32', 'darwin']) {
    const { press, picture, close } = handsOf(platform, 'package')
    for (const { key, hold = 0.09 } of WAY.filter(({ key }) => key)) assert.ok(press(key, hold, 42).join(' ').includes('42'), `${platform}: ${key}`)
    assert.ok(picture('a.png').includes('a.png') && close(42).join(' ').includes('42'))
  }
  assert.throws(() => handsOf('linux', 'package'), /cargo xtask dist/)
  // What the script asks of Windows is there.
  const windows = readFileSync(new URL('../tools/windows.ps1', import.meta.url), 'utf8')
  for (const action of ['picture', 'press', 'close']) assert.ok(windows.includes(`'${action}' {`), action)
})
