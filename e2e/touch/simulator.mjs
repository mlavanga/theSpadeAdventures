// The app in the simulator of a Mac, held by fingers: touches go through its test hooks (crates/app/src/hooks.rs). An app there is a program of the
// Mac, so it listens at a port of the Mac and writes its pictures on the disk of the Mac. The same driver as `playInApp` of app.mjs, only without a
// back key, which these devices do not have.
import { execFile, spawn } from 'node:child_process'
import { appendFileSync, existsSync, readFileSync, rmSync, statSync } from 'node:fs'
import { createServer } from 'node:net'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { setTimeout as sleep } from 'node:timers/promises'
import { promisify } from 'node:util'
import { Fingers } from '../play/touch.mjs'
import { APP } from './phone/adb.mjs'
import { Game } from './phone/game.mjs'

/** The program in the app (xtask/src/ios.rs). The log calls it so. */
const PROGRAM = 'TheSpade'
/** Somebody has to be in front when the game is not: the settings of the device. */
const ANOTHER_APP = 'com.apple.Preferences'
/**
 * Seconds for an app to come to the front. The first time, also one of Apple's own takes more than a minute on a free Mac of GitHub (run 52576793201), and once the whole
 * simulator of an iPad stood still for four minutes, while the game in it went on (run 52599294759).
 */
const OPEN_S = 420
/** Seconds for a picture of the device. On such a Mac it takes up to 20, or the simulator never gives one. */
const PICTURE_S = 30
/** Seconds until the game answers after its start. A Mac that has never drawn it prepares all its shaders first. */
const START_S = 300

/** The remote control of the simulator, which comes with Xcode. */
export const simctl = {
  async run(words, { seconds = 60, env = {} } = {}) {
    const options = { timeout: seconds * 1000, maxBuffer: 1 << 26, env: { ...process.env, ...env } }
    try {
      return (await promisify(execFile)('xcrun', ['simctl', ...words], options)).stdout
    } catch (error) {
      const why = error.killed ? `no end after ${seconds} s` : (error.stderr || error.message).trim()
      throw new Error(`simctl ${words[0]}: ${why}`)
    }
  },
  /** Something that goes on until `stop()`, line by line. */
  follow(words, onLine) {
    const child = spawn('xcrun', ['simctl', ...words], { stdio: ['ignore', 'pipe', 'ignore'] })
    child.on('error', error => onLine(`no log: ${error.message}`))
    createInterface({ input: child.stdout }).on('line', onLine)
    return { stop: () => child.kill('SIGTERM') }
  },
}

/**
 * The first device with this name, or with a name that begins so, or with this number, in the newest iOS that has one. `list` is the answer to
 * `simctl list devices available --json`.
 */
export function choose(list, wish) {
  const systems = Object.entries(list.devices).flatMap(([name, devices]) => {
    const version = /\.iOS-([\d-]+)$/.exec(name)?.[1].split('-').map(Number)
    return version ? [{ version, devices }] : []
  }).sort((a, b) => b.version[0] - a.version[0] || (b.version[1] ?? 0) - (a.version[1] ?? 0) || (b.version[2] ?? 0) - (a.version[2] ?? 0))
  for (const { version, devices } of systems) {
    const device = devices.find(({ name, udid }) => [name, udid].includes(wish)) ?? devices.find(({ name }) => name.startsWith(wish))
    if (device) return { udid: device.udid, name: device.name, system: `iOS ${version.join('.')}` }
  }
  const names = systems.flatMap(({ version, devices }) => devices.map(({ name }) => `${name} (iOS ${version.join('.')})`))
  throw new Error(`the simulator has no ${wish}. It has: ${names.join(', ') || 'nothing at all'}`)
}

/** A port that nobody uses at this moment. */
const freePort = () => new Promise((done, fail) => {
  const probe = createServer().on('error', fail).listen(0, '127.0.0.1', () => {
    const { port } = probe.address()
    probe.close(() => done(port))
  })
})

/** The game writes its picture on its own time. */
async function isWritten(file) {
  for (let size = -1, tries = 0; tries < 200; tries++) {
    await sleep(100)
    const now = existsSync(file) ? statSync(file).size : 0
    if (now > 0 && now === size) return
    size = now
  }
  throw new Error(`the game has made no picture ${file}`)
}

/**
 * Starts the device whose name begins with `device`, installs `app` there and opens it like a new player: without a saved game. Everything that the
 * app says goes into `folder`.
 */
