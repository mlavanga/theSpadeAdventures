// The phone, as adb shows it.
import { execFile, spawn } from 'node:child_process'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { setTimeout as sleep } from 'node:timers/promises'
import { chooseDevice, installFault, lockFault, roomFault } from './faults.mjs'
import { devicesOf, frameOf, lockOf, roomOf } from './reads.mjs'

export const APP = 'thespade.adventures'
export const ACTIVITY = `${APP}/android.app.NativeActivity`

/** The adb of Android Studio, or the one on the PATH. */
export function usualAdb() {
  const own = join(process.env.ANDROID_HOME ?? join(homedir(), 'Android', 'Sdk'), 'platform-tools', process.platform === 'win32' ? 'adb.exe' : 'adb')
  return existsSync(own) ? own : 'adb'
}

/** What hangs at the USB ports of a Linux computer; elsewhere nobody knows. */
export function usbDevices(folder = '/sys/bus/usb/devices') {
  const read = file => { try { return readFileSync(file, 'utf8').trim() } catch { return '' } }
  let names = []
  try { names = readdirSync(folder) } catch { return [] }
  return names.filter(name => /^\d+-[\d.]+$/.test(name)).map(name => ({
    vendor: read(join(folder, name, 'idVendor')),
    name: read(join(folder, name, 'product')),
    interfaces: names.filter(other => other.startsWith(`${name}:`)).map(part =>
      ['bInterfaceClass', 'bInterfaceSubClass', 'bInterfaceProtocol'].map(what => read(join(folder, part, what))).join('')),
  }))
}

export class Phone {
  /** `say` tells the owner something. `wanted` is a serial number, or null for the only device there is. */
  constructor({ program = usualAdb(), wanted = null, say = console.log, usb = usbDevices, pause = 1000 } = {}) {
    Object.assign(this, { program, wanted, say, usb, pause, serial: null, isGivenUp: false })
  }

  /** Runs adb and never throws. `input`: bytes for the command to read. */
  adb(words, { seconds = 30, isBinary = false, input = null } = {}) {
    const all = this.serial ? ['-s', this.serial, ...words] : words
    return new Promise(done => {
      const options = { timeout: seconds * 1000, killSignal: 'SIGKILL', maxBuffer: 1 << 28, encoding: isBinary ? 'buffer' : 'utf8' }
      const child = execFile(this.program, all, options, (error, out, err) => done({
        ok: !error, out, error: `${err}`.trim() || (error?.killed ? `no answer within ${seconds} s` : error?.message ?? ''),
        isLate: Boolean(error?.killed), isMissing: error?.code === 'ENOENT',
      }))
      if (!input) return
      // A command that ends before it has read everything says so itself.
      child.stdin.on('error', () => {})
      child.stdin.end(input)
    })
  }

  /** A command on the phone; an empty answer if there is none. */
  async shell(command, options) {
    const { out } = await this.adb(['shell', command], options)
    return String(out ?? '').replace(/\r/g, '').trim()
  }

  /** The owner has stopped the script: nothing waits for him any more. */
  giveUp() {
    this.isGivenUp = true
  }

  /**
   * Repeats `look` until it finds nothing wrong any more: `{ fault, say }` or something else, which is returned. Says every new fault once,
   * and again after half a minute. Gives up after `minutes`, or at once if the owner has stopped the script.
   */
  async settle(look, minutes) {
    const start = Date.now()
    let told = { fault: null, at: 0 }
    const stopped = fault => Object.assign(new Error('the script was stopped'), { fault })
    for (;;) {
      if (this.isGivenUp) throw stopped(told.fault)
      const found = await look()
      if (!found?.fault) {
        if (told.fault) this.say('Thank you, it goes on.')
        return found
      }
      if (this.isGivenUp) throw stopped(found.fault)
      if (found.fault !== told.fault || Date.now() - told.at > 30_000) {
        this.say(found.say)
        told = { fault: found.fault, at: Date.now() }
      }
      if (found.isFinal || Date.now() - start > minutes * 60_000) throw Object.assign(new Error(found.say), { fault: found.fault })
      await sleep(this.pause)
    }
  }

