// The driver for the simulator of a Mac, with a simulator that is none: so it can be tried where there is no Mac.
//   node --test e2e/touch/simulator.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { PretendPhone } from './phone/pretend.mjs'
import { choose, playInSimulator } from './simulator.mjs'

const device = (name, udid) => ({ name, udid, isAvailable: true, state: 'Shutdown' })
const LIST = {
  devices: {
    'com.apple.CoreSimulator.SimRuntime.iOS-18-6': [device('iPhone 16 Pro', 'old')],
    'com.apple.CoreSimulator.SimRuntime.iOS-26-10': [device('iPhone 17 Pro', 'A'), device('iPhone 17', 'B'), device('iPad Pro 13-inch (M5)', 'C'), device('iPad mini (A17 Pro)', 'D')],
    'com.apple.CoreSimulator.SimRuntime.iOS-26-5': [device('iPhone 17 Pro', 'E')],
    'com.apple.CoreSimulator.SimRuntime.watchOS-26-5': [device('Apple Watch Series 11 (46mm)', 'F')],
    'com.apple.CoreSimulator.SimRuntime.iOS-27-0': [],
  },
}

/** Answers like `simctl`. Its game is the one of the pretended phone, and lives in this very process. */
class PretendSimulator {
  constructor() { Object.assign(this, { asked: [], phone: null, isStopped: false, pid: process.pid }) }

  async run(words, { env = {} } = {}) {
    this.asked.push(words.join(' '))
    const [what] = words
    if (what === 'list') return JSON.stringify(LIST)
    if (what === 'uninstall') throw new Error('it is not there')
    if (what === 'io') writeFileSync(words.at(-1), 'the whole screen')
    if (what === 'terminate') { this.phone?.close(); this.phone = null }
    if (what !== 'launch') return ''
    if (words.at(-1) !== 'thespade.adventures') { if (this.phone) this.phone.isDrawing = false; return 'com.apple.Preferences: 1\n' }
    if (!this.phone) {
      this.phone = new PretendPhone({ titolo: 'T', 'titolo-tocca': 'Tocca' })
      const { phone } = this
      const [obey, state] = [phone.obey.bind(phone), phone.state.bind(phone)]
      phone.obey = order => { if (order.picture) writeFileSync(order.picture, 'the game'); return obey(order) }
      phone.state = () => (phone.isDrawing ? state() : { ...state(), frame: 7 })
      phone.start()
      await phone.open(Number(env.SIMCTL_CHILD_THESPADE_PORT))
    }
    this.phone.isDrawing = true
    return `thespade.adventures: ${this.pid}\n`
  }

  follow(words, onLine) {
    this.asked.push(words.join(' '))
    this.tell = onLine
    return { stop: () => { this.isStopped = true } }
  }
}

test('the newest iOS that has such a device is taken, and otherwise one reads what there is', () => {
  assert.equal(choose(LIST, 'iPhone').udid, 'A')
  assert.deepEqual(choose(LIST, 'iPhone 17'), { udid: 'B', name: 'iPhone 17', system: 'iOS 26.10' })
  assert.equal(choose(LIST, 'iPad mini').udid, 'D')
  assert.equal(choose(LIST, 'E').system, 'iOS 26.5', 'by its number')
  assert.throws(() => choose(LIST, 'Vision'), /no Vision\. It has: iPhone 17 Pro \(iOS 26\.10\), .*iPhone 16 Pro \(iOS 18\.6\)$/)
  assert.throws(() => choose({ devices: {} }, 'iPhone'), /nothing at all/)
})

test('the app is played without a Mac, goes to the back and comes again, and nothing is left behind', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'simulator-'))
  const control = new PretendSimulator()
  const has = part => control.asked.some(line => line.includes(part))
  try {
    const driver = await playInSimulator({ app: folder, device: 'iPad', folder, control })
    assert.match(driver.version, /iPad Pro 13-inch \(M5\) with iOS 26\.10/)
    assert.ok(has('bootstatus C -b') && has(`install C ${folder}`) && has('process == "TheSpade"') && has(`launch --stderr=${folder}/program-1.txt C`))
    const [another, game] = ['launch C com.apple.Preferences', 'launch --stderr'].map(start => control.asked.findIndex(line => line.startsWith(start)))
    assert.ok(another >= 0 && another < game, 'the other app has its slow first time before the game')
    assert.equal((await driver.state()).screen, 'Title')
    await driver.touch(1, 'start', 10, 20)
    await assert.rejects(driver.key('Enter', true), /nobody has a keyboard/)
    assert.equal(driver.pressBack, undefined, 'there is no such key')

    await driver.picture(join(folder, 'title.png'))
    assert.ok(existsSync(join(folder, 'title.png')) && existsSync(join(folder, 'title-screen.png')))

    assert.ok(await driver.isInFront())
    await driver.home()
    assert.ok(!await driver.isInFront() && await driver.isAlive())
    await driver.comeBack()
    assert.ok(control.asked.includes('launch C thespade.adventures') && await driver.isInFront())

    const { port } = control.phone.server.address()
    await driver.restart()
    assert.equal((await driver.state()).screen, 'Title')
    assert.equal(control.phone.server.address().port, port)
    control.tell('12:00:00 E TheSpade[1:2] something')
    await driver.close()
    assert.equal(await driver.state(), null)
    assert.deepEqual([driver.errors, driver.messages.length], [[], 1])
    assert.ok(existsSync(join(folder, 'log.txt')))
    assert.ok(control.isStopped && has('terminate C thespade.adventures') && has('shutdown C'))
  } finally {
    control.phone?.close()
    rmSync(folder, { recursive: true })
  }
})

test('a game that has ended is an error, also if nobody asked it for anything', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'simulator-'))
  try {
    const control = new PretendSimulator()
    const driver = await playInSimulator({ app: folder, device: 'iPhone', folder, control })
    // No program has this number.
    control.pid = 2 ** 30
    await driver.comeBack()
    writeFileSync(join(folder, 'program-1.txt'), "thread 'main' panicked at sound.rs:1:\nno device\n")
    await driver.close()
    assert.deepEqual(driver.errors, ['the app has ended by itself', "thread 'main' panicked at sound.rs:1:"])

    // It never comes to its hooks: then nobody waits for five minutes.
    const broken = new PretendSimulator()
    broken.pid = 2 ** 30
    const { run } = broken
    broken.run = async (words, ...more) => { const answer = await run.call(broken, words, ...more); if (words[0] === 'launch') broken.phone.end(); return answer }
    writeFileSync(join(folder, 'program-1.txt'), "thread 'main' panicked at window.rs:1:\nno chip\n")
    await assert.rejects(playInSimulator({ app: folder, device: 'iPhone', folder, control: broken }), /has ended before it could answer.* panicked at window\.rs/)
    assert.ok(broken.isStopped && broken.asked.some(line => line.startsWith('shutdown')), 'nothing is left behind')
  } finally {
    rmSync(folder, { recursive: true })
  }
})
