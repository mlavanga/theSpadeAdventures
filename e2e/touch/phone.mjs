// The hour with a phone: one command that installs the game, plays it by itself, writes down how fast, warm and faultless it is, and leaves the
// app for players behind. docs/PHONE.md tells the owner of the phone what happens in which minute.
//
//   node e2e/touch/phone.mjs [--minutes 10]
//
// Everything it finds goes to artifacts/phone/<time>/: report.txt to read, run.json with all numbers, log.txt, pictures. The parts are in
// e2e/touch/phone/: steps.mjs what is done and in which order, movers.mjs who moves the hero, faults.mjs what the owner has to do if
// something is in the way.
import { existsSync, mkdirSync, readFileSync, readdirSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { readTexts } from '../play/helpers.mjs'
import { Phone, usualAdb } from './phone/adb.mjs'
import { MOVERS } from './phone/movers.mjs'
import { rowsOf } from './phone/reads.mjs'
import { STEPS } from './phone/steps.mjs'
import { Tour } from './phone/tour.mjs'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..')
const USAGE = `Usage: node e2e/touch/phone.mjs [options]
  --minutes N      no step begins after so many minutes (default: 10); the end takes one or two more
  --app FILE       app with test hooks (default: dist/TheSpade-android-test.apk, on the emulator dist/TheSpade-android-emulator.apk)
  --player FILE    app for players, installed at the end; "none": leave the one with test hooks (default: dist/TheSpade-android.apk)
  --device NUMBER  which one, if several are there: a serial number of "adb devices"
  --adb PROGRAM    default: the one of Android Studio, or the one on the PATH
  --mover NAME     who moves the hero: ${Object.keys(MOVERS).join(', ')} (default: keys)
  --hero ID        ambra, toro, iara or zeno (default: zeno)
  --only A,B       only these steps; there are: ${STEPS.map(({ name }) => name).join(', ')}
  --patience N     every limit N times as long (default: 1, on the emulator 4)
  --out FOLDER     default: artifacts/phone/<time>`

const { values: options } = parseArgs({
  options: {
    minutes: { type: 'string', default: '10' }, app: { type: 'string' }, player: { type: 'string', default: join(ROOT, 'dist/TheSpade-android.apk') },
    device: { type: 'string' }, adb: { type: 'string', default: usualAdb() }, mover: { type: 'string', default: 'keys' }, hero: { type: 'string', default: 'zeno' },
    only: { type: 'string' }, patience: { type: 'string' }, out: { type: 'string' }, help: { type: 'boolean', default: false },
  },
})
const stop = text => { console.error(text); process.exit(2) }
if (options.help) { console.log(USAGE); process.exit(0) }
const minutes = Number(options.minutes)
if (!(minutes > 0)) stop(`--minutes ${options.minutes} is not a number above 0`)
if (!MOVERS[options.mover]) stop(`no mover ${options.mover}; there are ${Object.keys(MOVERS).join(', ')}`)
const only = options.only?.split(',').map(name => name.trim())
const unknown = only?.filter(wanted => !STEPS.some(({ name }) => name === wanted)) ?? []
if (unknown.length) stop(`no step ${unknown.join(', ')}; there are ${STEPS.map(({ name }) => name).join(', ')}`)

const folder = resolve(options.out ?? join(ROOT, 'artifacts/phone', new Date().toLocaleString('sv-SE').replace(' ', '_').replaceAll(':', '-')))
const say = text => console.log(text)
const read = file => readFileSync(join(ROOT, file), 'utf8')
const texts = readTexts(...readdirSync(join(ROOT, 'assets/i18n/it')).filter(file => file.endsWith('.ftl')).map(file => read(`assets/i18n/it/${file}`)))

const phone = new Phone({ program: options.adb, wanted: options.device ?? null, say })
say('Looking for the phone')
await phone.find().catch(error => stop(`Given up. ${error.message}`))
const app = resolve(options.app ?? join(ROOT, 'dist', phone.isEmulator ? 'TheSpade-android-emulator.apk' : 'TheSpade-android-test.apk'))
const player = options.player === 'none' ? null : resolve(options.player)
for (const file of [app, player]) if (file && !existsSync(file)) stop(`${file} is missing. cargo xtask android builds it`)
await phone.unlock().catch(error => stop(`Given up. ${error.message}`))

mkdirSync(folder, { recursive: true })
const tour = new Tour({
  phone, folder, texts, minutes, say, rows: rowsOf(read('assets/data/graphics.ron')), mover: options.mover, hero: options.hero,
  patience: Number(options.patience ?? (phone.isEmulator ? 4 : 1)),
})
say(`Everything goes to ${folder}`)

let isClosed = false
/** Puts everything back. `isWhole`: with the app for players at the end; whoever stops the script does not want to wait for that. */
async function close(isWhole) {
  if (isClosed) return
  isClosed = true
  await tour.giveBack(isWhole ? player : null)
  if (!isWhole && player) tour.found.after.push(`The app for tests is still on the phone. This puts the one for players there: adb install -r ${player}`)
  await tour.close()
  say(`\n${tour.write()}\n${join(folder, 'report.txt')}`)
}
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) {
  process.once(signal, () => { say('\nStopped. A moment: everything is put back.'); close(false).finally(() => process.exit(1)) })
}

try {
  await tour.prepare(app)
  for (const step of STEPS) {
    if (only ? !only.includes(step.name) : step.isExtra && tour.left < step.seconds * 1.5) continue
    if (tour.left < step.seconds * (phone.isEmulator ? 0.5 : 0.8)) {
      tour.leaveOut(step)
      continue
    }
    await phone.unlock(5)
    await tour.play(step)
    if (tour.isHopeless) break
  }
  if (!tour.isHopeless) await tour.finish()
} catch (error) {
  tour.fail(tour.step ?? 'beginning', error.message)
}
await close(true)
process.exit(0)
