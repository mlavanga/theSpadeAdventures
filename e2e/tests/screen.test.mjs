import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { delimiter, join } from 'node:path'
import test from 'node:test'
import { SCRIPT, canHide } from '../tools/screen.mjs'

/** Only a computer with KDE Plasma has such a screen. */
const ON_THE_SCREEN = { skip: !canHide(), timeout: 60_000 }

/** Gives a test an empty folder that goes with it. */
function within(run) {
  return async () => {
    const folder = mkdtempSync(join(tmpdir(), 'thespade-screen-'))
    try {
      await run(folder)
    } finally {
      rmSync(folder, { recursive: true })
    }
  }
}

/** Every process that was started with the name of this folder. So a test tells its own from those of whoever else opens such a screen. */
function running(folder) {
  const names = (process, file) => {
    try {
      return readFileSync(`/proc/${process}/${file}`, 'latin1').includes(folder)
    } catch {
      return false // it has just ended, or it is not ours
    }
  }
  return readdirSync('/proc').filter(name => /^\d+$/.test(name) && (names(name, 'environ') || names(name, 'cmdline')))
}

test('a window hides only where that is possible, and only once', within(folder => {
  const env = { PATH: ['/nowhere', folder].join(delimiter), WAYLAND_DISPLAY: 'wayland-0' }
  assert.equal(canHide({ platform: 'linux', env }), false, 'neither KDE Plasma nor systemd')
  writeFileSync(join(folder, 'kwin_wayland'), '')
  assert.equal(canHide({ platform: 'linux', env }), false, 'nobody would end what is left on the screen')
  writeFileSync(join(folder, 'systemd-run'), '')
  assert.equal(canHide({ platform: 'linux', env }), true)
  assert.equal(canHide({ platform: 'linux', env: { PATH: env.PATH } }), true, 'also from a console without a screen')
  assert.equal(canHide({ platform: 'linux', env: { ...env, WAYLAND_DISPLAY: 'invisible-4711' } }), false, 'it is there already')
  assert.equal(canHide({ platform: 'darwin', env }), false)
  assert.equal(canHide({ platform: 'win32', env: {} }), false)
}))

test('a script that hides keeps its options, its output and its exit code', ON_THE_SCREEN, within(folder => {
  const script = join(folder, 'script.mjs')
  writeFileSync(script, `import { hide } from ${JSON.stringify(import.meta.resolve('../tools/screen.mjs'))}
    hide()
    console.log(JSON.stringify([process.env.WAYLAND_DISPLAY, ...process.argv.slice(2)]))
    process.exit(7)`)
  const { status, stdout } = spawnSync(process.execPath, [script, '--path', '/a b?c=$d'], { encoding: 'utf8' })
  assert.equal(status, 7)
  const [screen, ...options] = JSON.parse(stdout)
  assert.match(screen, /^invisible-/)
  assert.deepEqual(options, ['--path', '/a b?c=$d'])
}))

test('everything that a command writes on the screen arrives, and where it belongs', ON_THE_SCREEN, within(folder => {
  // Once the script passed it on with `tail`. That looks only now and then when too many files are watched on this computer, as if they were
  // here, and the last lines were lost.
  writeFileSync(join(folder, 'tail'), '#!/bin/sh\nexec /usr/bin/tail ---disable-inotify --sleep-interval=20 "$@"\n', { mode: 0o755 })
  const env = { ...process.env, PATH: `${folder}:${process.env.PATH}` }
  const { status, stdout, stderr } = spawnSync(SCRIPT, ['sh', '-c', 'cat; seq 100000; echo trouble >&2; exit 3'], {
    env, encoding: 'utf8', input: 'the question\n', timeout: 30_000, killSignal: 'SIGKILL',
  })
  assert.equal(status, 3)
  assert.equal(stderr, 'trouble\n')
  const lines = stdout.split('\n')
  assert.deepEqual([lines[0], lines.length, ...lines.slice(-3)], ['the question', 100_002, '99999', '100000', ''])
}))

test('nothing that was started on the screen outlives the command', ON_THE_SCREEN, within(folder => {
  const env = { ...process.env, TMPDIR: folder }
  const witness = spawn('sleep', ['60'], { env, stdio: 'ignore' })
  try {
    const before = running(folder)
    assert.deepEqual(before, [String(witness.pid)])
    // It leaves a program behind that nobody else would end.
    const { status, stdout } = spawnSync(SCRIPT, ['sh', '-c', 'setsid sleep 60 & echo $!'], { env, encoding: 'utf8' })
    assert.equal(status, 0)
    assert.match(stdout, /^\d+\n$/)
    assert.deepEqual(running(folder), before)
    assert.deepEqual(readdirSync(folder), [])
  } finally {
    witness.kill()
  }
}))

test('nor does anything outlive the script when somebody kills that', ON_THE_SCREEN, within(async folder => {
  const env = { ...process.env, TMPDIR: folder }
  const script = spawn(SCRIPT, ['sh', '-c', 'echo there; exec sleep 60'], { env, stdio: ['ignore', 'pipe', 'inherit'] })
  await once(script.stdout, 'data')
  assert.notEqual(running(folder).length, 0)
  script.kill('SIGKILL')
  // Not before the last one that can write there has ended.
  await once(script, 'close')
  assert.deepEqual(running(folder), [])
  assert.deepEqual(readdirSync(folder), [])
}))
