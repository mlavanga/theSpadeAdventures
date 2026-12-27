// With which key an app is signed, and what the script does about it before it touches a phone.
//   node --test e2e/touch/phone/signature.test.mjs
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { keyFault } from './faults.mjs'
import { signerOf } from './signature.mjs'

const SCRIPT = fileURLToPath(new URL('../phone.mjs', import.meta.url))
const [V2, V3, V31, FILLING] = [0x7109871a, 0xf05368c0, 0x1b93ad61, 0x42726577]

const number = value => { const bytes = Buffer.alloc(4); bytes.writeUInt32LE(value); return bytes }
const long = value => { const bytes = Buffer.alloc(8); bytes.writeBigUInt64LE(BigInt(value)); return bytes }
/** With its length in front, like every part of a signature. */
const part = (...parts) => { const all = Buffer.concat(parts.map(one => Buffer.from(one))); return Buffer.concat([number(all.length), all]) }

const signerWith = certificate => {
  const digests = part(part(number(0x0103), part(Buffer.alloc(32, 7))), part(number(0x0421), part(Buffer.alloc(32, 8))))
  const certificates = part(part(certificate), part('the one of whoever vouches for it'))
  return part(part(digests, certificates, part()), part(part(number(0x0103), part('signature'))), part('public key'))
}

/** The smallest app that is signed: its files, the block with the signatures, the list of the files, and the end. `pairs` are `[kind, bytes]`. */
function appWith(pairs, { comment = '', magic = 'APK Sig Block 42' } = {}) {
  const [files, list] = ['PK\x03\x04 the files', 'PK\x01\x02 the list of the files'].map(text => Buffer.from(text, 'latin1'))
  const inside = Buffer.concat(pairs.flatMap(([kind, bytes]) => [long(bytes.length + 4), number(kind), bytes]))
  const size = long(inside.length + 24)
  const block = pairs.length ? Buffer.concat([size, inside, size, Buffer.from(magic)]) : Buffer.alloc(0)
  const end = Buffer.alloc(22)
  end.write('PK\x05\x06', 'latin1')
  end.writeUInt32LE(list.length, 12)
  end.writeUInt32LE(files.length + block.length, 16)
  end.writeUInt16LE(comment.length, 20)
  return Buffer.concat([files, block, list, end, Buffer.from(comment, 'latin1')])
}
const signedBy = certificate => appWith([[V2, part(signerWith(certificate))]])
const sha256 = text => createHash('sha256').update(text).digest('hex')

/** A folder for one test. */
async function within(play) {
  const folder = mkdtempSync(join(tmpdir(), 'thespade-key-'))
  const put = (name, bytes) => { writeFileSync(join(folder, name), bytes, { mode: 0o755 }); return join(folder, name) }
  try { return await play(folder, put) } finally { rmSync(folder, { recursive: true, force: true }) }
}

test('the key of an app is read out of the app itself, from the newest kind of signature that it has', () => within((_, put) => {
  const [two, three, last] = ['of kind 2', 'of kind 3', 'of kind 3.1'].map(signerWith)
  const read = (...all) => signerOf(put('some.apk', appWith(...all)))?.sha256
  assert.equal(read([[V2, part(two)]]), sha256('of kind 2'))
  assert.equal(read([[FILLING, Buffer.alloc(900)], [V2, part(two)], [V3, part(three)]]), sha256('of kind 3'))
  assert.equal(read([[V31, part(last)], [V3, part(three)], [V2, part(two)]]), sha256('of kind 3.1'))
  assert.equal(read([[V2, part(three, two)]]), sha256('of kind 3'), 'the first one of several signers')
  assert.equal(read([[V2, part(two)]], { comment: 'a comment with a false end: PK\x05\x06 and twenty more letters' }), sha256('of kind 2'))
}))

