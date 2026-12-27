// The hour with a phone: one command that installs the game, plays it by itself, writes down how fast, warm and faultless it is, and leaves the
// app for players behind. docs/PHONE.md tells the owner of the phone what happens in which minute.
//
//   node e2e/touch/phone.mjs [--minutes 10]
//
// Everything it finds goes to artifacts/phone/<time>/: report.txt to read, run.json with all numbers, log.txt, pictures, and a copy of the game that
// was saved on the phone. The parts are in e2e/touch/phone/: steps.mjs what is done and in which order, movers.mjs who moves the hero, faults.mjs
// what the owner has to do if something is in the way, keeper.mjs what becomes of his saved game.
import { existsSync, mkdirSync, readFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { textsIn } from '../play/language.mjs'
import { Phone, usualAdb } from './phone/adb.mjs'
import { keyFault } from './phone/faults.mjs'
import { DATABASE } from './phone/keeper.mjs'
import { MOVERS } from './phone/movers.mjs'
import { rowsOf } from './phone/reads.mjs'
import { signerOf } from './phone/signature.mjs'
import { STEPS } from './phone/steps.mjs'
import { Tour } from './phone/tour.mjs'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..')
const USAGE = `Usage: node e2e/touch/phone.mjs [options]
  --minutes N      no step begins after so many minutes (default: 10); the end takes one or two more
  --app FILE       app with test hooks (default: dist/TheSpade-android-test.apk, on the emulator dist/TheSpade-android-emulator.apk)
  --player FILE    app for players, installed at the end; "none": leave the one with test hooks (default: dist/TheSpade-android.apk)
                   Both have to be signed with the same key: docs/PHONE.md, part 3
  --give-back DIR  plays nothing, but puts a saved game on the phone of which an earlier run has made a copy: its folder "saved-game"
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
    only: { type: 'string' }, patience: { type: 'string' }, out: { type: 'string' }, 'give-back': { type: 'string' }, help: { type: 'boolean', default: false },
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
const copy = options['give-back'] ? resolve(options['give-back']) : null
if (copy && !existsSync(join(copy, DATABASE))) stop(`there is no saved game in ${copy}: ${DATABASE} is missing`)

const folder = resolve(options.out ?? join(ROOT, 'artifacts/phone', new Date().toLocaleString('sv-SE').replace(' ', '_').replaceAll(':', '-')))
const say = text => console.log(text)
const read = file => readFileSync(join(ROOT, file), 'utf8')
const texts = textsIn('it')

const phone = new Phone({ program: options.adb, wanted: options.device ?? null, say })
say('Looking for the phone')
await phone.find().catch(error => stop(`Given up. ${error.message}`))
const app = resolve(options.app ?? join(ROOT, 'dist', phone.isEmulator ? 'TheSpade-android-emulator.apk' : 'TheSpade-android-test.apk'))
const player = options.player === 'none' ? null : resolve(options.player)
for (const file of [app, player]) if (file && !existsSync(file)) stop(`${file} is missing. cargo xtask android builds it`)
// Before anything happens on the phone. Otherwise it would refuse one of the two, perhaps only at the very end.
const fault = player && keyFault(signerOf(app), signerOf(player), phone.isEmulator)
if (fault) stop(fault.say)
await phone.unlock().catch(error => stop(`Given up. ${error.message}`))

mkdirSync(folder, { recursive: true })
const tour = new Tour({
  phone, folder, texts, minutes, say, rows: rowsOf(read('assets/data/graphics.ron')), mover: options.mover, hero: options.hero,
  patience: Number(options.patience ?? (phone.isEmulator ? 4 : 1)),
})
say(`Everything goes to ${folder}`)

// Whoever closes the terminal still gets everything back. Without this the next word that nobody reads would end the script (write EIO).
for (const stream of [process.stdout, process.stderr]) stream.on('error', () => {})
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) {
  process.once(signal, () => { say('\nStopped. A moment: everything is put back.'); tour.stop() })
}

const steps = only ? STEPS.filter(({ name }) => only.includes(name)) : STEPS
say(`\n${await tour.run({ app, player, steps, copy, isChosen: Boolean(only) })}\n${join(folder, 'report.txt')}`)
process.exit(tour.isStopped ? 1 : 0)
