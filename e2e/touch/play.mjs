// Plays the game by touch alone, step by step (steps.mjs): in Chrome as it is on the screen of a phone or a tablet, or in the app.
//
//   tools/invisible.sh node e2e/touch/play.mjs                                  in Chrome, on all three screens
//   e2e/touch/emulator.sh node e2e/touch/play.mjs --app dist/TheSpade-android-emulator.apk --screen phone,tablet
//   node e2e/touch/play.mjs --app dist/ios-simulator/TheSpade.app                on a Mac, in the simulator for iPhone and iPad
//   tools/invisible.sh node e2e/touch/play.mjs --program target/debug/thespade  the desktop program, which is built much faster than all those
//
// Each screen gets a folder: a picture and the state after every step, what hero and fingers did in which second, and one report.json. A run has
// not passed if a step has not, or if the game reports an error in its log.
import { existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { playInBrowser, playOnDesktop, startServer } from '../play/drivers.mjs'
import { brief, complaintsOf, failureOf } from '../play/helpers.mjs'
import { LOCALES, textsIn } from '../play/language.mjs'
import { SEEN_FRAMES } from '../play/player.mjs'
import { Fingers, SCREENS, screenOf } from '../play/touch.mjs'
import { playInApp } from './app.mjs'
import { playInSimulator } from './simulator.mjs'
import { TRIAL } from './steps.mjs'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..')
const exe = process.platform === 'win32' ? '.exe' : ''
const USAGE = `Usage: node e2e/touch/play.mjs [options]
  --screen NAME,NAME  ${Object.entries(SCREENS).map(([name, { size, density }]) => `${name} (${size.join(' x ')}, density ${density})`).join(', ')}
                      (default: all of them), or any other as 844x390x3
  --density N         another density for all of them: with 1 a slow computer has much less to draw, and every place stays the same
  --web FOLDER        website with the test hooks (default: dist/e2e)
  --server PROGRAM    thespade-server (default: the release build)
  --app FILE          not in Chrome: this app with test hooks, installed on a device. TheSpade.app runs in the simulator of a Mac
  --device NUMBER     which one, as "adb devices" names it (default: emulator-5554). On a real phone the screen stays as it is.
                      In the simulator: NAME,NAME, with which their names begin (default: iPhone,iPad). They replace --screen
  --program FILE      not in Chrome: this desktop program with the feature testhooks. Its window is 1280 x 720, which is a tablet to it
  --hero ID           ambra, toro, iara or zeno (default: another one on every screen)
  --language CODE     ${Object.keys(LOCALES).join(', ')}: what Chrome asks for and the game then speaks (default: it)
  --until STEP        stop after this step
  --only STEP,STEP    leave out all other steps; there are: ${TRIAL.map(({ name }) => name).join(', ')}
  --patience N        every limit N times as long (default: 1, in the app 4)
  --out FOLDER        default: artifacts/touch`

const { values: options } = parseArgs({
  options: {
    screen: { type: 'string', default: Object.keys(SCREENS).join(',') }, density: { type: 'string' }, web: { type: 'string', default: join(ROOT, 'dist/e2e') },
    server: { type: 'string', default: join(ROOT, `target/release/thespade-server${exe}`) }, app: { type: 'string' },
    program: { type: 'string' }, device: { type: 'string' }, hero: { type: 'string' },
    language: { type: 'string', default: 'it' }, until: { type: 'string' }, only: { type: 'string' },
    patience: { type: 'string' }, out: { type: 'string', default: join(ROOT, 'artifacts/touch') }, help: { type: 'boolean', default: false },
  },
})
if (options.help) { console.log(USAGE); process.exit(0) }
const stop = text => { console.error(text); process.exit(2) }
const isInSimulator = Boolean(options.app) && resolve(options.app).endsWith('.app')
const screens = options.program ? ['window'] : (isInSimulator ? options.device ?? 'iPhone,iPad' : options.screen).split(',')
const only = options.only?.split(',')
const unknown = options.program || isInSimulator ? [] : screens.filter(name => !screenOf(name))
if (unknown.length) stop(`no screen ${unknown.join(', ')}; there are ${Object.keys(SCREENS).join(', ')}`)
const missing = [options.until, ...(only ?? [])].filter(wanted => wanted && !TRIAL.some(({ name }) => name === wanted))
if (missing.length) stop(`no step ${missing.join(', ')}; there are ${TRIAL.map(({ name }) => name).join(', ')}`)
const patience = Number(options.patience ?? (options.app ? 4 : 1))
if (!(patience > 0)) stop(`--patience ${options.patience} is not a number above 0`)
const asked = options.density === undefined ? null : Number(options.density)
if (asked !== null && !(asked > 0)) stop(`--density ${options.density} is not a number above 0`)
if (!options.app && !options.program && !existsSync(join(options.web, 'index.html'))) stop(`${options.web} has no website. cargo xtask e2e builds it`)

const { language } = options
const texts = textsIn(language)
if (language !== 'it' && (options.app || options.program)) stop('--language is for Chrome: with test hooks every other program speaks Italian')
/** Every hero gets played by somebody. */
const HEROES = { phone: 'ambra', tablet: 'toro', small: 'iara', window: 'zeno', iPhone: 'ambra', iPad: 'toro' }

async function open(name, folder) {
  if (options.program) {
    const driver = await playOnDesktop({ program: resolve(options.program), data: join(folder, 'data') })
    const touch = (id, phase, x, y) => driver.send({ touch: [id, phase, x, y] })
    return { driver: { ...driver, touch, Player: Fingers }, stop: () => {} }
  }
  if (isInSimulator) {
    const driver = await playInSimulator({ app: resolve(options.app), device: name, folder, say: console.log })
    return { driver, stop: () => {} }
  }
  const { size: [width, height], pixels, density } = screenOf(name)
  if (options.app) {
    const driver = await playInApp({ app: resolve(options.app), serial: options.device ?? 'emulator-5554', pixels, density, say: console.log })
    return { driver, stop: () => {} }
  }
  const server = await startServer({ program: options.server, web: options.web, folder })
  try {
    const driver = await playInBrowser({ name: 'touch', url: server.url, window: { width, height, density: asked ?? density, locale: LOCALES[language] } })
    return { driver, stop: server.stop, saveElsewhere: server.saveElsewhere }
  } catch (error) {
    await server.stop()
    throw error
  }
}

async function play(name) {
  const folder = join(resolve(options.out), [options.app && 'app', name.replaceAll(' ', '-'), language !== 'it' && language].filter(Boolean).join('-'))
  rmSync(folder, { recursive: true, force: true })
  mkdirSync(folder, { recursive: true })
  const hero = options.hero ?? HEROES[name] ?? 'zeno'
  const report = { player: `touch, ${name}`, hero, version: null, started: new Date().toISOString(), ok: false, steps: [], errors: [], messages: [] }
  const extension = options.app || options.program ? 'png' : 'jpg'
  console.log(`\n${options.app ? 'app, ' : ''}${name}, ${hero}${language === 'it' ? '' : `, ${language}`}`)
  let opened = null
  try {
    opened = await open(name, folder)
    const { driver } = opened
    report.version = driver.version
    const player = new driver.Player(driver, texts, patience)
    let isStopped = false
    for (const [index, step] of TRIAL.entries()) {
      if ((only && !only.includes(step.name)) || (step.needs && !driver[step.needs]) || (step.needsServer && !opened.saveElsewhere) || (step.word && !texts[step.word])) continue
      const entry = { name: step.name, about: step.about, result: 'not reached', seconds: null, reason: null, notes: [] }
      report.steps.push(entry)
      const state = isStopped ? null : await player.look().catch(() => player.state)
      if (isStopped || (step.screen && !(state && step.screen(state)))) {
        entry.reason = isStopped ? 'an earlier step did not get here' : `the game is not where this step begins: ${brief(state)}`
        console.log(`  -  ${step.name.padEnd(9)} not reached. ${entry.reason}`)
        continue
      }
      const file = join(folder, `${String(index + 1).padStart(2, '0')}-${step.name}`)
      const picture = what => driver.picture(`${file}-${what}.${extension}`).catch(error => entry.notes.push(`no picture ${what}: ${error.message}`))
      const start = Date.now()
      player.notes = entry.notes
      player.trail = []
      try {
        await step.play(player, { hero, folder, picture, saveElsewhere: opened.saveElsewhere })
        entry.result = 'passed'
      } catch (error) {
        entry.result = 'failed'
        entry.reason = error.message
      }
      writeFileSync(`${file}.txt`, player.trail.map(({ at, what }) => `${((at - start) / 1000).toFixed(2).padStart(7)} ${what}\n`).join(''))
      entry.seconds = Number(((Date.now() - start) / 1000).toFixed(1))
      await player.letGoOfEverything().catch(() => {})
      await player.look().catch(error => {
        entry.result = 'failed'
        entry.reason ??= error.message
      })
      writeFileSync(`${file}.json`, JSON.stringify(player.state, null, 1))
      // A page may still be on its way in, and nobody can judge it then. A curtain waits for the forest for up to three seconds, and a slow phone
      // draws only a few pictures while it opens.
      await sleep(step.hasCurtain ? 3500 : 600)
      if (step.hasCurtain) await player.frames(SEEN_FRAMES, 5).catch(() => {})
      await driver.picture(`${file}.${extension}`).catch(error => entry.notes.push(`no picture: ${error.message}`))
      const notes = entry.notes.length ? ` (${[...new Set(entry.notes)].join('; ')})` : ''
      console.log(`  ${entry.result === 'passed' ? 'ok' : 'NO'} ${step.name.padEnd(9)} ${entry.seconds} s${entry.reason ? `. ${entry.reason}` : ''}${notes}`)
      if (step.name === options.until) break
      if (entry.result === 'failed') {
        // A game that has stopped does not come back. Otherwise the next step gets its chance, if the game is where it begins.
        if (!player.state || failureOf(player.state) !== null) isStopped = true
        else if (player.state.screen === 'InGame') await backToTheForest(player)
      }
    }
    // What the browser makes out of touches by itself would come on top of what the game does.
    const gestures = await driver.gestures?.()
    if (gestures) {
      report.gestures = gestures
      const { mouse, cancelled, scrolled, selected } = gestures
      if (mouse || cancelled || scrolled || selected) report.errors.push(`the browser took touches for itself: ${JSON.stringify(gestures)}`)
    }
  } catch (error) {
    report.steps.push({ name: 'start', about: 'the game opens', result: 'failed', reason: error.message, seconds: null, notes: [] })
    console.log(`  NO start: ${error.message}`)
  } finally {
    await opened?.driver.close().catch(error => report.errors.push(`closing: ${error.message}`))
    await opened?.stop()
  }
  const messages = opened?.driver.messages ?? []
  const { faults, remarks } = options.app ? { faults: [], remarks: [] } : complaintsOf(messages)
  report.errors.push(...(opened?.driver.errors ?? []), ...faults)
  report.messages = messages.slice(-400)
  for (const error of report.errors.slice(0, 5)) console.log(`  error: ${String(error).slice(0, 300)}`)
  for (const remark of remarks.slice(0, 5)) console.log(`  the game complains: ${remark.slice(0, 300)}`)
  report.ok = report.errors.length === 0 && report.steps.length > 0 && report.steps.every(({ result }) => result === 'passed')
  writeFileSync(join(folder, 'report.json'), JSON.stringify(report, null, 2))
  console.log(`  ${report.ok ? 'everything passed' : 'NOT everything passed'}: ${join(folder, 'report.json')}`)
  return report.ok
}

/** A step that has failed may have left a page open. The next one gets its chance. */
async function backToTheForest(player) {
  const isRunning = state => state.screen === 'InGame' && state.phase === 'Running'
  if (isRunning(player.state)) return
  await player.pressUntil('Escape', 'the forest', isRunning, { seconds: 15 }).catch(() => {})
  await player.letGoOfEverything().catch(() => {})
}

let isEverythingFine = true
for (const name of screens) isEverythingFine = (await play(name)) && isEverythingFine
process.exit(isEverythingFine ? 0 : 1)
