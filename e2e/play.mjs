// Plays the game with real keys and pointer events and says step by step what works (plan section 9 B, exit criterion 2).
//
//   node e2e/play.mjs --browser chrome|brave|firefox|edge|webkit|all [--desktop] [--lan]
//
// Usually started by `cargo xtask e2e`, which builds what it needs. A picture and the state after every step, and one report.json,
// go to artifacts/B/play/<browser>/. Assertions look only at the state of the game, never at pixels. A run has not passed either if the
// game reports an error in its log.
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { networkInterfaces } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { brief, complaintsOf, failureOf, isOfOneColour, landmark } from './play/helpers.mjs'
import { playInBrowser, playOnDesktop, startServer } from './play/drivers.mjs'
import { LOCALES, textsIn } from './play/language.mjs'
import { Player } from './play/player.mjs'
import { FILMS } from './play/films.mjs'
import { GALLERY } from './play/gallery.mjs'
import { STEPS } from './play/steps.mjs'
import { BROWSERS, serveFolder } from './tools/browser.mjs'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const exe = process.platform === 'win32' ? '.exe' : ''
/** Words in lines that fit beside the names of the options. */
const wrapped = words => words.join(', ').replace(/(.{1,95})(, |$)/g, '\n                      $1$2').trimEnd()
const USAGE = `Usage: node e2e/play.mjs [options]
  --browser NAME      ${BROWSERS.join(', ')} or all: chrome, brave and firefox (default: chrome)
                      webkit: the engine of Safari, on Linux from an installed snap (e2e/play/webkit.mjs)
  --desktop           play the desktop program instead, started with --remote
  --lan               open the page as another device in the home network does: a browser trusts plain http less there
  --hero ID           ambra, toro, iara or zeno (default: another one for every browser)
  --language CODE     ${Object.keys(LOCALES).join(', ')}: what the browser asks for and the game then speaks (default: it)
  --web FOLDER        website with the test hooks (default: dist/e2e)
  --server PROGRAM    thespade-server; "none": a plain file server, where nothing can be saved (default: the release build)
  --program PROGRAM   desktop program with the feature testhooks (default: target/debug/thespade)
  --until STEP        stop after this step
  --only STEP,STEP    leave out all other steps. In their order: ${wrapped(STEPS.map(({ name }) => name))}
  --ending            play on to the ending as well
  --gallery           instead of all this: every hero with both weapons and both powers, in pictures
  --films             instead of all this: how the hero runs, swings and fights, every page of the menu, an ambush, the ending
  --patience N        every limit N times as long, for slow computers (default: 1)
  --size WxH          size of the window (default: 1280x720)
  --density N         so many times the pixels of this screen: with --size 1920x1080, 2 is a screen of 4K at 200 %
  --out FOLDER        default: artifacts/B/play`

const { values: options } = parseArgs({
  options: {
    browser: { type: 'string', default: 'chrome' }, desktop: { type: 'boolean', default: false }, hero: { type: 'string' },
    language: { type: 'string', default: 'it' }, lan: { type: 'boolean', default: false },
    web: { type: 'string', default: join(ROOT, 'dist/e2e') },
    server: { type: 'string', default: join(ROOT, `target/release/thespade-server${exe}`) },
    program: { type: 'string', default: join(ROOT, `target/debug/thespade${exe}`) },
    until: { type: 'string' }, only: { type: 'string' }, gallery: { type: 'boolean', default: false }, films: { type: 'boolean', default: false }, ending: { type: 'boolean', default: false }, patience: { type: 'string', default: '1' },
    size: { type: 'string', default: '1280x720' }, density: { type: 'string' }, out: { type: 'string', default: join(ROOT, 'artifacts/B/play') },
    help: { type: 'boolean', default: false },
  },
})
if (options.help) {
  console.log(USAGE)
  process.exit(0)
}
const all = options.gallery ? GALLERY : options.films ? FILMS : STEPS
const only = options.only?.split(',')
const unknown = [options.until, ...(only ?? [])].filter(wanted => wanted && !all.some(({ name }) => name === wanted))
if (unknown.length) throw new Error(`no step ${unknown.join(', ')}; there are ${all.map(({ name }) => name).join(', ')}`)
const steps = all.filter(({ name }) => !only || only.includes(name))
const patience = Number(options.patience)
if (!(patience > 0)) throw new Error(`--patience ${options.patience} is not a number above 0`)
const [width, height] = options.size.split('x').map(Number)
const density = options.density === undefined ? null : Number(options.density)
if (density !== null && !(density > 0)) throw new Error(`--density ${options.density} is not a number above 0`)
const { language } = options
const texts = textsIn(language)
if (language !== 'it' && options.desktop) throw new Error('--language is for browsers')

