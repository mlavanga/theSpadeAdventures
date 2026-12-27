// How fast the real game is, part by part, against the limits of plan 6.9 (gate G7).
//
//   node e2e/speed.mjs [--browser chrome|brave|firefox | --desktop]
//
// Usually started by `cargo xtask bench`, which builds what it needs. The playing script goes a fixed way at full screen, and the game itself
// notes the time of every frame. One line per part, one per limit, and everything in artifacts/speed/<player>.json. A result only counts on
// a quiet computer on mains power; the script says so if it is not. The work for one frame can be compared even then, if the clock beside it
// was about the same (costs.mjs).
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { cpus, tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { COSTS, clocks, costs } from './play/costs.mjs'
import { playInBrowser, playOnDesktop, startServer } from './play/drivers.mjs'
import { dearest, summary } from './play/helpers.mjs'
import { textsIn } from './play/language.mjs'
import { Player } from './play/player.mjs'
import { STEPS } from './play/steps.mjs'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const exe = process.platform === 'win32' ? '.exe' : ''

const { values: options } = parseArgs({
  options: {
    browser: { type: 'string', default: 'chrome' }, desktop: { type: 'boolean', default: false }, hero: { type: 'string', default: 'ambra' },
    web: { type: 'string', default: join(ROOT, 'dist/e2e') },
    server: { type: 'string', default: join(ROOT, `target/release/thespade-server${exe}`) },
    program: { type: 'string', default: join(ROOT, `dist/e2e-desktop/thespade${exe}`) },
    out: { type: 'string', default: join(ROOT, 'artifacts/speed') },
  },
})
const name = options.desktop ? 'desktop' : options.browser

/**
 * Plan 6.9: seconds until the title, frames per second, milliseconds, pixels. `rules` and `game` are milliseconds of work for one frame: of the
 * simulation, and of the whole thread that it shares with everything else that the game does in Chrome. ADR-001, rows 19, 22 and 23.
 */
const LIMITS = options.desktop
  ? { cold: 20, warm: 8, rate: 59, p95: 22, p99: 33, longest: 100, pixels: [1600, 900], rules: 3 }
  : { cold: 20, warm: 8, rate: 55, p95: 22, p99: 33, longest: 100, pixels: [1280, 720], rules: 3, game: 13 }

/** The columns of the table for work: what Linux says, and what the game itself has timed of its rules. */
const WORK = [...COSTS, 'rules']

/** Up to this share of the processor may be in use before the start. */
const AT_REST = 0.08

/** The share of the processor that was in use during so many seconds. The mean load of a minute would still remember a build that is over. */
async function usage(seconds) {
  const count = () => cpus().map(({ times: { idle, ...work } }) => [idle, Object.values(work).reduce((a, b) => a + b, 0)])
    .reduce(([a, b], [idle, work]) => [a + idle, b + work], [0, 0])
  const before = count()
  await sleep(1000 * seconds)
  const [idle, work] = count().map((now, i) => now - before[i])
  return work / (idle + work)
}

/**
 * What else uses the computer. The game itself is not running yet. After a build this waits until the computer is at rest, and then until
 * it is cool, because a hot laptop lowers its clock.
 */
async function surroundings() {
  const limit = Date.now() + 300_000
  let busy = await usage(3)
  const hasToWait = busy > AT_REST
  if (hasToWait) console.log('Waiting until the computer is at rest, up to five minutes.')
  while (busy > AT_REST && Date.now() < limit) busy = await usage(3)
  if (hasToWait && busy <= AT_REST) busy = await usage(30)
  const supplies = '/sys/class/power_supply'
  const mains = (existsSync(supplies) ? readdirSync(supplies) : []).map(name => join(supplies, name, 'online')).filter(existsSync)
  const isOnMains = !mains.length || mains.some(file => readFileSync(file, 'utf8').trim() === '1')
  return { busy: Math.round(100 * busy), isOnMains, isValid: busy <= AT_REST && isOnMains }
}

/** Looks around without going anywhere: the whole forest passes by. */
async function lookAround(player) {
  const [width, height] = player.state.size
  await player.pointAt([width * 0.2, height * 0.5])
  await player.driver.button('right', true)
  for (let i = 0; i <= 100; i++) {
    await player.pointAt([width * (0.2 + 0.006 * i), height * 0.5])
    await sleep(50)
  }
  await player.driver.button('right', false)
}

const around = await surroundings()
const texts = textsIn('it')
const folder = mkdtempSync(join(tmpdir(), 'thespade-speed-'))
const report = { player: name, version: null, hero: options.hero, started: new Date().toISOString(), ...around, screen: null, title: {}, parts: {}, errors: [] }
const all = []

let server = null
let driver = null
let player = null
mkdirSync(options.out, { recursive: true })
try {
  if (options.desktop) driver = await playOnDesktop({ program: options.program, data: join(folder, 'data') })
  else server = await startServer({ program: options.server, web: options.web, folder })

  // The title twice: with an empty cache, and after a restart with a full one.
  const step = name => STEPS.find(step => step.name === name)
  let begin = Date.now()
  driver ??= await playInBrowser({ name, url: server.url, window: { isFullscreen: true } })
  report.version = driver.version
  player = new Player(driver, texts, 2)
  const title = async () => {
    await step('title').play(player)
    return Number(((Date.now() - begin) / 1000).toFixed(1))
  }
  report.title.cold = await title()
  begin = Date.now()
  player.state = null
  await driver.restart()
  report.title.warm = await title()
  if (options.desktop) {
    // The window is as large as the screen in a browser from the beginning.
    const [width] = player.state.size
    await player.press('KeyF')
    await player.until('full screen', state => state.size[0] > width)
  }
  report.screen = player.state.size
  console.log(`${report.version}, ${options.hero}, ${report.screen.join(' x ')}, ${around.busy} % of the processor in use before, ${around.isOnMains ? 'on mains' : 'ON BATTERY'}`)

  const measured = async (part, play) => {
    await driver.send({ frames: true }, { measure: 3600 })
    const before = costs()
    const ticks = []
    const clock = setInterval(() => ticks.push(clocks()), 250)
    const failure = await play().then(() => null, error => error)
    clearInterval(clock)
    const after = costs()
    const [{ frames }] = await driver.send({ frames: true }, { measure: 0 })
    await player.letGoOfEverything().catch(() => {})
    all.push(...frames)
    const { reach, pixels, measured } = await player.until('the times of the game', state => state.measured?.frames > 0)
    const spent = Object.fromEntries(Object.entries(measured.spent).map(([kind, milliseconds]) => [kind, Number(milliseconds.toFixed(2))]))
    const isKnown = kind => frames.length > 0 && Number.isFinite(before?.[kind]) && Number.isFinite(after[kind])
    const work = COSTS.map(kind => [kind, isKnown(kind) ? Number(((after[kind] - before[kind]) / frames.length).toFixed(1)) : null])
    const line = {
      ...summary(frames), reach, pixels, work: { ...Object.fromEntries(work), rules: spent.steps }, spent,
      clock: { processor: mean(ticks, 'processor'), card: mean(ticks, 'card') },
    }
    report.parts[part] = line
    console.log(`  ${part.padEnd(9)} ${text(line)}`)
    if (failure) throw failure
  }
  console.log(`${' '.repeat(86)}|${' ms of work for one frame'.padEnd(WORK.join('  ').length + 4)}| clock in %`)
  console.log(`            seconds   frames    rate     95 %     99 %  longest   reach  3D image     |  ${WORK.join('  ')}  |  processor  card`)
  for (const name of ['menu', 'new-game', 'hero']) await step(name).play(player, { hero: options.hero })
  await measured('look', () => lookAround(player))
  for (const name of ['run', 'climb', 'swing', 'fight', 'seed']) await measured(name, () => step(name).play(player, { hero: options.hero }))
} catch (error) {
  report.errors.push(error.message)
  // Whoever wants to know why finds the last moment.
  report.last = player?.state ?? null
  await driver?.picture(join(options.out, `${name}-failed.png`)).catch(() => {})
} finally {
  await driver?.close().catch(() => {})
  await server?.stop()
  rmSync(folder, { recursive: true, force: true })
}
report.errors.push(...(driver?.errors ?? []))

function mean(ticks, kind) {
  const known = ticks.map(tick => tick[kind]).filter(value => value !== null)
  return known.length ? Math.round(known.reduce((a, b) => a + b, 0) / known.length) : null
}

function text({ seconds, frames, rate, p95, p99, longest, reach, pixels, work, clock }) {
  const numbers = [seconds, frames, rate, p95, p99, longest, reach?.toFixed(2)].map((value, i) => String(value ?? '').padStart(i ? 8 : 7))
  const columns = (values, names) => (values ? ` |${names.map(name => String(values[name] ?? '-').padStart(name.length + 2)).join('')} ` : '')
  return `${numbers.join(' ')}  ${(pixels?.join(' x ') ?? '').padEnd(12)}${columns(work, WORK)}${columns(clock, ['processor', 'card'])}`.trimEnd()
}

const whole = summary(all)
report.all = whole
if (all.length) console.log(`  ${'all'.padEnd(9)} ${text(whole)}`)
const smallest = Object.values(report.parts).map(({ pixels }) => pixels).filter(Boolean).sort((a, b) => a[0] * a[1] - b[0] * b[1])[0]
report.limits = [
  [`title after ${report.title.cold} s with an empty cache`, `at most ${LIMITS.cold}`, report.title.cold <= LIMITS.cold],
  [`title after ${report.title.warm} s with a full one`, `at most ${LIMITS.warm}`, report.title.warm <= LIMITS.warm],
  [`${whole.rate} frames a second`, `at least ${LIMITS.rate}`, whole.rate >= LIMITS.rate],
  [`95 % of the frames within ${whole.p95} ms`, `at most ${LIMITS.p95}`, whole.p95 <= LIMITS.p95],
  [`99 % of the frames within ${whole.p99} ms`, `at most ${LIMITS.p99}`, whole.p99 <= LIMITS.p99],
  [`longest frame ${whole.longest} ms`, `at most ${LIMITS.longest}`, whole.longest <= LIMITS.longest],
  ...(smallest ? [[`3D image of ${smallest.join(' x ')} pixels`, `at least ${LIMITS.pixels.join(' x ')}`,
    smallest[0] * smallest[1] >= LIMITS.pixels[0] * LIMITS.pixels[1]]] : []),
  ...[['rules', 'the rules'], ['game', 'the busiest thread']].flatMap(([kind, who]) => {
    const most = dearest(report.parts, kind)
    return most ? [[`${most.ms} ms of work for ${who} in a frame of the part "${most.part}"`, `at most ${LIMITS[kind]}`, most.ms <= LIMITS[kind]]] : []
  }),
].map(([what, limit, isKept]) => ({ what, limit, isKept }))
for (const { what, limit, isKept } of report.limits) console.log(`  ${isKept ? 'ok' : 'NO'}  ${what} (${limit})`)
for (const error of report.errors.slice(0, 5)) console.log(`  error: ${error.slice(0, 300)}`)
if (!around.isValid) console.log('  Only a hint: other programs were running, or the laptop was on battery.')
report.ok = !report.errors.length && report.limits.every(({ isKept }) => isKept)
writeFileSync(join(options.out, `${name}.json`), JSON.stringify(report, null, 2))
console.log(`  ${join(options.out, `${name}.json`)}`)
process.exit(report.ok ? 0 : 1)
