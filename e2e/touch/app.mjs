// The app on a phone or on the virtual one, held by fingers: touches go through the socket of its test hooks (crates/app/src/hooks.rs), several
// at the same time, which `adb shell input` cannot do. The keys of the phone, home and back, are real. The same driver as `playByTouch`
// of e2e/play/touch.mjs.
import { existsSync, writeFileSync } from 'node:fs'
import { setTimeout as sleep } from 'node:timers/promises'
import { crc32, deflateSync } from 'node:zlib'
import { Fingers } from '../play/touch.mjs'
import { ACTIVITY, APP, Phone } from './phone/adb.mjs'
import { Game } from './phone/game.mjs'

/** Seconds until the game answers after its start; the virtual phone takes half a minute. */
const START_S = 120

/**
 * The PNG of what `screencap` says without packing it, which takes a slow device most of a minute: width, height and two more numbers of four
 * bytes, then red, green, blue and opacity of every pixel.
 */
export function pngOf(raw) {
  const [width, height] = [raw.readUInt32LE(0), raw.readUInt32LE(4)]
  const start = raw.length - width * height * 4
  if (start < 8 || start > 16) throw new Error(`no picture of ${width} x ${height}`)
  // Every row begins with the number of its filter: none.
  const rows = Buffer.alloc((width * 3 + 1) * height)
  for (let y = 0, to = 0, from = start; y < height; y++) {
    to++
    for (let x = 0; x < width; x++, from += 4) {
      rows[to++] = raw[from]
      rows[to++] = raw[from + 1]
      rows[to++] = raw[from + 2]
    }
  }
  const chunk = (name, data) => {
    const body = Buffer.concat([Buffer.from(name, 'latin1'), data])
    const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)]
    length.writeUInt32BE(data.length)
    sum.writeUInt32BE(crc32(body))
    return Buffer.concat([length, body, sum])
  }
  const head = Buffer.alloc(13)
  head.writeUInt32BE(width, 0)
  head.writeUInt32BE(height, 4)
  // Eight bits for each of three colours
  head.set([8, 2, 0, 0, 0], 8)
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])
  return Buffer.concat([signature, chunk('IHDR', head), chunk('IDAT', deflateSync(rows, { level: 3 })), chunk('IEND', Buffer.alloc(0))])
}

/**
 * Installs `app` on the device with this serial number and starts it like a new player: without a saved game. `pixels` and `density` change the
 * screen of the virtual phone for as long as it plays.
 */
export async function playInApp({ app, serial, pixels, density, say = () => {}, phone = new Phone({ wanted: serial, say }) }) {
  if (!existsSync(app)) throw new Error(`${app} is missing. cargo xtask android builds it`)
  // No search for other devices: this one or none.
  phone.serial = serial
  if (await phone.shell('getprop sys.boot_completed') !== '1') {
    throw new Error(`${serial} is not there. e2e/touch/emulator.sh starts the virtual phone`)
  }
  const isVirtual = phone.isEmulator
  if (isVirtual && pixels) {
    // As Android counts them, on a device that is held upright.
    await phone.shell(`wm size ${pixels[1]}x${pixels[0]}; wm density ${Math.round(density * 160)}`)
    await sleep(2000)
  }
  const game = new Game(phone)
  const errors = []
  const messages = []
  let isEnding = false
  const pids = new Set()
  const log = phone.follow(line => {
    const born = /Start proc (\d+):thespade\.adventures/.exec(line)
    if (born) pids.add(born[1])
    const pid = /^\S+ \S+\s+(\d+)/.exec(line)?.[1]
    if (!pids.has(pid) && !/thespade/i.test(line)) return
    messages.push(line)
    if (/panicked at|FATAL EXCEPTION|Fatal signal|ANR in thespade/.test(line) && !isEnding) errors.push(line)
  })

  const start = async () => {
    await phone.shell(`am start -W -n ${ACTIVITY}`, { seconds: 60 })
    const pid = await phone.pid()
    if (pid) pids.add(String(pid))
    await game.reach(START_S)
  }
  const end = async () => {
    isEnding = true
    game.close()
    await phone.shell(`am force-stop ${APP}`)
    await sleep(1000)
    isEnding = false
  }
  const giveBack = async () => {
    await end()
    await game.forget()
    log.stop()
    if (isVirtual && pixels) await phone.shell('wm size reset; wm density reset')
  }

  try {
    await phone.unlock(1)
    await phone.install(app, 3)
    // Only where nobody plays: a saved game on a real phone belongs to its owner.
    if (isVirtual) await phone.shell(`pm clear ${APP}`)
    await start()
  } catch (error) {
    await giveBack()
    throw error
  }
  const nobody = what => async () => { throw new Error(`nobody has a ${what} here`) }
  const send = (...orders) => game.send(...orders)
  return {
    version: `the app on ${serial}${pixels ? `, ${pixels.join(' x ')} pixels, density ${density}` : ''}`, errors, messages, Player: Fingers, phone,
    state: () => (game.isOpen ? game.state().catch(() => null) : Promise.resolve(null)),
    send,
    async touch(id, phase, x, y) {
      const [answer] = await send({ touch: [id, phase, x, y] })
      if (!answer.ok) throw new Error(`no touch: ${answer.error}`)
    },
    key: nobody('keyboard'), pointer: nobody('mouse'), button: nobody('mouse'), wheel: nobody('mouse'),
    async picture(file) {
      const { ok, out, error } = await phone.adb(['exec-out', 'screencap'], { seconds: 90, isBinary: true })
      if (!ok || out.length < 1000) throw new Error(`no picture: ${error || 'it was empty'}`)
      writeFileSync(file, pngOf(out))
    },
    home: () => phone.shell('input keyevent KEYCODE_HOME'),
    pressBack: () => phone.shell('input keyevent KEYCODE_BACK'),
    isAlive: async () => Boolean(await phone.pid()),
    isInFront: async () => (await phone.shell('dumpsys window | grep -m1 mCurrentFocus=')).includes(APP),
    async comeBack() {
      await phone.shell(`am start -n ${ACTIVITY}`)
      // The socket has lived on in the background, or it is a new process.
      if (!game.isOpen) await game.reach(START_S)
    },
    async restart() {
      await end()
      await start()
    },
    close: giveBack,
  }
}