test('the key that the tools of Android make for trials is known by its name', () => within((_, put) => {
  assert.equal(signerOf(put('a.apk', signedBy('C=US, O=Android, CN=Android Debug'))).isForTrials, true)
  assert.equal(signerOf(put('b.apk', signedBy('CN=Somebody'))).isForTrials, false)
}))

test('what has no signature, or none that can be read, has no key either', () => within((_, put) => {
  const good = [[V2, part(signerWith('of kind 2'))]]
  const cases = {
    'an app without a signature': appWith([]),
    'only a kind that nobody knows': appWith([[FILLING, Buffer.alloc(40)]]),
    'another block at this place': appWith(good, { magic: 'APK Sig Block 41' }),
    'a signature without a signer': appWith([[V2, part()]]),
    'a length that leads out of the file': appWith([[V2, Buffer.concat([number(5000), Buffer.alloc(40)])]]),
    'half an app': appWith(good).subarray(0, 60),
    'its second half': appWith(good).subarray(60),
    'no app at all': Buffer.from('<html>not found</html>'),
    'nothing': Buffer.alloc(0),
  }
  for (const [what, bytes] of Object.entries(cases)) assert.equal(signerOf(put('some.apk', bytes)), null, what)
  assert.equal(signerOf('/nowhere/some.apk'), null)
}))

const [GAME, TRIALS] = [{ sha256: 'c65a4a7e415f', isForTrials: false }, { sha256: '6f123cc54fc7', isForTrials: true }]
const WITH_KEY = 'THESPADE_KEY=\\S+ THESPADE_KEY_PASSWORD_FILE=\\S+ cargo xtask android'

test('different keys are named with the command that builds the right app; what nobody can read is left to adb', () => {
  for (const [app, player] of [[GAME, GAME], [TRIALS, { ...TRIALS }], [null, GAME], [TRIALS, null], [null, null]]) assert.equal(keyFault(app, player), null)
  assert.match(keyFault(TRIALS, GAME).say, new RegExp(`6f123cc5.*c65a4a7e.*Nothing has been changed.*${WITH_KEY} --test$`, 's'))
  assert.match(keyFault(TRIALS, GAME, true).say, new RegExp(`${WITH_KEY} --emulator$`))
  assert.match(keyFault(GAME, TRIALS).say, new RegExp(`${WITH_KEY}$`), 'here the one for players is the wrong one')
})

/** An adb with one phone that is unlocked. It gives `install` as the answer to every installation, perhaps slowly, and writes down whatever it is asked. */
function fakeAdb(put, install, isSlow = false) {
  const program = put('adb', `#!/bin/sh
echo "$*" >> "$0.asked"
case "$*" in
  "devices -l") echo "R5CY1234567 device usb:1-2 model:SM_S948B" ;;
  *mWakefulness=*) echo "showing=false mWakefulness=Awake" ;;
  *" install "*) ${isSlow ? 'sleep 20' : ':'}; echo "${install}"; exit 1 ;;
esac
`)
  return { program, asked: () => (existsSync(`${program}.asked`) ? readFileSync(`${program}.asked`, 'utf8').trim().split('\n') : []) }
}

/** Runs the whole script, but for no longer than a minute. As in a terminal, `signal` reaches adb as well; it is sent as soon as `when(said)` is true. */
function run(options, { signal = null, when = () => false } = {}) {
  return new Promise(done => {
    const words = Object.entries(options).flatMap(([name, value]) => [`--${name}`, value])
    const child = spawn(process.execPath, [SCRIPT, ...words], { detached: true, timeout: 60_000, killSignal: 'SIGKILL' })
    const outputs = [child.stdout, child.stderr]
    let said = ''
    for (const stream of outputs) stream.on('data', data => { said += data })
    const timer = setInterval(() => {
      if (!signal || !when(said)) return
      clearInterval(timer)
      // Whoever closes the terminal reads nothing any more.
      if (signal === 'SIGHUP') for (const stream of outputs) stream.destroy()
      process.kill(-child.pid, signal)
    }, 50)
    child.on('close', code => { clearInterval(timer); done({ code, said }) })
  })
}