const world = readFileSync(join(ROOT, 'assets/data/world.ron'), 'utf8')

/** The middle of a place of the forest, by the name of its text. */
function placeOf(name) {
  const place = landmark(world, name)
  if (!place) throw new Error(`assets/data/world.ron has no place ${name}`)
  return place
}

/** Every hero gets played by somebody. */
const HEROES = { chrome: 'ambra', brave: 'toro', firefox: 'iara', edge: 'ambra', webkit: 'iara', desktop: 'zeno' }

/** An address of this computer in its network, as another device would open it. */
function lanAddress(url) {
  const own = Object.values(networkInterfaces()).flat().find(({ family, internal }) => family === 'IPv4' && !internal)
  if (!own) throw new Error('--lan: this computer is in no network')
  return Object.assign(new URL(url), { hostname: own.address }).href
}

async function open(name, folder) {
  if (name === 'desktop') return { driver: await playOnDesktop({ program: options.program, data: join(folder, 'data') }), stop: () => {} }
  if (!existsSync(join(options.web, 'index.html'))) {
    throw new Error(`${options.web} has no website. cargo xtask e2e builds it`)
  }
  const window = { width, height, density, locale: LOCALES[language] }
  if (options.server === 'none') {
    const server = await serveFolder(options.web)
    try {
      return { driver: await playInBrowser({ name, url: `http://localhost:${server.address().port}/`, window }), stop: () => server.close() }
    } catch (error) {
      server.close()
      throw error
    }
  }
  const server = await startServer({ program: options.server, web: options.web, folder })
  try {
    const driver = await playInBrowser({ name, url: options.lan ? lanAddress(server.url) : server.url, window })
    return { driver, stop: server.stop, saveElsewhere: server.saveElsewhere }
  } catch (error) {
    await server.stop()
    throw error
  }
}

/**
 * A new screen comes out from behind a black curtain (crates/ui/src/curtain.rs), of which the game does not tell. After so many pictures it is
 * open, and whoever looks at the picture of the step sees more than darkness.
 */
const CURTAIN_FRAMES = 180