  /** Waits for exactly one device that takes commands. */
  async find(minutes = 15) {
    let restarts = 0
    let unseen = 0
    const { serial } = await this.settle(async () => {
      const answer = await this.adb(['devices', '-l'], { seconds: 20 })
      if (answer.isMissing) {
        return { fault: 'no adb', isFinal: true, say: `There is no adb: install the "platform-tools" of Android Studio, or name the program with --adb (tried ${this.program}).` }
      }
      const found = chooseDevice({ devices: devicesOf(answer.out ?? ''), usb: this.usb(), wanted: this.wanted })
      // The daemon of adb sometimes misses a phone that was plugged in while it slept. Nobody else is disturbed: there is no other device. A
      // virtual one needs no cable, and its daemon may serve somebody else.
      unseen = ['unseen', 'offline'].includes(found.fault) ? unseen + 1 : 0
      if (unseen > 8 && restarts < 2 && !/^emulator-/.test(this.wanted ?? '') && devicesOf(answer.out ?? '').length <= 1) {
        restarts++
        unseen = 0
        await this.adb(['kill-server'])
        await this.adb(['start-server'])
      }
      return found
    }, minutes)
    this.serial = serial
    return serial
  }

  get isEmulator() {
    return /^emulator-/.test(this.serial ?? '')
  }

  /** Waits until the screen is on and nobody has to unlock it. Wakes it first, and wipes away a lock without a code. */
  async unlock(minutes = 15) {
    const look = async () => lockFault(lockOf(await this.shell('dumpsys window policy; dumpsys power | grep mWakefulness=')))
    for (let tries = 0; tries < 3; tries++) {
      if (!await look()) return
      await this.shell('input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard', { seconds: 10 })
      await sleep(700)
    }
    await this.settle(look, minutes)
  }

  /**
   * Installs an app over the one that is there, whose saved game stays. Whatever is in the way it tells the owner, and waits for him. `isReturn`:
   * the one that is there is the app for tests.
   */
  async install(app, minutes = 10, isReturn = false) {
    await this.settle(async () => roomFault(roomOf(await this.shell('df /data'))), minutes)
    let answer = null
    await this.settle(async () => {
      // -d: an older one may replace a newer one, as far as Android allows it.
      let running = true
      const install = this.adb(['install', '-r', '-d', app], { seconds: 180 }).finally(() => { running = false })
      // While it waits for the owner it says nothing, so this has to.
      const slow = setTimeout(() => { if (running) this.say(installFault('', true).say) }, 45_000)
      answer = await install
      clearTimeout(slow)
      if (/^Success/m.test(answer.out ?? '')) return null
      return installFault(`${answer.out ?? ''}\n${answer.error}`, answer.isLate, isReturn)
    }, minutes)
  }

  /** Where the window of the game lies, in pixels of the screen, or null. */
  async frame() {
    return frameOf(await this.shell('dumpsys window windows'), ACTIVITY)
  }

  async pid() {
    return Number((await this.shell(`pidof ${APP}`)).split(/\s/)[0]) || null
  }

  /** A picture of the whole screen as it is, as PNG. */
  async picture() {
    const { ok, out, error } = await this.adb(['exec-out', 'screencap', '-p'], { seconds: 30, isBinary: true })
    if (!ok || out.length < 1000) throw new Error(`no picture: ${error || 'it was empty'}`)
    return out
  }

  /** The log of the phone, line by line, until `stop()`. */
  follow(onLine) {
    let child = null
    let isOver = false
    const begin = () => {
      child = spawn(this.program, ['-s', this.serial, 'logcat', '-v', 'threadtime', '-T', '1'], { stdio: ['ignore', 'pipe', 'ignore'] })
      child.on('error', () => {})
      createInterface({ input: child.stdout }).on('line', onLine)
      // It ends when the cable is pulled out for a moment.
      child.on('exit', () => { if (!isOver) setTimeout(() => { if (!isOver) begin() }, 1000) })
    }
    begin()
    return { stop: () => { isOver = true; child.kill('SIGTERM') } }
  }
}