export async function playInSimulator({ app, device, folder, say = () => {}, control = simctl }) {
  if (!existsSync(app)) throw new Error(`${app} is missing. cargo xtask ios --simulator builds it`)
  const { udid, name, system } = choose(JSON.parse(await control.run(['list', 'devices', 'available', '--json'])), device)
  const game = new Game(null, await freePort())
  const errors = []
  const messages = []
  /** What the program writes itself, one file for every start. Only the reason of a crash stands there. */
  const words = []
  let pid = null
  let isEnding = false

  /** The app is a process of the Mac. Whoever does not know its number believes in it. */
  const isAlive = async () => { try { return pid === null || process.kill(pid, 0) } catch (error) { return error.code === 'EPERM' } }
  /** Brings the app to the front, and starts it if it is not there: with the same port each time. */
  const open = async (...options) => {
    const env = { SIMCTL_CHILD_THESPADE_PORT: String(game.port) }
    const answer = await control.run(['launch', ...options, udid, APP], { seconds: OPEN_S, env })
    pid = Number(/\badventures: (\d+)/.exec(answer)?.[1]) || null
    if (!game.isOpen) await game.reach(START_S, isAlive)
  }
  const start = () => {
    words.push(join(folder, `program-${words.length + 1}.txt`))
    return open(`--stderr=${words.at(-1)}`)
  }
  const end = async () => {
    if (!await isAlive()) errors.push('the app has ended by itself')
    isEnding = true
    game.close()
    await control.run(['terminate', udid, APP]).catch(() => {})
    pid = null
    await sleep(1000)
    isEnding = false
  }

  say(`${name} with ${system} starts, which may take minutes for the first time`)
  await control.run(['bootstatus', udid, '-b'], { seconds: 900 })
  const what = ['spawn', udid, 'log', 'stream', '--level', 'info', '--style', 'compact', '--predicate', `process == "${PROGRAM}"`]
  const log = control.follow(what, line => {
    messages.push(line)
    appendFileSync(join(folder, 'log.txt'), `${line}\n`)
    if (line.includes('panicked at') && !isEnding) errors.push(line)
  })
  const giveBack = async () => {
    await end()
    log.stop()
    for (const file of words.filter(file => existsSync(file))) {
      errors.push(...readFileSync(file, 'utf8').split('\n').filter(line => line.includes('panicked at')))
    }
    // Two of them at the same time are too much for a small Mac.
    await control.run(['shutdown', udid]).catch(() => {})
  }
  try {
    await control.run(['uninstall', udid, APP]).catch(() => {})
    await control.run(['install', udid, app], { seconds: 300 })
    // Its first time takes longest, so it comes while no game is drawing. Whether it works, the step with the home key tells.
    await control.run(['launch', udid, ANOTHER_APP], { seconds: OPEN_S }).catch(error => say(`${ANOTHER_APP} has not opened yet: ${error.message}`))
    await start()
  } catch (error) {
    await giveBack()
    // Nobody gets to see `errors` then, and they know more.
    throw new Error([...new Set([error.message, ...errors])].join('. '))
  }

  const nobody = what => async () => { throw new Error(`nobody has a ${what} here`) }
  const send = (...orders) => game.send(...orders)
  const state = () => (game.isOpen ? game.state().catch(() => null) : Promise.resolve(null))
  const order = async command => {
    const [answer] = await send(command)
    if (!answer.ok) throw new Error(`${Object.keys(command)}: ${answer.error}`)
  }
  return {
    version: `the app on ${name} with ${system} in the simulator`, errors, messages, Player: Fingers, state, send,
    touch: (id, phase, x, y) => order({ touch: [id, phase, x, y] }),
    key: nobody('keyboard'), pointer: nobody('mouse'), button: nobody('mouse'), wheel: nobody('mouse'),
    /** Two pictures: what the game draws, and beside it what the device shows, with bars and messages of the system. That one lies on its side. */
    async picture(file) {
      rmSync(file, { force: true })
      const ofGame = async () => { await order({ picture: file }); await isWritten(file) }
      const ofDevice = () => control.run(['io', udid, 'screenshot', '--type=png', file.replace(/\.png$/, '-screen.png')], { seconds: PICTURE_S })
      const failed = (await Promise.allSettled([ofGame(), ofDevice()])).filter(({ reason }) => reason)
      if (failed.length) throw new Error(failed.map(({ reason }) => reason.message).join('; '))
    },
    home: () => control.run(['launch', udid, ANOTHER_APP], { seconds: OPEN_S }),
    isAlive,
    /** Only then it draws. */
    async isInFront() {
      const before = await state()
      await sleep(500)
      const after = await state()
      return Boolean(before && after) && after.frame > before.frame
    },
    comeBack: () => open(),
    async restart() {
      await end()
      await start()
    },
    close: giveBack,
  }
}
