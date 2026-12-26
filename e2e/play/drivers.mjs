// Ways to hold the same game: a page in a real browser, with real events of keyboard and pointer, and the desktop program, which takes the
// same things as commands on its standard input (crates/app/src/hooks.rs lists them). webkit.mjs has a third one for a browser that takes no
// orders from outside. A driver knows nothing about the game.
//
//   state()            what the game says about itself, or null while it cannot answer
//   send(...orders)    commands of the test hooks, answered in the same order
//   sound()            states of the page's sound: ['running'] once it can be heard. Only in browsers, like isSecure
//   key(code, isDown)  a key by its position: Enter, Tab, ShiftLeft, KeyW ...
//   pointer(x, y), button('left' | 'right', isDown), wheel(notches)
//   picture(file), restart(), close(), version, errors
//   loseGraphics()     takes the graphics card away from the page. Only in browsers
import { spawn } from 'node:child_process'
import { existsSync, linkSync, mkdirSync, readFileSync, rmSync, statSync } from 'node:fs'
import { createServer } from 'node:net'
import { basename, dirname, join } from 'node:path'
import { createInterface } from 'node:readline'
import { setTimeout as sleep } from 'node:timers/promises'
import { openBrowser } from '../tools/browser.mjs'
import { checksum } from './helpers.mjs'
import { playInWebKit } from './webkit.mjs'

/** Whatever was started here ends with this script, even if somebody stops it. The browser takes care of itself. */
const started = new Set()
process.on('exit', () => { for (const child of started) child.kill('SIGKILL') })
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.once(signal, () => process.exit(1))

function run(program, options, more) {
  const child = spawn(program, options, more)
  started.add(child)
  child.once('exit', () => started.delete(child))
  return child
}

