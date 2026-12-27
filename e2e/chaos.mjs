// Plays one game like somebody who means it harm (plan section 9, M7): keys mashed by dice, windows of every size, a page that loses the focus,
// a server that goes away and comes back, and a page that is loaded again.
//
//   tools/invisible.sh node e2e/chaos.mjs --seed 1 --minutes 1
//
// In real Chrome, with real events of keyboard and mouse. Like e2e/play.mjs it leaves a picture and the state after every step and one
// report.json, all of them in <out>/chrome/, and besides log.txt: every deed of the dice and every line of the console with its second, and at the
// end what the server has said. In every step the game has to go on, keep its graphics card, and report no error. A request in vain is one as
// well, except while the server is away.
import { appendFileSync, existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { playInChrome } from './chaos/driver.mjs'
import { sortLines } from './chaos/helpers.mjs'
import { STEPS } from './chaos/steps.mjs'
import { startServer } from './play/drivers.mjs'
import { brief, failureOf } from './play/helpers.mjs'
import { textsIn } from './play/language.mjs'
import { Player } from './play/player.mjs'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const exe = process.platform === 'win32' ? '.exe' : ''
const names = STEPS.map(({ name }) => name)
const USAGE = `Usage: node e2e/chaos.mjs [options]
  --seed N            what the dice of the mashing begin with: the same number presses the same keys in the same order (default: 1)
  --minutes N         so long keys and mouse are mashed (default: 1)
  --hero ID           ambra, toro, iara or zeno (default: zeno)
  --web FOLDER        website with the test hooks (default: dist/e2e)
  --server PROGRAM    thespade-server (default: the release build)
  --until STEP        stop after this step
  --only STEP,STEP    of the steps after the first saved game only these. In their order:
                      ${names.slice(names.indexOf('save') + 1).join(', ')}
  --patience N        every limit N times as long, for slow computers (default: 1)
  --out FOLDER        default: artifacts/chaos`

const { values: options } = parseArgs({
  options: {
    seed: { type: 'string', default: '1' }, minutes: { type: 'string', default: '1' }, hero: { type: 'string', default: 'zeno' },
    web: { type: 'string', default: join(ROOT, 'dist/e2e') },
    server: { type: 'string', default: join(ROOT, `target/release/thespade-server${exe}`) },
    until: { type: 'string' }, only: { type: 'string' }, patience: { type: 'string', default: '1' },
    out: { type: 'string', default: join(ROOT, 'artifacts/chaos') }, help: { type: 'boolean', default: false },
  },
})
if (options.help) {
  console.log(USAGE)
  process.exit(0)
}
const [seed, minutes, patience] = ['seed', 'minutes', 'patience'].map(name => Number(options[name]))
if (!Number.isInteger(seed) || seed < 0) throw new Error(`--seed ${options.seed} is not a whole number`)
if (!(minutes > 0)) throw new Error(`--minutes ${options.minutes} is not a number above 0`)
if (!(patience > 0)) throw new Error(`--patience ${options.patience} is not a number above 0`)
const only = options.only?.split(',')
const unknown = [options.until, ...(only ?? [])].filter(wanted => wanted && !names.includes(wanted))
if (unknown.length) throw new Error(`no step ${unknown.join(', ')}; there are ${names.join(', ')}`)
if (!existsSync(join(options.web, 'index.html'))) throw new Error(`${options.web} has no website. cargo xtask e2e builds it`)
const isWanted = (name, index) => !only || index <= names.indexOf('save') || only.includes(name)

/** A new screen comes out from behind a black curtain, of which the game does not tell. After so many pictures it is open (e2e/play.mjs). */
const CURTAIN_FRAMES = 180

const { hero } = options
const folder = join(resolve(options.out), 'chrome')
rmSync(folder, { recursive: true, force: true })
mkdirSync(folder, { recursive: true })
const began = Date.now()
const log = line => appendFileSync(join(folder, 'log.txt'), `${((Date.now() - began) / 1000).toFixed(3).padStart(8)} ${line}\n`)

const report = {
  player: 'chrome', hero, language: 'it', patience, seed, minutes, version: null, started: new Date().toISOString(), ok: false, steps: [], errors: [],
  expected: [], remarks: [], messages: [],
}
const lines = []
/** When the server was away: `{ from, to }`, and `to` is null as long as it is. */
const outages = []
const told = ({ type, text, url }) => `${type}: ${text}${url && type === 'error' ? ` (${url})` : ''}`

/** The game's own server, and what the steps do with it. */
async function open() {
  const own = await startServer({ program: options.server, web: options.web, folder })
  log(`the server is at ${own.url}`)
  return {
    url: own.url, messages: own.messages, end: own.stop,
    async stop() {
      outages.push({ from: Date.now(), to: null })
      await own.stop()
      if (await fetch(own.url).then(() => true, () => false)) throw new Error('the server still answers, so this proves nothing')
      log('the server is gone')
    },
    async start() {
      if (outages.at(-1)?.to !== null) throw new Error('the server was not away')
      await own.restart()
      outages.at(-1).to = Date.now()
      log('the server is there again')
    },
    /** The saved game as another device would get it, or null. */
    async saved() {
      const answer = await fetch(new URL('api/save', own.url))
      if (!answer.ok) throw new Error(`the server hands out no saved game: ${answer.status}`)
      return answer.status === 204 ? null : (await answer.json()).content
    },
  }
}

console.log(`\nchrome, ${hero}, seed ${seed}, mashing for ${minutes} min${patience === 1 ? '' : `, every limit ${patience} times as long`}`)
let server = null
let driver = null
try {
  server = await open()
  driver = await playInChrome({
    url: server.url,
    onLine: line => {
      lines.push({ at: Date.now(), ...line })
      log(`console: ${told(line)}`)
    },
  })
  report.version = driver.version
  const player = new Player(driver, textsIn('it'), patience)
  player.language = 'it'
  let isStopped = false
  for (const [index, step] of STEPS.entries()) {
    if (!isWanted(step.name, index)) continue
    const { name, about } = step
    const entry = { name, about, ok: false, result: 'not reached', seconds: null, reason: null, note: '', notes: [], frames: null }
    report.steps.push(entry)
    const state = isStopped ? null : await player.look().catch(() => player.state)
    if (isStopped || (step.screen && !(state && step.screen(state)))) {
      entry.reason = isStopped ? 'an earlier step did not get here' : `the game is not where this step begins: ${brief(state)}`
      console.log(`  -  ${step.name.padEnd(13)} not reached. ${entry.reason}`)
      continue
    }
    log(`--- ${step.name}: ${step.about}`)
    const start = Date.now()
    const visits = driver.visits.length
    const file = join(folder, `${String(index + 1).padStart(2, '0')}-${step.name}`)
    player.notes = entry.notes
    const picture = name => driver.picture(`${file}-${name}.png`).catch(error => entry.notes.push(`no picture ${name}: ${error.message}`))
    try {
      await step.play(player, { hero, seed, minutes, server, picture, log })
      // Whatever happened: the page still draws, has its graphics card, and has not begun anew by itself, as it does after an accident.
      const { frame } = await player.look()
      await player.until('more frames', now => now.frame > frame + 10, { seconds: 10 })
      if ((await driver.view()).isLost) throw new Error('the page has lost its graphics card')
      const loads = driver.visits.length - visits
      if (loads !== (step.loads ?? 0)) throw new Error(`the page was loaded ${loads} times: ${driver.visits.join(', ')}`)
      entry.result = 'passed'
    } catch (error) {
      entry.result = 'failed'
      entry.reason = error.message
      await driver.picture(`${file}-failed.png`).catch(() => {})
    }
    entry.seconds = Number(((Date.now() - start) / 1000).toFixed(1))
    await player.letGoOfEverything().catch(() => {})
    await player.look().catch(error => {
      // It may also stop right after it has shown what the step waited for.
      entry.result = 'failed'
      entry.reason ??= error.message
    })
    const isNew = !state || player.state?.screen !== state.screen || player.state.frame < state.frame
    entry.frames = isNew ? null : player.state.frame - state.frame
    if (entry.result === 'passed' && isNew) {
      const { frame } = player.state
      await player.until('the curtain to open', now => now.frame > frame + CURTAIN_FRAMES).catch(error => entry.notes.push(error.message))
    }
    writeFileSync(`${file}.json`, JSON.stringify(player.state, null, 1))
    await driver.picture(`${file}.png`).catch(error => entry.notes.push(`no picture: ${error.message}`))
    const { faults } = sortLines(lines.filter(({ at }) => at >= start), outages)
    if (faults.length) {
      entry.result = 'failed'
      entry.reason ??= `the page reports ${faults.length} errors, the first one: ${told(faults[0]).slice(0, 300)}`
    }
    entry.ok = entry.result === 'passed'
    entry.note = entry.notes.join('; ')
    log(`--- ${step.name}: ${entry.result} after ${entry.seconds} s. ${entry.reason ?? ''}`)
    const ending = `${entry.reason ? `. ${entry.reason}` : ''}${entry.note && ` (${entry.note})`}`
    console.log(`  ${entry.ok ? 'ok' : 'NO'} ${step.name.padEnd(13)} ${entry.seconds} s${ending}`)
    if (step.name === options.until) break
    // Before the forest every step needs the one before it, and a game that has stopped does not come back.
    if (entry.result === 'failed' && (!player.state?.hero || failureOf(player.state) !== null)) isStopped = true
  }
} catch (error) {
  const nothing = { seconds: null, note: '', notes: [], frames: null }
  report.steps.push({ name: 'start', about: 'the game opens', ok: false, result: 'failed', reason: error.message, ...nothing })
  console.log(`  NO start: ${error.message}`)
} finally {
  await driver?.close().catch(error => report.errors.push(`closing: ${error.message}`))
  await server?.end()
}
const { faults, expected, remarks } = sortLines(lines, outages)
const each = lines => [...new Set(lines.map(told))]
report.errors.push(...each(faults))
report.expected = each(expected)
report.remarks = each(remarks)
report.messages = lines.map(told).slice(-200)
for (const line of server?.messages ?? []) log(`server: ${line}`)
for (const error of report.errors.slice(0, 5)) console.log(`  error: ${error.slice(0, 300)}`)
if (expected.length) console.log(`  ${expected.length} lines about saving while the server was away, as expected`)
// Not a reason to fail, but worth a look
for (const remark of report.remarks.slice(0, 5)) console.log(`  the page remarks: ${remark.slice(0, 300)}`)
report.ok = report.errors.length === 0 && report.steps.length > 0 && report.steps.every(({ ok }) => ok)
writeFileSync(join(folder, 'report.json'), JSON.stringify(report, null, 2))
console.log(`  ${report.ok ? 'everything passed' : 'NOT everything passed'}: ${join(folder, 'report.json')}`)
process.exit(report.ok ? 0 : 1)
