// A finger on the screen of the phone. `adb shell input` makes real touches, which take the same way as those of a person: through Android, the
// window and the engine. The game only says where its buttons are.
import { setTimeout as sleep } from 'node:timers/promises'
import { textsIn } from '../../play/language.mjs'
import { Player } from '../../play/player.mjs'

export class GameOver extends Error {}

/** The game with real touches for its pages, and with a limit for every wait. */
export class Hand extends Player {
  constructor(phone, game, texts, { patience = 1, longest = 60, tempo = 1 } = {}) {
    super(driverOf(phone, game), texts, patience)
    Object.assign(this, { phone, game, longest, tempo, end: Infinity, frame: null, isForbidden: false })
  }

  /** The words on the screen. An app with test hooks speaks Italian, unless its owner has chosen another language in the options. */
  get texts() {
    const language = this.state?.settings?.language ?? 'it'
    return this.languages[language] ??= textsIn(language)
  }

  set texts(it) {
    this.languages = { it }
  }

  /** Never longer than a minute for one thing, nor longer than the step may take. */
  until(what, isTrue, options = {}) {
    const left = Math.max(0.5, (this.end - Date.now()) / 1000 / this.patience)
    return super.until(what, isTrue, { ...options, seconds: Math.min(options.seconds ?? 20, this.longest, left) })
  }

  nowAndThen({ milliseconds = 1500, frames = 30 } = {}) {
    return super.nowAndThen({ milliseconds: milliseconds * this.tempo, frames })
  }

  /** Where a point of the window lies on the screen, in its pixels. */
  onScreen([x, y]) {
    const [left, top, right] = this.frame
    const density = (right - left) / this.state.size[0]
    return `${Math.round(left + x * density)} ${Math.round(top + y * density)}`
  }

  /** `adb shell input`. False if the phone forbids it, as a Xiaomi does until "USB debugging (security settings)" is on. */
  async input(what) {
    this.frame ??= await this.phone.frame()
    if (this.isForbidden || !this.frame) return false
    const answer = await this.phone.shell(`input ${what()} 2>&1`, { seconds: 15 })
    this.isForbidden = /SecurityException|INJECT_EVENTS/.test(answer)
    return !this.isForbidden
  }

  /** Touches a point of the window, given in its own points. */
  async tap([x, y]) {
    if (await this.input(() => `tap ${this.onScreen([x, y])}`)) return
    // Then the test hooks have to do: the engine cannot tell the difference.
    await this.driver.send({ touch: [8, 'start', x, y] })
    await sleep(60)
    await this.driver.send({ touch: [8, 'end', x, y] })
  }

  /** Drags a finger from one point of the window to another, and lets go there. */
  async swipe(from, to, milliseconds) {
    if (await this.input(() => `swipe ${this.onScreen(from)} ${this.onScreen(to)} ${milliseconds}`)) return
    await this.driver.send({ touch: [8, 'start', ...from] })
    for (let step = 1; step <= 10; step++) {
      await sleep((milliseconds / 10) * this.tempo)
      await this.driver.send({ touch: [8, 'move', ...from.map((value, i) => value + ((to[i] - value) * step) / 10)] })
    }
    await this.driver.send({ touch: [8, 'end', ...to] })
  }

  /** On a page a click is a touch, also for `choose`. In the forest the movers use pointer and keys. */
  async click(at) {
    if (this.isOnPage()) await this.tap(at)
    else await super.click(at)
  }

  isOnPage() {
    return this.state?.screen !== 'InGame' || this.state.phase !== 'Running'
  }

  async home() {
    if (!await this.input(() => 'keyevent 3')) await this.phone.shell('am start -a android.intent.action.MAIN -c android.intent.category.HOME')
  }

  async pressBack() {
    if (!await this.input(() => 'keyevent 4')) await this.press('Escape')
  }

  /** The back key until it has an effect. */
  back(what, isTrue, options) {
    const isTime = this.nowAndThen({ milliseconds: 2500 })
    return this.until(what, isTrue, { ...options, meanwhile: async state => { if (isTime(state)) await this.pressBack() } })
  }

  /** The display with the buttons for fingers: a finger that turns the view by a hair. */
  async showButtons() {
    const [width, height] = this.state.size
    const finger = (phase, by) => this.driver.send({ touch: [9, phase, width * 0.55 + by, height * 0.3] })
    await finger('start', 0)
    for (const by of [7, 14]) { await finger('move', by); await sleep(30) }
    await finger('end', 14)
    await sleep(500 * this.tempo)
  }
}

function driverOf(phone, game) {
  const send = (...orders) => game.send(...orders).catch(error => { throw game.isOpen ? error : new GameOver(error.message) })
  return {
    version: phone.serial, errors: [], messages: [], send,
    state: async () => (await send({ state: true }))[0].state ?? null,
    key: (code, isDown) => send({ key: [code, isDown] }),
    pointer: (x, y) => send({ pointer: [x, y] }),
    button: (button, isDown) => send({ button: [button, isDown] }),
    wheel: notches => send({ wheel: notches }),
  }
}