/** A line without the colours for a terminal. */
const plain = line => line.replace(/\x1b\[[\d;]*m/g, '')

/** Longest time for one answer. A game that says nothing for so long hangs, even on a slow computer that does other things as well. */
const ANSWER_MS = 60_000

/** Runs in the page before the game and remembers its sound, because nobody can listen from outside. */
function watch() {
  // Firefox runs it twice in the same page after a restart.
  if ('__sound' in window) return
  const contexts = []
  window.AudioContext = class extends window.AudioContext {
    constructor(...options) {
      super(...options)
      contexts.push(this)
    }
  }
  Object.defineProperty(window, '__sound', { get: () => contexts.map(({ state }) => state) })
}

export async function playInBrowser({ name, url, window }) {
  if (name === 'webkit') return playInWebKit({ url, window, watch })
  if (name === 'touch') return (await import('./touch.mjs')).playByTouch({ url, window, watch })
  // Sound has to wait for a key or a click of the player, as it does for everybody.
  const { page, isFirefox, version, close } = await openBrowser(name, { ...window, isSoundFree: false })
  await (isFirefox ? page.evaluateOnNewDocument(watch) : page.addInitScript(watch))
  const errors = []
  const messages = []
  page.on('pageerror', error => {
    // Firefox raises this one because of `watch`, a tenth of a second after its start and before there is a game.
    if (!isFirefox || !String(error).includes('Permission denied to access property "length"')) errors.push(String(error))
  })
  page.on('console', message => messages.push(plain(`${message.type()}: ${message.text()}`)))
  await page.goto(url, { timeout: 60_000 })
  return {
    version, errors, messages,
    // While the page is loading there is nothing to ask.
    state: () => page.evaluate(() => window.__thespade?.state() ?? null).catch(() => null),
    send: (...orders) => page.evaluate(
      orders => orders.map(order => JSON.parse(window.__thespade.command(JSON.stringify(order)))), orders),
    sound: () => page.evaluate(() => window.__sound),
    isSecure: () => page.evaluate(() => window.isSecureContext),
    key: (code, isDown) => page.keyboard[isDown ? 'down' : 'up'](code),
    pointer: (x, y) => page.mouse.move(x, y),
    button: (button, isDown) => page.mouse[isDown ? 'down' : 'up']({ button }),
    wheel: notches => (isFirefox ? page.mouse.wheel({ deltaY: notches * -100 }) : page.mouse.wheel(0, notches * -100)),
    picture: file => page.screenshot({ path: file }),
    // As after a new driver or a long sleep of the computer.
    loseGraphics: () => page.evaluate(
      () => document.getElementById('game').getContext('webgl2').getExtension('WEBGL_lose_context').loseContext()),
    restart: () => page.reload({ timeout: 60_000 }),
    close,
  }
}

/** `data` is the folder for the saved game, so that the player's own one stays as it is. */
export async function playOnDesktop({ program, data }) {
  const how = 'Build it: cargo build -p thespade --features testhooks'
  if (!existsSync(program)) throw new Error(`${program} is missing. ${how}`)
  // Without the hooks it would start and never answer. One of their messages gives them away.
  if (!readFileSync(program).includes('nobody to strike')) throw new Error(`${program} has been built without its test hooks. ${how}`)
  mkdirSync(data, { recursive: true })
  // Somebody may build it again meanwhile, perhaps without the hooks. This name keeps the program that has just been looked at.
  const played = join(dirname(program), `played-${process.pid}-${basename(program)}`)
  rmSync(played, { force: true })
  linkSync(program, played)
  const errors = []
  const messages = []
  let child = null
  let waiting = []

  function start() {
    child = run(played, ['--remote'], { env: { ...process.env, THESPADE_STORAGE_FOLDER: data }, stdio: ['pipe', 'pipe', 'pipe'] })
    child.on('error', error => errors.push(String(error)))
    child.stdin.on('error', () => {}) // The program is gone; whoever waits for an answer hears of it below.
    createInterface({ input: child.stderr }).on('line', line => {
      messages.push(plain(line))
      if (line.includes('panicked at')) errors.push(plain(line))
    })
    // Every command gets one line. Whatever else a library prints is no answer.
    createInterface({ input: child.stdout }).on('line', line => {
      if (line.startsWith('{')) waiting.shift()?.(JSON.parse(line))
      else messages.push(line)
    })
    child.on('exit', code => {
      if (code) errors.push(`the program ended with ${code}`)
      for (const answer of waiting.splice(0)) answer({ ok: false, error: 'the program has ended' })
    })
  }

  function send(...orders) {
    const answers = orders.map(() => new Promise((done, fail) => {
      const timer = setTimeout(() => fail(new Error(`no answer within ${ANSWER_MS / 1000} s`)), ANSWER_MS)
      waiting.push(answer => { clearTimeout(timer); done(answer) })
    }))
    if (child.exitCode !== null) for (const answer of waiting.splice(0)) answer({ ok: false, error: 'the program has ended' })
    else child.stdin.write(orders.map(order => `${JSON.stringify(order)}\n`).join(''))
    return Promise.all(answers)
  }

  async function stop() {
    if (child.exitCode !== null) return
    const ended = new Promise(done => child.once('exit', done))
    send({ exit: true }).catch(() => {}) // Whoever does not answer is stopped below.
    if (await Promise.race([ended.then(() => false), sleep(20_000, true)])) child.kill('SIGKILL')
  }

  start()
  return {
    version: `desktop program on ${process.platform}`, errors, messages, send,
    // Whoever asks decides how long he waits, so a slow answer is no error here.
    state: () => send({ state: true }).then(([answer]) => answer.state ?? null, () => null),
    key: (code, isDown) => send({ key: [code, isDown] }),
    pointer: (x, y) => send({ pointer: [x, y] }),
    button: (button, isDown) => send({ button: [button, isDown] }),
    wheel: notches => send({ wheel: notches }),
    async picture(file) {
      rmSync(file, { force: true })
      await send({ picture: file })
      // The program writes it on its own time.
      for (let size = -1, tries = 0; tries < 100; tries++) {
        await sleep(100)
        const now = existsSync(file) ? statSync(file).size : 0
        if (now > 0 && now === size) return
        size = now
      }
      throw new Error(`no picture ${file}`)
    },
    async restart() {
      await stop()
      waiting = []
      start()
    },
    async close() {
      await stop()
      rmSync(played, { force: true })
    },
  }
}

/** The game's own server with a saved game and a configuration of its own, on a free port. */
export async function startServer({ program, web, folder }) {
  if (!existsSync(program)) throw new Error(`${program} is missing. Build it: cargo build --release -p thespade-server`)
  const port = await new Promise(done => {
    const probe = createServer().listen(0, '127.0.0.1', () => {
      const { port } = probe.address()
      probe.close(() => done(port))
    })
  })
  const url = `http://localhost:${port}/`
  const messages = []
  let child = null
  async function start() {
    child = run(program, ['--web', web, '--data', join(folder, 'data'), '--config', join(folder, 'thespade.toml'), '--port', String(port)])
    for (const stream of [child.stdout, child.stderr]) createInterface({ input: stream }).on('line', line => messages.push(line))
    for (let tries = 0; tries < 100 && child.exitCode === null; tries++) {
      if (await fetch(url).then(answer => answer.ok, () => false)) return
      await sleep(100)
    }
    throw new Error(`the server does not answer at ${url}. ${messages.slice(-5).join(' | ')}`)
  }
  async function stop() {
    if (child.exitCode !== null) return
    const ended = new Promise(done => child.once('exit', done))
    child.kill('SIGINT') // Ctrl+C. Windows ends the program at once instead.
    if (await Promise.race([ended.then(() => false), sleep(10_000, true)])) child.kill('SIGKILL')
  }
  /** What another device does while somebody plays here: it saves a game, made by `change` from the one that is there. */
  async function saveElsewhere(change) {
    const slot = new URL('api/save', url)
    const answer = await fetch(slot)
    const { version, content } = await answer.json()
    const game = JSON.stringify(change(content))
    const body = `{"version":${version},"checksum":"${checksum(version, game)}","content":${game}}`
    const { ok, status } = await fetch(slot, { method: 'PUT', headers: { 'if-match': answer.headers.get('etag') }, body })
    if (!ok) throw new Error(`the server refuses the game of the other device: ${status}`)
  }
  await start()
  return { url, messages, stop, saveElsewhere, restart: async () => { await stop(); await start() } }
}