async function play(name) {
  const folder = join(resolve(options.out), [name, language !== 'it' && language, options.lan && 'lan', options.gallery && 'gallery', options.films && 'films'].filter(Boolean).join('-'))
  rmSync(folder, { recursive: true, force: true })
  mkdirSync(folder, { recursive: true })
  const hero = options.gallery ? 'all heroes' : options.hero ?? HEROES[name]
  const report = { player: name, hero, language, patience, version: null, started: new Date().toISOString(), ok: false, steps: [], errors: [], messages: [] }
  console.log(`\n${name}, ${hero}${language === 'it' ? '' : `, ${language}`}${patience === 1 ? '' : `, every limit ${patience} times as long`}`)
  let opened = null
  try {
    opened = await open(name, folder)
    const { driver } = opened
    report.version = driver.version
    if (options.lan && (await driver.isSecure?.())) throw new Error('--lan: the browser trusts this address, so this run proves nothing')
    const player = new (driver.Player ?? Player)(driver, texts, patience)
    let isStopped = false
    for (const [index, step] of steps.entries()) {
      if ((step.isExtra && !options.ending) || (step.needsServer && !opened.saveElsewhere) || (step.needs && !driver[step.needs])) continue
      const entry = { name: step.name, about: step.about, result: 'not reached', seconds: null, reason: null, notes: [] }
      report.steps.push(entry)
      const state = isStopped ? null : await player.look().catch(() => player.state)
      if (isStopped || (step.screen && !(state && step.screen(state)))) {
        entry.reason = isStopped ? 'an earlier step did not get here' : `the game is not where this step begins: ${brief(state)}`
        console.log(`  -  ${step.name.padEnd(9)} not reached. ${entry.reason}`)
        continue
      }
      const start = Date.now()
      const file = join(folder, `${String(index + 1).padStart(2, '0')}-${step.name}`)
      player.notes = entry.notes
      const picture = name => driver.picture(`${file}-${name}.png`).catch(error => entry.notes.push(`no picture ${name}: ${error.message}`))
      try {
        await step.play(player, { hero, language, folder, picture, placeOf, saveElsewhere: opened.saveElsewhere })
        entry.result = 'passed'
      } catch (error) {
        entry.result = 'failed'
        entry.reason = error.message
        await driver.picture(`${file}-failed.png`).catch(() => {})
        // It may have left a page open. The next steps begin in the forest.
        if (player.state?.phase === 'Paused') await player.closePages({ seconds: 6 }).catch(() => {})
      }
      entry.seconds = Number(((Date.now() - start) / 1000).toFixed(1))
      await player.letGoOfEverything().catch(() => {})
      await player.look().catch(error => {
        // It may also stop right after it has shown what the step waited for.
        entry.result = 'failed'
        entry.reason ??= error.message
      })
      const isNew = !state || player.state?.screen !== state.screen || player.state.frame < state.frame
      if (entry.result === 'passed' && isNew) {
        const { frame } = player.state
        await player.until('the curtain to open', now => now.frame > frame + CURTAIN_FRAMES).catch(error => entry.notes.push(error.message))
      }
      writeFileSync(`${file}.json`, JSON.stringify(player.state, null, 1))
      try {
        await driver.picture(`${file}.png`)
        if (isOfOneColour(readFileSync(`${file}.png`))) {
          // Perhaps a moment too early. A game that stays black is broken, whatever it says about itself.
          entry.notes.push('the picture had only one colour, and was taken again')
          await player.frames(CURTAIN_FRAMES, 10)
          await driver.picture(`${file}.png`)
          if (isOfOneColour(readFileSync(`${file}.png`))) {
            entry.result = 'failed'
            entry.reason ??= 'the picture has only one colour'
          }
        }
      } catch (error) {
        entry.notes.push(`no picture: ${error.message}`)
      }
      const notes = entry.notes.length ? ` (${[...new Set(entry.notes)].join('; ')})` : ''
      console.log(`  ${entry.result === 'passed' ? 'ok' : 'NO'} ${step.name.padEnd(9)} ${entry.seconds} s${entry.reason ? `. ${entry.reason}` : ''}${notes}`)
      if (step.name === options.until) break
      // Before the forest every step needs the one before it, and a game that has stopped does not come back.
      if (entry.result === 'failed' && (!player.state?.hero || failureOf(player.state) !== null)) isStopped = true
    }
  } catch (error) {
    report.steps.push({ name: 'start', about: 'the game opens', result: 'failed', reason: error.message, seconds: null, notes: [] })
    console.log(`  NO start: ${error.message}`)
  } finally {
    await opened?.driver.close().catch(error => report.errors.push(`closing: ${error.message}`))
    await opened?.stop()
  }
  const messages = opened?.driver.messages ?? []
  const { faults, remarks } = complaintsOf(messages)
  report.errors.push(...(opened?.driver.errors ?? []), ...faults)
  report.messages = messages.slice(-200)
  for (const error of report.errors.slice(0, 5)) console.log(`  error: ${String(error).slice(0, 300)}`)
  // Not a reason to fail, but worth a look
  for (const remark of remarks.slice(0, 5)) console.log(`  the game complains: ${remark.slice(0, 300)}`)
  report.ok = report.errors.length === 0 && report.steps.length > 0 && report.steps.every(({ result }) => result === 'passed')
  writeFileSync(join(folder, 'report.json'), JSON.stringify(report, null, 2))
  console.log(`  ${report.ok ? 'everything passed' : 'NOT everything passed'}: ${join(folder, 'report.json')}`)
  return report.ok
}

const players = options.desktop ? ['desktop'] : options.browser === 'all' ? ['chrome', 'brave', 'firefox'] : [options.browser]
let isEverythingFine = true
for (const name of players) isEverythingFine = (await play(name)) && isEverythingFine
process.exit(isEverythingFine ? 0 : 1)
