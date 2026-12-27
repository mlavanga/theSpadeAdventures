// node --test e2e/touch/phone/phone.test.mjs
import assert from 'node:assert/strict'
import { chmodSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { textsIn } from '../../play/language.mjs'
import { Phone } from './adb.mjs'
import { chooseDevice, installFault, lockFault, phoneOnCable, roomFault } from './faults.mjs'
import { Game } from './game.mjs'
import { GameOver } from './hand.mjs'
import { MOVERS } from './movers.mjs'
import {
  batteryOf, chipOf, complaintsOf, devicesOf, exitsOf, frameOf, heatOf, lineOf, lockOf, memoryOf, propertiesOf, ratesOf, roomOf, rowOf, rowsOf, screenOf,
} from './reads.mjs'
import { PretendMover, PretendPhone, databaseOf, pngOf } from './pretend.mjs'
import { paceOf, problemsOf, reportOf, restOf } from './report.mjs'
import { STEPS } from './steps.mjs'
import { Tour } from './tour.mjs'

const list = (...lines) => devicesOf(['List of devices attached', ...lines, ''].join('\n'))
const PIXEL = 'R5CY1234567            device usb:1-2 product:m3qxeea model:SM_S948B device:m3q transport_id:4'
const EMULATOR = 'emulator-5554          device product:sdk_gphone64_x86_64 model:sdk_gphone64_x86_64 device:emu64xa transport_id:2'
const SAMSUNG = { vendor: '04e8', name: 'SAMSUNG_Android', interfaces: ['060101'] }

test('every state of adb is told apart', () => {
  const states = list(PIXEL, 'A unauthorized usb:1-2 transport_id:1', 'B offline', 'C no permissions (user in plugdev group; are your udev rules wrong?)', 'D recovery')
  assert.deepEqual(states.map(({ state }) => state), ['device', 'unauthorized', 'offline', 'no permissions', 'recovery'])
  assert.equal(states[0].model, 'SM_S948B')
  assert.deepEqual(devicesOf('* daemon not running; starting now at tcp:5037\n* daemon started successfully\nList of devices attached\n\n'), [])
})

test('the phone goes before the emulator, and a cable before Wi-Fi', () => {
  assert.deepEqual(chooseDevice({ devices: list(PIXEL) }), { serial: 'R5CY1234567' })
  assert.deepEqual(chooseDevice({ devices: list(EMULATOR) }), { serial: 'emulator-5554' })
  assert.deepEqual(chooseDevice({ devices: list(EMULATOR, PIXEL) }), { serial: 'R5CY1234567' })
  assert.deepEqual(chooseDevice({ devices: list('192.168.0.5:41234 device model:SM_S948B', PIXEL, EMULATOR) }), { serial: 'R5CY1234567' })
  assert.deepEqual(chooseDevice({ devices: list('192.168.0.5:41234 device model:SM_S948B', EMULATOR) }), { serial: '192.168.0.5:41234' })
  assert.deepEqual(chooseDevice({ devices: list(EMULATOR, PIXEL), wanted: 'emulator-5554' }), { serial: 'emulator-5554' })
  assert.match(chooseDevice({ devices: list(PIXEL, 'ZX1 device model:Pad') }).say, /R5CY1234567 \(SM_S948B\), ZX1 \(Pad\)/)
})

test('whatever keeps the phone from answering is named with what the owner has to do', () => {
  const say = (devices, usb) => { const found = chooseDevice({ devices, usb }); return [found.fault, found.say] }
  const [none, plugIn] = say([], [])
  assert.equal(none, 'none')
  assert.match(plugIn, /cable that carries data.*unlock/)
  const [off, blocker] = say([], [SAMSUNG])
  assert.equal(off, 'no debugging')
  assert.match(blocker, /Blocco automatico.*Debug USB/)
  assert.equal(say([], [{ ...SAMSUNG, interfaces: ['060101', 'ff4201'] }])[0], 'unseen')
  assert.match(say(list('A unauthorized'))[1], /Allow USB debugging.*Always allow.*Allow/)
  assert.match(say(list('A offline'))[1], /unlock it/)
  assert.match(say(list('A no permissions (missing udev rules?)'))[1], /unplug/)
  // One sentence for the eye: nobody reads a page while he holds a phone.
  for (const [, text] of [say([], []), say([], [SAMSUNG]), say(list('A unauthorized'))]) assert.ok(text.length < 260, text)
})

test('a phone at the cable is known by what it offers, and a disk is no phone', () => {
  assert.equal(phoneOnCable([{ vendor: '04e8', name: 'Portable SSD T7', interfaces: ['080650'] }]), null)
  assert.equal(phoneOnCable([{ vendor: '1d6b', name: 'hub', interfaces: ['090000'] }]), null)
  assert.deepEqual(phoneOnCable([{ vendor: '9999', name: 'Any', interfaces: ['ff4201'] }]), { name: 'Any', takesCommands: true })
})

test('a refused app, no room and a locked screen are named', () => {
  assert.match(installFault('Failure [INSTALL_FAILED_VERIFICATION_FAILURE: Install not allowed]').say, /Blocco automatico.*Installa comunque/)
  assert.match(installFault('adb: failed to install x.apk: Failure [INSTALL_FAILED_INSUFFICIENT_STORAGE]').say, /no room/)
  const other = 'Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE: Existing package signatures do not match]'
  assert.equal(installFault(other).needsRemoval, true)
  assert.match(installFault(other).say, /Nothing has been changed.*saved game goes too.*Ctrl\+C/)
  // At the end the one that would have to go is the app for tests, with the saved game in it.
  assert.equal(installFault(other, false, true).isFinal, true)
  assert.match(installFault(other, false, true).say, /saved game in it: do not remove it/)
  // Android never goes back to an older version, however long one waits.
  const older = 'Failure [INSTALL_FAILED_VERSION_DOWNGRADE: Downgrade detected: Update version code 900 is older than current 10000]'
  assert.equal(installFault(older).isFinal, true)
  assert.match(installFault(older).say, /newer version.*Nothing has been changed/)
  assert.equal(installFault(older, false, true).isFinal, true)
  assert.match(installFault(older, false, true).say, /saved game in it: do not remove it/)
  assert.match(installFault('', true).say, /Play Protect/)
  assert.match(installFault('adb: failed to install x.apk:\nsomething new').say, /something new/)
  assert.equal(roomFault(5000), null)
  assert.equal(roomFault(null), null)
  assert.match(roomFault(120).say, /120 MB/)
  const policy = (showing, screen) => `KeyguardServiceDelegate\n      showing=${showing}\n      screenState=SCREEN_STATE_${screen}\n`
  assert.equal(lockFault(lockOf(policy(true, 'ON'))).fault, 'locked')
  assert.equal(lockFault(lockOf(policy(true, 'OFF'))).fault, 'dark')
  assert.equal(lockFault(lockOf(policy(false, 'ON'))), null)
})

test('the numbers of Android are read', () => {
  assert.deepEqual(batteryOf('  AC powered: false\n  USB powered: true\n  level: 73\n  scale: 100\n  temperature: 318\n'), { level: 73, celsius: 31.8, isPlugged: true })
  const thermal = `Thermal Status: 1
Cached temperatures:
\tTemperature{mValue=99.0, mType=3, mName=OLD, mStatus=0}
Current temperatures from HAL:
\tTemperature{mValue=61.5, mType=0, mName=AP, mStatus=0}
\tTemperature{mValue=36.2, mType=3, mName=SKIN, mStatus=1}
\tTemperature{mValue=0.0, mType=1, mName=GPU, mStatus=0}
Current cooling devices from HAL:
\tCoolingDevice{mValue=100, mType=0, mName=fan}`
  assert.deepEqual(heatOf(thermal), { status: 1, skin: 36.2, hottest: { celsius: 61.5, type: 0, name: 'AP' } })
  assert.deepEqual(heatOf(''), { status: null, skin: null, hottest: null })
  assert.deepEqual(memoryOf('         Native Heap:   356776    357964\n            Graphics:   204800      0\n           TOTAL PSS:   474306   TOTAL RSS: 5'), { total: 463, graphics: 200, native: 348 })
  assert.equal(roomOf('Filesystem       1K-blocks    Used Available Use% Mounted on\n/dev/block/dm-46   6082144 1072636   4867296  19% /data/user/0'), 4753)
  assert.equal(roomOf('df: nothing'), null)
  assert.deepEqual(screenOf('Physical size: 1440x3120\nOverride size: 1080x2340\nPhysical density: 600\nOverride density: 450'), { size: [1080, 2340], own: [1440, 3120], density: 450 })
  const mode = fps => `{id=1, width=1440, height=3120, fps=${fps}, vsync=${fps}, synthetic=false, alternativeRefreshRates=[], supportedHdrTypes=[]}`
  const display = `  DisplayDeviceInfo{"Built-in": uniqueId="local:1", 1440 x 3120, modeId 2, renderFrameRate 120.00001, supportedModes [${mode('60.000004')}, ${mode('120.00001')}], hdr}
    mOverrideDisplayInfo=DisplayInfo{"Built-in", displayId 0, mode 1, renderFrameRate 60.000004, defaultMode 1}`
  assert.deepEqual(ratesOf(display), { now: 60, offered: [60, 120] })
  assert.equal(chipOf('x\nGLES: Qualcomm, Adreno (TM) 840, OpenGL ES 3.2 V@0800\n'), 'Qualcomm, Adreno (TM) 840')
  assert.equal(propertiesOf('[ro.product.model]: [SM-S948B]\n[a.b]: []\n')['ro.product.model'], 'SM-S948B')
})

test('the window of the game is found among the others', () => {
  const windows = `  Window #7 Window{1 u0 com.launcher/com.launcher.Home}:
    Frames: parent=[0,0][1080,2400] display=[0,0][1080,2400] frame=[0,0][1080,2400] last=[0,0][1080,2400]
  Window #8 Window{72f1221 u0 thespade.adventures/android.app.NativeActivity}:
    mGivenContentInsets=[0,0][0,0]
    Frames: parent=[136,0][2400,1080] display=[136,0][2400,1080] frame=[136,0][2400,1080] last=[0,0][1,1]`
  assert.deepEqual(frameOf(windows, 'thespade.adventures/android.app.NativeActivity'), [136, 0, 2400, 1080])
  assert.equal(frameOf(windows, 'nobody/there'), null)
})

test('why the app has ended is read from the newest process', () => {
  const [first, second] = exitsOf(`  package: thespade.adventures
        ApplicationExitInfo #0:
          timestamp=2026-12-24 23:20:38.925 pid=6376 realUid=10209 packageUid=10209 definingUid=10209 user=0
          process=thespade.adventures reason=10 (USER REQUESTED) subreason=21 (FORCE STOP) status=0
          importance=400 pss=0.00 rss=568MB description=stop thespade.adventures state=empty trace=null
        ApplicationExitInfo #1:
          timestamp=2026-12-24 23:18:05.594 pid=6052 realUid=10209
          process=thespade.adventures reason=5 (CRASH NATIVE) subreason=0 (UNKNOWN) status=11
          importance=400 pss=0.00 rss=568MB description=null state=empty trace=null`)
  assert.deepEqual([first.pid, first.reason, first.more, first.description], [6376, 'USER REQUESTED', 'FORCE STOP', 'stop thespade.adventures'])
  assert.equal(second.reason, 'CRASH NATIVE')
})

test('the log says each fault once, a panic first, and nothing about the daily noise', () => {
  const line = (level, tag, text) => lineOf(`12-26 10:13:29.215  2883  2931 ${level} ${tag}: ${text}`)
  const lines = [
    line('I', 'RustStdoutStderr', '\x1b[2m2026-12-26T09:13:29.2Z\x1b[0m \x1b[31mERROR\x1b[0m bevy_asset: Path not found: a.png'),
    line('I', 'RustStdoutStderr', '\x1b[2m2026-12-26T09:13:30.2Z\x1b[0m \x1b[31mERROR\x1b[0m bevy_asset: Path not found: a.png'),
    line('E', 'platform', 'Failed to open rendernode: No such file or directory'),
    line('I', 'RustStdoutStderr', "thread 'main' panicked at crates/app/src/lib.rs:7:5:"),
    line('I', 'RustStdoutStderr', 'WARN winit: TODO: forward onStart notification'),
  ]
  const found = complaintsOf(lines)
  assert.equal(found.length, 2)
  assert.deepEqual([found[0].isPanic, found[1].count], [true, 2])
  assert.match(found[1].text, /^ERROR bevy_asset: Path not found: a.png/)
})

test('the step of Automatica is the row of the table that lies nearest', () => {
  const rows = rowsOf(readFileSync(new URL('../../../assets/data/graphics.ron', import.meta.url), 'utf8'))
  assert.equal(rows.length, 15)
  assert.deepEqual(rowOf(1, rows), { row: 6, of: 15 })
  assert.deepEqual(rowOf(0.5, rows), { row: 1, of: 15 })
  assert.equal(rowOf(undefined, rows), null)
  const at = (at, lines, row) => ({ at, pixels: [lines * 2, lines], row: { row, of: 15 } })
  assert.deepEqual(restOf([at(1, 720, 6), at(5, 900, 6), at(9, 900, 6), at(30, 900, 6)]), { ...at(30, 900, 6), held: 25, changes: 1 })
  assert.equal(restOf([]), null)
})

test('pictures per second: mean, the bad ones, and how many were late', () => {
  const pace = paceOf([...Array(594).fill(16.7), 40, 40, 40, 40, 40, 120])
  assert.equal(pace.pictures, 600)
  assert.ok(Math.abs(pace.rate - 58.6) < 1, `${pace.rate}`)
  assert.deepEqual([pace.p95, pace.longest, pace.latePerMinute], [16.7, 120, Math.round((6 / 10.2398) * 60)])
})

const FOUND = {
  started: '2026-12-26 11:00:00', seconds: 600, device: { name: 'samsung SM-S948B', Android: '16' }, app: {}, starts: [{ what: 'first', seconds: 6.2 }],
  paces: [
    { level: 'Automatica', what: 'standing', rate: 60, p95: 16.9, longest: 18, latePerMinute: 0, pixels: [3120, 1440], row: { row: 10, of: 15 }, busy: 3.1 },
    { level: 'Automatica', what: 'fighting', rate: 41.5, p95: 31, longest: 240, latePerMinute: 300, pixels: [2560, 1182], row: { row: 6, of: 15 }, busy: 9, note: '3 defeated' },
    { level: 'Alta', what: 'running', rate: 48, p95: 30, longest: 60, latePerMinute: 100, pixels: [3120, 1440], row: null },
  ],
  memory: [{ when: 'at the end', at: 590, total: 900, graphics: 300 }], heat: [{ when: 'at the end', at: 590, celsius: 38, level: 70, status: 2, skin: 40.1, hottest: null }],
  rest: { pixels: [3120, 1440], row: { row: 10, of: 15 }, held: 40, changes: 3 }, proven: ['back key'], failed: [{ step: 'map', reason: 'no time was left for it' }],
  ends: [{ step: 'swinging', why: 'crash native' }], complaints: [], pictures: ['01-title.png'], steps: [], after: ['The app for players is on the phone.'],
}

test('the report begins with the worst and fits on two pages', () => {
  const problems = problemsOf(FOUND).map(({ text }) => text)
  assert.match(problems[0], /ended by itself while swinging: crash native/)
  assert.match(problems[1], /Automatica, fighting: only 41.5/)
  assert.match(problems.at(-1), /map: no time/)
  assert.ok(problems.some(text => text.includes('"moderate"')))
  const many = { ...FOUND, complaints: Array.from({ length: 60 }, (_, i) => ({ isPanic: false, count: 1, text: `ERROR number ${i} ${'x'.repeat(300)}` })) }
  for (const found of [FOUND, many, { started: 'now' }]) {
    const lines = reportOf(found).split('\n')
    assert.ok(lines.length <= 120, `${lines.length} lines`)
    assert.ok(lines.every(line => line.length <= 200), lines.find(line => line.length > 200))
  }
  assert.ok(reportOf(FOUND).indexOf('WHAT IS WRONG') < reportOf(FOUND).indexOf('PICTURES PER SECOND'))
  const played = [{ step: 'new game', result: 'done', seconds: 20 }]
  assert.match(reportOf({ started: 'now', steps: played }), /NOTHING IS WRONG/)
  // Stopped because the phone refused the app, for example: that is no good news.
  const none = reportOf({ started: 'now', steps: [], after: ['Nothing was installed.'] })
  assert.match(none, /NOTHING WAS PLAYED/)
  assert.doesNotMatch(none, /NOTHING IS WRONG/)
})

/** An adb that answers `devices` with one list after the other, and everything else with nothing. */
function fakeAdb(...answers) {
  const folder = mkdtempSync(join(tmpdir(), 'thespade-adb-'))
  const program = join(folder, 'adb')
  writeFileSync(join(folder, 'answers.json'), JSON.stringify(answers))
  writeFileSync(program, `#!/usr/bin/env node
const fs = require('node:fs')
const file = ${JSON.stringify(join(folder, 'answers.json'))}
if (!process.argv.includes('devices')) process.exit(0)
const answers = JSON.parse(fs.readFileSync(file, 'utf8'))
console.log('List of devices attached\\n' + answers[0])
if (answers.length > 1) fs.writeFileSync(file, JSON.stringify(answers.slice(1)))
`)
  chmodSync(program, 0o755)
  return { program, remove: () => rmSync(folder, { recursive: true, force: true }) }
}

test('the script says each fault once and goes on by itself when it is solved', async () => {
  const adb = fakeAdb('', '', 'R5CY1234567 unauthorized usb:1-2', 'R5CY1234567 unauthorized usb:1-2', PIXEL)
  const said = []
  const phone = new Phone({ program: adb.program, say: text => said.push(text), usb: () => [], pause: 10 })
  try { assert.equal(await phone.find(1), 'R5CY1234567') } finally { adb.remove() }
  assert.equal(said.length, 3, said.join('\n'))
  assert.match(said[0], /^No phone is there/)
  assert.match(said[1], /Allow USB debugging/)
  assert.match(said[2], /goes on/)
})

test('whoever has stopped the script is not waited for, and nothing new is begun', async () => {
  const phone = new Phone({ program: 'none', say: () => {}, pause: 1 })
  let looks = 0
  const look = async () => {
    if (++looks === 3) phone.giveUp()
    return { fault: 'locked', say: 'Unlock it' }
  }
  await assert.rejects(phone.settle(look, 1), /stopped/)
  assert.equal(looks, 3)
  await assert.rejects(phone.settle(look, 1), /stopped/)
  assert.equal(looks, 3, 'not even once more')
})

test('without adb it says what to install, and does not wait', async () => {
  const phone = new Phone({ program: '/nowhere/adb', say: () => {}, usb: () => [], pause: 10 })
  await assert.rejects(phone.find(1), /platform-tools/)
})

test('questions to the game are answered in order, and end when the game ends', async () => {
  const server = createServer(socket => {
    let text = ''
    socket.on('data', data => {
      text += data
      const lines = text.split('\n')
      text = lines.pop()
      for (const line of lines) {
        const order = JSON.parse(line)
        if (order.exit) return socket.destroy()
        socket.write(`${JSON.stringify({ ok: true, state: { frame: order.state ? 7 : 0 }, order })}\n`)
      }
    })
  })
  await new Promise(done => server.listen(0, '127.0.0.1', done))
  const phone = { adb: async words => ({ ok: true, out: words[0] === 'forward' ? `${server.address().port}\n` : '', error: '' }) }
  const game = new Game(phone)
  await game.reach(2)
  assert.equal((await game.state()).frame, 7)
  const answers = await game.send({ project: [1, 2, 3] }, { touch: [1, 'start', 5, 5] })
  assert.deepEqual(answers.map(({ order }) => Object.keys(order)[0]), ['project', 'touch'])
  await assert.rejects(game.ask({ exit: true }), /hung up/)
  assert.equal(game.isOpen, false)
  await game.reach(2)
  assert.equal(game.isOpen, true)
  await game.forget()
  server.close()
})

const TEXTS = textsIn('it')

/** The files in the folders with copies that the script has made: `{ folder: { file: bytes } }`. */
const copiesIn = folder => Object.fromEntries(readdirSync(folder).filter(name => statSync(join(folder, name)).isDirectory()).map(name =>
  [name, Object.fromEntries(readdirSync(join(folder, name)).map(file => [file, readFileSync(join(folder, name, file))]))]))

/**
 * The whole hour with a phone that is none; `during(phone, step, tour)` may do something at the beginning of each step. `copy`: a folder with a saved
 * game, which goes to the phone instead of all steps.
 */
async function hour({ minutes = 10, patience = 1, prepare = () => {}, during = () => {}, copy = null } = {}) {
  const phone = await new PretendPhone(TEXTS).open()
  await prepare(phone)
  const folder = mkdtempSync(join(tmpdir(), 'thespade-hour-'))
  const app = join(folder, 'test.apk')
  writeFileSync(app, '')
  const said = []
  phone.say = text => said.push(text)
  const tour = new Tour({ phone, folder, texts: TEXTS, rows: [1], minutes, patience, mover: PretendMover, hero: 'zeno', tempo: 0.002, say: phone.say })
  const steps = STEPS.filter(({ name }) => name !== 'on and on').map(step => ({
    ...step, play: async tour => { await during(phone, step.name, tour); await step.play(tour) },
  }))
  try {
    const report = await tour.run({ app, player: 'players.apk', steps, copy })
    return { phone, found: tour.found, report, said, app, copies: copiesIn(folder) }
  } finally {
    phone.close()
    rmSync(folder, { recursive: true, force: true })
  }
}

test('the whole hour on a phone without faults: every step, every level, and everything as before at the end', async () => {
  const { phone, found, app } = await hour()
  assert.deepEqual(found.failed, [])
  assert.deepEqual(found.ends, [])
  assert.deepEqual(found.paces.map(({ level, what }) => `${level} ${what}`), [
    'Automatica standing', 'Automatica running', 'Automatica swinging', 'Automatica fighting',
    'Bassa standing', 'Bassa running', 'Media standing', 'Media running', 'Alta standing', 'Alta running',
  ])
  assert.deepEqual(found.starts.map(({ what }) => what), ['first', 'second'])
  assert.equal(phone.quality, 'auto')
  assert.deepEqual(phone.installed, [app, 'players.apk'])
  assert.deepEqual(phone.settings, { stay_on_while_plugged_in: '0' })
  assert.deepEqual(phone.saved.place, [0, 0.5, 100], 'the owner begins where the forest begins')
  assert.ok(found.pictures.length >= 8 && found.pictures.at(-1).includes('app-for-players'), found.pictures.join())
})

test('an owner who plays in another language and with other options costs nothing: the words are found, and a new player is measured', async () => {
  for (const language of ['en', 'es']) {
    const { phone, found } = await hour({
      prepare: phone => Object.assign(phone, { texts: textsIn(language), language, isSmooth: false, quality: 'alto' }),
    })
    assert.deepEqual(found.failed, [], language)
    assert.deepEqual(found.steps.filter(({ result }) => result !== 'done'), [], language)
    assert.deepEqual(new Set(phone.counts.slice(0, 5)), new Set(['auto smooth']), 'the four at Automatica, one of them in two halves')
    assert.deepEqual(new Set(phone.counts.slice(5)), new Set(['basso smooth', 'medio smooth', 'alto smooth']))
  }
})

test('a game that ends in the middle is started again, and the hour goes on', async () => {
  let isDone = false
  const { found, report } = await hour({
    during: (phone, step) => { if (step === 'swinging' && !isDone) { isDone = true; phone.end() } },
  })
  assert.deepEqual(found.ends, [{ step: 'swinging', why: 'crash native' }])
  assert.deepEqual(found.failed, [])
  assert.ok(found.paces.some(({ what }) => what === 'swinging'), 'the step has had a second chance')
  assert.match(report.split('WHAT IS WRONG')[1].split('\n')[1], /ended by itself while swinging: crash native/)
})

test('a game that does not start at all ends the hour at once, with all that is known', async () => {
  const { found, phone } = await hour({ patience: 0.05, prepare: phone => { phone.start = () => {} } })
  assert.ok(found.failed.some(({ reason }) => /does not start/.test(reason)), JSON.stringify(found.failed))
  assert.equal(phone.installed.length, 2, 'the app for players is there all the same')
})

const SKIP = { skip: process.platform === 'win32' && 'the folder of the app needs sh' }
/** What somebody has saved, with the copy before it, and a write that was broken off when the app was replaced. */
const MINE = {
  'thespade.db': databaseOf({ hero: 'toro', place: [7, 8, 9], words: 'nobody reads this' }),
  'thespade.backup.db': databaseOf({ hero: 'toro', place: [1, 2, 3] }), 'thespade.db-journal': databaseOf({ pages: [1, 2] }),
}
const OTHER = { 'thespade.db': databaseOf({ hero: 'iara', place: [4, 5, 6] }) }
const lay = (phone, files, folder = 'files') => { for (const [name, bytes] of Object.entries(files)) phone.disk.set(`${folder}/${name}`, bytes) }
/** All files of the app, to be compared. */
const filesOf = ({ disk }) => Object.fromEntries([...disk].map(([name, bytes]) => [name, bytes.toString('latin1')]).sort())
const asFiles = (files, folder = 'files') => Object.fromEntries(Object.entries(files).map(([name, bytes]) => [`${folder}/${name}`, bytes.toString('latin1')]).sort())
const COMMAND = /^ +node \S+phone\.mjs --give-back \S+saved-game$/m

test('a saved game that was there before comes back as a whole; its copy lies on the laptop, and nobody reads what is in it', SKIP, async () => {
  const { phone, found, report, said, copies } = await hour({ prepare: phone => lay(phone, MINE) })
  assert.deepEqual(found.failed, [])
  assert.deepEqual(filesOf(phone), asFiles(MINE), 'the same files, and none of the script beside them')
  assert.deepEqual(copies, { 'saved-game': MINE })
  assert.ok(found.after.some(text => /before is back: Continua goes on with it\. A copy of it lies in \S+saved-game/.test(text)), found.after.join())
  assert.equal(phone.installed.at(-1), 'players.apk')
  for (const text of [said.join('\n'), report, JSON.stringify(found)]) assert.doesNotMatch(text, /nobody reads this/)
})

test('an app for players that is refused at the end costs nobody the saved game', SKIP, async () => {
  const { phone, found, report, said, copies, app } = await hour({
    prepare: phone => { lay(phone, MINE); phone.refusals['players.apk'] = 'Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE: signatures do not match]' },
  })
  assert.deepEqual(phone.installed, [app])
  assert.deepEqual(filesOf(phone), asFiles(MINE))
  assert.deepEqual(copies, { 'saved-game': MINE })
  assert.match(found.failed[0].reason, /app for players is NOT on the phone: it has another key.*do not remove it/)
  assert.ok(found.after.some(text => /copy of it lies in \S+saved-game/.test(text)), found.after.join())
  assert.match(report, COMMAND)
  assert.doesNotMatch(`${said.join()} ${report}`, /by hand/, 'whoever removes the app now loses his game')
})

test('a saved game that does not go back is named with its copy and the command that brings it back', SKIP, async () => {
  // Once the phone has no room, and once it is gone.
  for (const what of ['cp kept', 'run-as']) {
    const { phone, found, report, copies } = await hour({
      prepare: phone => lay(phone, MINE), during: (phone, step) => { if (step === 'sheet') phone.answers[what] = '' },
    })
    assert.match(found.failed.at(-1).reason, /saved game .* NOT back/)
    assert.ok(!found.after.some(text => / is back/.test(text)), found.after.join())
    assert.match(report, COMMAND)
    assert.deepEqual(copies, { 'saved-game': MINE })
    assert.equal(phone.disk.get('kept/thespade.db').compare(MINE['thespade.db']), 0, 'the one on the phone waits there')
    assert.equal(phone.installed.length, 1, 'only the app for tests lets a saved game in, so it stays')
  }
})

test('as long as there is no whole copy of a saved game nothing is played', SKIP, async () => {
  // Once a part gets lost on the way, once the phone has no room, and once it lets nobody into the folder of the app.
  for (const [what, answer] of [['cat kept/thespade.db', 'a part'], ['mkdir kept.new', 'refused'], ['run-as', 'run-as: package not debuggable']]) {
    const { phone, found, copies } = await hour({ prepare: phone => { lay(phone, MINE); phone.answers[what] = answer } })
    assert.match(found.failed[0].reason, /saved game.*cop.*nothing is played/, what)
    assert.deepEqual(found.paces, [])
    assert.deepEqual(filesOf(phone), asFiles(MINE), what)
    assert.deepEqual(copies, {}, 'a part of a copy would only deceive')
    assert.ok(!found.after.some(text => /this script has played/.test(text)), found.after.join())
    assert.equal(phone.installed.at(-1), 'players.apk')
  }
})

test('a game that reads its store slowly does not cost anybody what is in it', SKIP, async () => {
  // At its first title it says that nothing is saved. The phone knows better, or, if that one lets nobody in, the game itself a little later.
  const slowly = phone => {
    const state = phone.state.bind(phone)
    let looks = 0
    phone.state = () => (looks++ < 3 ? { ...state(), saved: null } : state())
  }
  const known = await hour({ prepare: phone => { lay(phone, MINE); slowly(phone) } })
  assert.deepEqual(filesOf(known.phone), asFiles(MINE))
  assert.deepEqual(known.copies, { 'saved-game': MINE })
  assert.ok(known.found.after.some(text => /before is back\. A copy/.test(text)), 'perhaps there were only options, so it promises no Continua')
  const unknown = await hour({ prepare: phone => { lay(phone, MINE); slowly(phone); phone.answers['run-as'] = '' } })
  assert.match(unknown.found.failed[0].reason, /saved game.*nothing is played/)
  assert.deepEqual(filesOf(unknown.phone), asFiles(MINE))
})

test('a cable that is touched while the saved game is put aside does not make it look as if there was none', SKIP, async () => {
  let silent = 2
  const { phone, found, copies } = await hour({
    prepare: phone => { lay(phone, MINE); phone.answers['elif'] = () => (silent-- > 0 ? '' : undefined) },
  })
  assert.deepEqual(found.failed, [])
  assert.deepEqual(filesOf(phone), asFiles(MINE))
  assert.deepEqual(copies, { 'saved-game': MINE })
})

test('what a broken-off run has put aside comes back, and what lies in its place is not lost either', SKIP, async () => {
  const lie = phone => { lay(phone, MINE, 'kept'); lay(phone, OTHER) }
  const { phone, found, copies } = await hour({ prepare: lie })
  assert.deepEqual(filesOf(phone), asFiles(MINE))
  assert.deepEqual(copies, { 'saved-game': MINE, 'other-game': OTHER })
  assert.ok(found.after.some(text => /Another game .*--give-back \S+other-game$/s.test(text)), found.after.join())
  // Without a copy of the other one it must not be replaced: both stay where they are, and the report says so.
  const half = await hour({ prepare: phone => { lie(phone); phone.answers['cat files/thespade.db'] = '' } })
  assert.match(half.found.failed[0].reason, /nothing is played/)
  assert.deepEqual(filesOf(half.phone), { ...asFiles(OTHER), ...asFiles(MINE, 'kept') })
  assert.ok(half.found.after.some(text => /still waits inside the app: do not remove.*Start this script again/.test(text)), half.found.after.join())
  // The one that was put aside goes back even if there is no copy of it on this computer.
  const back = await hour({ prepare: phone => { lie(phone); phone.answers['cat kept/thespade.db'] = '' } })
  assert.match(back.found.failed[0].reason, /nothing is played/)
  assert.deepEqual(filesOf(back.phone), asFiles(MINE))
})

test('a copy on the laptop goes back to the phone, and the one that it replaces is copied before', SKIP, async () => {
  const folder = mkdtempSync(join(tmpdir(), 'thespade-copy-'))
  try {
    for (const [name, bytes] of Object.entries(MINE)) writeFileSync(join(folder, name), bytes)
    const { phone, found, copies } = await hour({ copy: folder, prepare: phone => lay(phone, OTHER) })
    assert.deepEqual([found.failed, found.steps], [[], []])
    assert.deepEqual(filesOf(phone), asFiles(MINE))
    assert.deepEqual(copies, { 'saved-game': OTHER })
    assert.ok(found.after.some(text => /Another game .*--give-back \S+saved-game$/s.test(text)), found.after.join())
    assert.equal(phone.installed.at(-1), 'players.apk')
    // As the report of a failed run asks for it: the same game still waits on the phone, so it is no other one.
    const again = await hour({ copy: folder, prepare: phone => { lay(phone, MINE, 'kept'); lay(phone, OTHER) } })
    assert.deepEqual(filesOf(again.phone), asFiles(MINE))
    assert.equal(again.found.after.filter(text => /Another game/.test(text)).length, 1, again.found.after.join())
    // If it does not get there as a whole, everything stays as it was.
    const broken = await hour({ copy: folder, prepare: phone => { lay(phone, OTHER); phone.answers['cat > kept.new/thespade.db'] = '' } })
    assert.match(broken.found.failed[0].reason, /not reach the phone/)
    assert.deepEqual(filesOf(broken.phone), asFiles(OTHER))
  } finally { rmSync(folder, { recursive: true, force: true }) }
})

test('whoever stops the script in the middle gets everything back, and nothing starts the game again', SKIP, async () => {
  const { phone, found, app } = await hour({
    prepare: phone => lay(phone, MINE),
    during: (phone, step, tour) => { if (step === 'fighting') setTimeout(() => { phone.asked.push('STOP'); tour.stop() }, 5) },
  })
  assert.deepEqual(filesOf(phone), asFiles(MINE))
  assert.deepEqual(phone.settings, { stay_on_while_plugged_in: '0' })
  assert.equal(found.steps.at(-1).step, 'fighting')
  assert.deepEqual(found.failed, [], 'to be stopped is no fault of the game')
  assert.equal(phone.isRunning, false)
  assert.ok(!phone.asked.slice(phone.asked.indexOf('STOP')).some(line => line.includes('am start')))
  assert.deepEqual(phone.installed, [app], 'whoever stops the script does not want to wait for the other one')
  assert.ok(found.after.some(text => /app for tests is still on the phone.*adb install -r players\.apk/s.test(text)), found.after.join())
})

test('the game is ended in one breath with giving back what was saved, and nothing that it has written stays beside that', SKIP, async () => {
  // The first command that ends it gets lost, so it still runs when its files are replaced. A write that was broken off has left a journal.
  const { phone, found } = await hour({
    prepare: phone => lay(phone, OTHER),
    during: (phone, step) => {
      if (step !== 'sheet') return
      lay(phone, { 'thespade.db-journal': databaseOf({ pages: [3] }) })
      phone.answers['am force-stop thespade.adventures'] = command => (command.includes('run-as') ? undefined : '')
      phone.pid = async () => null
    },
  })
  assert.deepEqual(found.failed, [])
  assert.deepEqual(filesOf(phone), asFiles(OTHER))
  const back = phone.asked.find(line => line.includes('echo back'))
  assert.match(back, /^am force-stop thespade\.adventures && run-as thespade\.adventures /)
})

test('a run through the forest ends at once when the game is gone', async () => {
  const state = { hero: { at: [0, 0, 0], way: 'Free' }, places: { seeds: [[99, 0, 0]], altars: [], heart: [0, 0, 0] } }
  const player = { state, runTo: async () => { throw new GameOver('gone') }, letGoOfEverything: async () => {} }
  const began = Date.now()
  await assert.rejects(new MOVERS.keys(player).run(5), GameOver)
  assert.ok(Date.now() - began < 2000)
})

test('bytes go through adb as they are, in both directions', SKIP, async () => {
  const folder = mkdtempSync(join(tmpdir(), 'thespade-adb-'))
  const program = join(folder, 'adb')
  writeFileSync(program, '#!/bin/sh\ncase "$1" in shell) cat > "$0.bytes" ;; *) cat "$0.bytes" ;; esac\n', { mode: 0o755 })
  try {
    const phone = new Phone({ program })
    const bytes = Buffer.from(Array.from({ length: 200_000 }, (_, i) => (i * 7) % 256))
    await phone.adb(['shell', 'take this'], { input: bytes })
    assert.equal(bytes.compare((await phone.adb(['exec-out', 'give it'], { isBinary: true })).out), 0)
  } finally { rmSync(folder, { recursive: true, force: true }) }
})

test('a picture that came too early is taken again: the curtain of the game is black, and the home screen stands upright', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'thespade-pictures-'))
  const [black, home, game] = [pngOf(240, 108, 60), pngOf(108, 240, 3000), pngOf(240, 108, 3000)]
  const phone = Object.assign(new PretendPhone(TEXTS), { isRunning: true, early: [black, home, black, game] })
  try {
    const tour = new Tour({ phone, folder, texts: TEXTS, rows: [1], minutes: 1, mover: PretendMover, hero: 'zeno', tempo: 0.002 })
    await tour.picture('pause')
    assert.deepEqual(readFileSync(join(folder, '01-pause.png')), game)
    // A tablet may stand upright for good. Better such a picture than none.
    phone.early = Array(100).fill(home)
    await tour.picture('map')
    assert.deepEqual(readFileSync(join(folder, '02-map.png')), home)
    assert.ok(phone.early.length > 80, `${100 - phone.early.length} pictures for one`)
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
})

test('what lies in front of the game is never photographed', async () => {
  const { found } = await hour({ prepare: phone => { phone.answers['mCurrentFocus'] = 'mCurrentFocus=Window{1 u0 com.whatsapp/Home}' } })
  assert.deepEqual(found.pictures, [])
  assert.ok(found.failed.some(({ reason }) => /com\.whatsapp/.test(reason)))
})