const SKIP = { skip: process.platform === 'win32' && 'the pretended adb is a script for sh' }

test('apps with different keys end the trial before the phone is touched', SKIP, () => within(async (folder, put) => {
  const adb = fakeAdb(put, 'Success')
  const [app, player, out] = [put('test.apk', signedBy('CN=Android Debug')), put('players.apk', signedBy('CN=The Game')), join(folder, 'out')]
  const { code, said } = await run({ adb: adb.program, app, player, out })
  assert.equal(code, 2)
  assert.match(said, new RegExp(`${WITH_KEY} --test`))
  assert.deepEqual(adb.asked(), ['devices -l'], 'it has looked who is there, and nothing else')
  assert.ok(!existsSync(out))
}))

test('with the same key, with one that nobody can read, and without an app for players it goes on', SKIP, () => within(async (folder, put) => {
  const app = put('test.apk', signedBy('CN=The Game'))
  const players = [put('players.apk', signedBy('CN=The Game')), put('unsigned.apk', appWith([])), 'none']
  await Promise.all(players.map(async (player, i) => {
    const adb = fakeAdb((name, bytes) => put(`${name}-${i}`, bytes), 'Failure [INSTALL_FAILED_OLDER_SDK]')
    const { said } = await run({ adb: adb.program, app, player, out: join(folder, `out-${i}`) })
    assert.ok(adb.asked().includes(`-s R5CY1234567 install -r -d ${app}`), said)
    assert.ok(!adb.asked().some(line => line.includes('install') && line.includes('player')), 'what has never been replaced is not put back')
  }))
}))

/** Whatever would change something, or start something, on a phone where nothing was installed. */
const TOUCHES = /uninstall|pm clear|force-stop|am start|run-as|players\.apk/

test('an app with another key on the phone: the owner reads that nothing has been changed, and Ctrl+C leaves it so', SKIP, () => within(async (folder, put) => {
  const [app, player] = ['test.apk', 'players.apk'].map(name => put(name, signedBy('CN=The Game')))
  await Promise.all(['SIGINT', 'SIGHUP'].map(async signal => {
    const adb = fakeAdb((name, bytes) => put(`${name}-${signal}`, bytes), 'Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE: Existing package signatures do not match]')
    const { code, said } = await run({ adb: adb.program, app, player, out: join(folder, signal) }, { signal, when: said => /Ctrl\+C/.test(said) })
    assert.equal(code, 1)
    assert.match(said, /Nothing has been changed.*remove it by hand \(its saved game goes too\).*Ctrl\+C/)
    const report = readFileSync(join(folder, signal, 'report.txt'), 'utf8')
    assert.match(report, /Nothing was installed/)
    assert.doesNotMatch(report, /still on the phone|this script has played/)
    assert.ok(!adb.asked().some(line => TOUCHES.test(line)), adb.asked().join('\n'))
  }))
}))

test('Ctrl+C in the middle of the first installation: the report does not claim to know which app is there', SKIP, () => within(async (folder, put) => {
  const adb = fakeAdb(put, 'Success', true)
  const [app, player] = ['test.apk', 'players.apk'].map(name => put(name, signedBy('CN=The Game')))
  const isRunning = () => adb.asked().some(line => line.includes(' install '))
  const { code } = await run({ adb: adb.program, app, player, out: join(folder, 'out') }, { signal: 'SIGINT', when: isRunning })
  assert.equal(code, 1)
  const report = readFileSync(join(folder, 'out', 'report.txt'), 'utf8')
  assert.match(report, /Nothing was played: the saved game on the phone is as it was\..*adb install -r \S+players\.apk/s)
  assert.doesNotMatch(report, /Nothing was installed/)
  assert.equal(adb.asked().filter(line => line.includes(' install ')).length, 1)
  assert.ok(!adb.asked().some(line => TOUCHES.test(line)), adb.asked().join('\n'))
}))
