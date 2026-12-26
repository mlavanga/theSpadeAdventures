// Somebody who plays by touch alone. `Fingers` is the player of player.mjs with a hand instead of keys and mouse: a thumb on the stick, a
// finger that turns the view, taps on the forest, on buttons and on pages. Every step written for `Player` can be played by it as it is.
// `playByTouch` holds the game in Chrome as a phone or a tablet shows it; e2e/touch/app.mjs holds the app. Neither has a key or a mouse,
// so that nothing gets there without a finger.
//
//   node e2e/play.mjs --browser touch --hero ambra --size 1280x854 --density 2.5     the usual steps
//   node e2e/touch/play.mjs --help                                                   these and everything that only fingers do
import { writeFileSync } from 'node:fs'
import { setTimeout as sleep } from 'node:timers/promises'
import { openBrowser } from '../tools/browser.mjs'
import { angleOf, brief, flatDistance, heading, plus, times, turnBetween, turned } from './helpers.mjs'
import { Player } from './player.mjs'

/**
 * Galaxy S26 Ultra, Xiaomi Pad and a small phone: `size` in logical pixels as Android counts them, 160 to an inch, how many real ones each of them
 * is, and how many the whole screen has.
 */
export const SCREENS = {
  phone: { size: [891, 411], density: 3.5, pixels: [3120, 1440] },
  tablet: { size: [1280, 854], density: 2.5, pixels: [3200, 2136] },
  small: { size: [740, 360], density: 3, pixels: [2220, 1080] },
}

/** One of these by its name, or any other as `844x390x3`: width, height, density. Null if it is neither. */
export function screenOf(name) {
  if (Object.hasOwn(SCREENS, name)) return SCREENS[name]
  const [width, height, density] = /^\d+x\d+x\d+(\.\d+)?$/.test(name) ? name.split('x').map(Number) : []
  return density > 0 ? { size: [width, height], density, pixels: [Math.round(width * density), Math.round(height * density)] } : null
}

// What crates/hud/src/pads.rs, crates/hud/src/form.rs and assets/data/camera.ron say. The state of the game does not tell where its
// buttons are; as soon as it does, in `pads`, that counts.

/** The keys of the buttons, the big one first, and their sizes in the hand. The second weapon shares its button with the first one. */
const BUTTONS = ['Enter', 'Tab', 'ShiftLeft', 'Space', 'KeyH', 'Digit2', 'KeyC', 'KeyM', 'Escape']
const SIZES = [84, 62, 62, 56, 48, 48, 44, 44, 44]
const [ACTION, POWERS, DODGE, FLASK, WEAPON, PAGES] = [0, 1, 3, 4, 5, 6]
const [SMALLEST, GAP, EDGE] = [45, 9, 17]
/** On a screen higher than this the buttons of the right thumb stand so much higher. */
const [TABLET, LIFT] = [500, 60]
/** A finger that goes down so far beside a button still means it. */
const BESIDE = 8
/** The stick belongs to this share of the width and leaves this share of the height free above it; it runs at full speed so far from its middle. */
const [STICK_ZONE, STICK_REACH] = [[0.45, 0.25], 52]
/** Whoever has gone less far was tapping. */
const TAP_TRAVEL = 12
/** By how much a mouse and a finger turn the view for one pixel, in radians. */
const [MOUSE_TURN, FINGER_TURN] = [0.005, 0.0055]
const TAP_MS = 80
/** After so many pictures every tap has had its effect, and the game has told about it: it does so with every third one. */
export const SEEN_FRAMES = 10
/** So long a hero may stand within reach of a vine before he takes hold of it. */
const GRABS_MS = 3000

/** How large the display is, for the numbers above: it grows with the screen, hands do not (crates/ui/src/lib.rs). */
export const scaleOf = ([width, height]) => Math.min(1.6, Math.max(0.8, Math.min(width / 900, height / 420)))

/** The buttons for fingers on a screen of this size: by their keys, the middle and the width in logical pixels. `sap`: flasks of Linfa. */
export function padsOf([width, height], { sap = 0, pads = null } = {}) {
  if (pads) return Object.fromEntries(pads.map(({ key, at, size }) => [key, { at, size }]))
  const dp = 1 / scaleOf([width, height])
  const [edge, gap, lift] = [EDGE * dp, GAP * dp, height > TABLET ? LIFT * dp : 0]
  const size = SIZES.map(length => Math.max(length * Math.min(dp, 1), SMALLEST * dp))
  const apart = (one, other) => (size[one] + size[other]) / 2 + gap
  /** Behind two buttons, as near to both as they allow. */
  const beyond = (a, fromA, b, fromB) => {
    const far = Math.hypot(b[0] - a[0], b[1] - a[1])
    const way = [(b[0] - a[0]) / far, (b[1] - a[1]) / far]
    const along = (fromA ** 2 - fromB ** 2 + far ** 2) / (2 * far)
    const across = Math.sqrt(Math.max(0, fromA ** 2 - along ** 2))
    const side = [-way[1], way[0]]
    const sign = Math.sign(side[0] * (a[0] + b[0]) + side[1] * (a[1] + b[1])) || 1
    return [0, 1].map(axis => a[axis] + way[axis] * along + side[axis] * across * sign)
  }
  // From the lower right corner to the left and up, in pixels of the display
  const big = edge + size[ACTION] / 2
  const low = edge + size[POWERS] / 2
  const high = big + Math.sqrt(apart(ACTION, POWERS) ** 2 - (big - low) ** 2)
  const dodge = Array(2).fill(big + apart(ACTION, DODGE) * Math.SQRT1_2)
  const thumb = [
    [big, big], [high, low], [low, high], dodge,
    beyond([low, high], apart(POWERS, FLASK), dodge, apart(DODGE, FLASK)),
    beyond([high, low], apart(POWERS, WEAPON), dodge, apart(DODGE, WEAPON)),
  ]
  const places = BUTTONS.map((key, i) => {
    if (i < PAGES) return [width - thumb[i][0] / dp, height - (thumb[i][1] + lift) / dp]
    const middle = edge + size[i] / 2
    return [width - (middle + (BUTTONS.length - 1 - i) * (size[i] + gap)) / dp, middle / dp]
  })
  return Object.fromEntries(BUTTONS.map((key, i) => [key, { at: places[i], size: size[i] / dp }]).filter(([key]) => key !== 'KeyH' || sap > 0))
}

/** Whether a finger that goes down there means this button. `spare`: so many pixels more, for somebody who wants to miss it. */
export const isOn = (pad, [x, y], spare = 0) => Math.hypot(x - pad.at[0], y - pad.at[1]) <= pad.size / 2 + BESIDE + spare

/** Where the thumb has to be to lead the hero by so many degrees to the left of where the camera looks. */
export function thumbFor(degrees, [x, y]) {
  const angle = (degrees * Math.PI) / 180
  return [x - Math.sin(angle) * STICK_REACH, y - Math.cos(angle) * STICK_REACH]
}

/** Keys that share a button, and those that lead the hero. */
const SAME = { KeyP: 'Escape' }
const WAYS = { KeyW: 0, ArrowUp: 0, KeyA: 90, ArrowLeft: 90, KeyS: 180, ArrowDown: 180, KeyD: -90, ArrowRight: -90 }
/** What stands on a page for the keys that work on every one, the first that is there. */
const ON_PAGES = {
  Enter: ['aiuto-scegli', 'aiuto-conferma'],
  Escape: ['aiuto-riprendi', 'pausa-riprendi', 'aiuto-indietro', 'aiuto-salta'],
}

/** A player of any kind, but with fingers instead of keys and a mouse. */
export const withFingers = Base => class extends Base {
  constructor(...all) {
    super(...all)
    this.liftAll()
  }

  liftAll() {
    this.held = new Set()
    /** The fingers on the glass: what they do, and which number they have and where they are. */
    this.touching = new Map()
    /** Which point of the forest was meant with a place on the screen */
    this.meant = new WeakMap()
    /** Where the thumb leads the hero: a direction on the map */
    this.way = null
    /** The thumb pushes a swing, and nobody has asked for running. */
    this.isPushing = false
    /** Which powers have been seen to work */
    this.powers = new Set()
    this.trail = []
  }

  async look() {
    const state = await super.look()
    const { hero } = state ?? {}
    for (const [index, seconds] of (hero?.recharge ?? []).entries()) if (seconds > 0) this.powers.add(index)
    this.remember(hero ? `${hero.at.map(value => value.toFixed(1)).join(' ')} ${hero.way} ${hero.deed} ${state.action}` : `${state?.screen} ${state?.phase}`)
    // While he flies the thumb leaves the glass. Else it would lead him over the rim of the next platform, as soon as he stands there.
    if (this.isPushing && !hero?.way.startsWith('Vine')) await this.run(false)
    return state
  }

  /** What happened in which second, for whoever wants to know later why something went wrong. */
  remember(what) {
    if (this.trail.at(-1)?.what === what) return
    this.trail.push({ at: Date.now(), what })
    if (this.trail.length > 2000) this.trail.splice(0, 1000)
  }

  // Fingers

  /** The thumb is always the first one, the others get the lowest number that is free. */
  async down(what, [x, y]) {
    const taken = new Set([...this.touching.values()].map(({ id }) => id))
    let id = what === 'stick' ? 1 : 2
    while (taken.has(id)) id++
    this.touching.set(what, { id, at: [x, y] })
    this.remember(`finger ${id} down: ${what} at ${Math.round(x)} ${Math.round(y)}`)
    await this.driver.touch(id, 'start', x, y)
  }

  async slide(what, [x, y]) {
    const finger = this.touching.get(what)
    if (!finger || (finger.at[0] === x && finger.at[1] === y)) return
    finger.at = [x, y]
    await this.driver.touch(finger.id, 'move', x, y)
  }

  async lift(what) {
    const finger = this.touching.get(what)
    if (!finger) return
    this.touching.delete(what)
    this.remember(`finger ${finger.id} up: ${what}`)
    await this.driver.touch(finger.id, 'end', ...finger.at)
  }

  /** A finger lifts when it wants and not when the game has heard of it: on a slow computer a tap would become a long press. */
  async tap(at) {
    const isDown = this.down('tap', at)
    await sleep(TAP_MS)
    await Promise.all([isDown, this.lift('tap')])
  }

  /**
   * From one place to another within so many milliseconds. A finger does not wait until the game has seen where it is, however slow the game is.
   * `rest`: the finger stays there for so long before it lifts, so that nothing rolls on.
   */
  async swipe(from, to, { milliseconds = 250, rest = 0, what = 'swipe' } = {}) {
    await this.down(what, from)
    await this.glide(milliseconds, share => [[what, from.map((value, axis) => value + (to[axis] - value) * share)]])
    if (rest) await sleep(rest)
    await this.lift(what)
  }

  /** Two fingers that are `from` pixels apart in the end are `to` apart. */
  async pinch([x, y], from, to) {
    const places = far => [['pinch', [x - far / 2, y]], ['other', [x + far / 2, y]]]
    for (const [name, at] of places(from)) await this.down(name, at)
    await this.glide(250, share => places(from + (to - from) * share))
    for (const [name] of places(to)) await this.lift(name)
  }

  /** Moves fingers in small steps: `where(share)` says who is where after a share of the way. */
  async glide(milliseconds, where) {
    const steps = Math.max(4, Math.round(milliseconds / 16))
    const sent = []
    for (let step = 1; step <= steps; step++) {
      await sleep(milliseconds / steps)
      for (const [name, at] of where(step / steps)) sent.push(this.slide(name, at))
    }
    await Promise.all(sent)
  }

  // What the player wants, done with fingers

  isOnPage() {
    return this.state?.screen !== 'InGame' || this.state.phase !== 'Running'
  }

  get pads() {
    return padsOf(this.state.size, { sap: this.state.game?.sap, pads: this.state.pads })
  }

  async hold(key) {
    if (this.held.has(key)) return
    if (key in WAYS) {
      this.held.add(key)
      return this.lead(WAYS[key])
    }
    if (this.isOnPage()) return this.tapInstead(key)
    // One button for both: it brings the weapon that is not in his hands.
    if (key === `Digit${(this.state.hero?.weapon ?? 0) + 1}`) return
    const pad = this.pads[SAME[key] ?? (key === 'Digit1' ? 'Digit2' : key)]
    if (!pad) throw new Error(`there is no button for ${key}${key === 'KeyH' ? ': the hero has no Linfa' : ''}`)
    this.held.add(key)
    await this.down(key, pad.at)
  }

  async release(key) {
    if (!this.held.delete(key)) return
    await this.lift(key in WAYS ? 'stick' : key)
  }

  /** On a page there are no keys but words and an arrow. */
  async tapInstead(key) {
    const { state } = this
    if (!(key in ON_PAGES)) throw new Error(`a finger can do nothing like ${key} on a page`)
    const [width, height] = state.size
    if (key === 'Enter') {
      if (state.screen === 'Title') return this.tap([width / 2, height / 2])
      if (this.find(state, 'prova-titolo')) return this.tap(this.find(state, 'difficolta-facile').at)
    }
    const found = ON_PAGES[key].map(name => this.find(state, name)).find(Boolean)
    if (found) return this.tap(found.at)
    // On a phone the way back is an arrow without a word. Whoever has only one answer may tap anywhere.
    const scale = scaleOf(state.size)
    return this.tap(key === 'Escape' ? [71.5 * scale, 37.5 * scale] : [width / 2, height / 2])
  }

  find(state, name) {
    return this.texts[name] === undefined ? null : super.find(state, name)
  }

  /** The place that the player means; the thumb follows it as long as it leads the hero. On a vine it pushes the swing. */
  async pointAt(at) {
    const { hero, size } = this.state
    const point = this.meant.get(at)
    if (point) this.way = heading(hero.at, point)
    else {
      const [feet] = await this.driver.send({ project: hero.at })
      const [x, y] = feet.at ?? [size[0] / 2, size[1] * 0.65]
      this.way = { screen: (Math.atan2(x - at[0], y - at[1]) * 180) / Math.PI }
    }
    await this.push()
  }

  async pointAhead(direction) {
    this.way = direction
    await this.push()
    return 0
  }

  /** The thumb follows what is meant, if it leads already or if he hangs on a vine. */
  async push() {
    if (!this.touching.has('stick')) {
      if (!this.state.hero.way.startsWith('Vine')) return
      this.isPushing = true
    }
    await this.follow()
  }

  /** Leads the hero where he shall go, or lets him stand. */
  async run(isDown) {
    this.isPushing = false
    if (isDown) return this.follow()
    await this.lift('stick')
  }

  /** The thumb leads along the way that is meant. The camera turns while he runs, so it has to be asked every time. */
  async follow() {
    if (!this.way) return
    if (this.way.screen !== undefined) return this.lead(this.way.screen)
    if (this.way.every(value => value === 0)) return
    const view = await this.view()
    if (view !== null) await this.lead(turnBetween(view, angleOf(this.way)))
  }

  /** `degrees` to the left of where the camera looks */
  async lead(degrees) {
    const [width, height] = this.state.size
    const middle = [Math.round(width * 0.17), Math.round(height * 0.68)]
    if (!this.touching.has('stick')) await this.down('stick', middle)
    await this.slide('stick', thumbFor(degrees, middle))
  }

  async click(at) {
    await this.run(false)
    await this.tap(at)
  }

  async letGoOfEverything() {
    this.isPushing = false
    this.held.clear()
    for (const what of [...this.touching.keys()]) await this.lift(what)
  }

  /** Where points of the forest are on the screen, or null for those out of the picture, behind the display above, or under a button. */
  async placesOf(points) {
    const answers = await this.driver.send(...points.map(point => ({ project: point })))
    const [width, height] = this.state.size
    const pads = Object.values(this.pads)
    return answers.map(({ at }, i) => {
      if (!at) return null
      const [x, y] = [at[0] / width, at[1] / height]
      // At the upper left are life, the quest and the hints. The lower part is free from edge to edge, as far as there is no button.
      const isFree = x > 0.03 && x < 0.97 && y < 0.96 && y > (x < 0.35 ? 0.42 : 0.16)
      if (!isFree || pads.some(pad => isOn(pad, at, 2))) return null
      this.meant.set(at, points[i])
      return at
    })
  }

  /** Turns the view with one finger, by as much as a mouse would that goes so many pixels. */
  async drag(pixels) {
    const [width, height] = this.state.size
    const [left, right] = [width * (STICK_ZONE[0] + 0.02), width - 12]
    const way = Math.min(right - left, Math.abs(pixels) * (MOUSE_TURN / FINGER_TURN) + TAP_TRAVEL)
    const [from, to] = pixels > 0 ? [left, left + way] : [left + way, left]
    // Between the buttons of the pages above and those of the thumb below
    await this.swipe([from, height * 0.3], [to, height * 0.3], { milliseconds: 160, rest: 40, what: 'view' })
    // The camera follows gently: that takes time on a fast device and pictures on a slow one.
    await sleep(250)
    await this.frames(4)
  }

  /**
   * Gets onto a vine with taps on it, and beside the trunk that hides it, as with a mouse. But that a tap has had no effect is a question of
   * pictures and not only of time: a slow game says for a second or two that the hero still stands where he was, and a second tap beside a
   * ladder sends him away from it. So nobody taps beside a vine that the big button offers: he is about to take hold of it, or that button does it.
   */
  async getOnto(vine, isThere, what, { isHidden = false } = {}) {
    const isOffered = ({ action }) => action === `Grab(${vine.index})`
    let tries = isHidden ? 1 : 0
    /** Where he was when he was seen on his way or got an order, and how long that counts */
    let last = { at: this.state.hero.at, time: 0, frame: -Infinity, wait: 0 }
    let isSent = false
    return this.until(what, isThere, {
      // Long enough for several tries at two pictures a second
      seconds: 60,
      meanwhile: async ({ hero, frame, ...state }) => {
        const now = Date.now()
        if (flatDistance(hero.at, last.at) > 0.3) last = { at: hero.at, time: now, frame, wait: 400 }
        const isWaiting = now < last.time + last.wait || frame < last.frame + SEEN_FRAMES
        if (isWaiting || !hero.is_on_ground) return
        const step = tries % 4
        const isAside = step % 2 === 1
        if (isOffered(state) && (isSent || isAside)) {
          if (isSent && now < last.time + GRABS_MS * this.patience) return
          this.note(`the big button led him onto vine ${vine.index}`)
          await this.press('Enter')
        } else {
          tries++
          const target = isAside
            ? plus(hero.at, times(turned(heading(hero.at, vine.anchor), step === 1 ? 55 : -55), 2.4))
            : plus(vine.tip, [0, 1, 0])
          const at = isAside ? (await this.placesOf([target]))[0] : await this.turnTo(target)
          if (at) await this.click(at)
          isSent = Boolean(at) && !isAside
        }
        last = { at: this.state.hero.at, time: Date.now(), frame: this.state.frame, wait: 900 * this.patience }
      },
    })
  }

  /** Up a ladder to its platform. If something has brought him down again he begins once more. */
  async climb(ladder) {
    const isStopped = ({ phase }) => phase !== 'Running'
    const isOn = ({ hero }) => hero.way.startsWith(`Climb(${ladder.index}`)
    const isUp = ({ hero }) => hero.is_on_ground && hero.at[1] > (ladder.tip[1] + ladder.anchor[1]) / 2
    for (let tries = 1; ; tries++) {
      await this.getOnto(ladder, state => isStopped(state) || isOn(state) || isUp(state), 'the hero on the ladder')
      const state = await this.until('the hero on the platform', state => isStopped(state) || (state.hero.is_on_ground && !isOn(state)), { seconds: 25 })
      // Whoever has sent him up looks after him if he has been defeated.
      if (isStopped(state) || isUp(state)) return state
      if (tries === 3) throw new Error(`the hero came down ladder ${ladder.index} ${tries} times. Now: ${brief(state)}`)
      this.note(`came down ladder ${ladder.index} and begins once more`)
    }
  }

  /** On the virtual phone thirty frames may take half a minute. Ten are enough for a page to open. */
  nowAndThen({ frames = 10, ...more } = {}) {
    return super.nowAndThen({ ...more, frames: Math.min(frames, 10) })
  }

  /** The part of a page in which something can be tapped. The state also names what a list hides above and below. */
  isInSight([, y]) {
    const [, height] = this.state.size
    return y > height * 0.13 && y < height * 0.95
  }

  /**
   * Taps on a text of a page until it has an effect. If a list hides it, the finger brings it into sight first. What does not follow the finger
   * is no list: then the tap goes to what can be seen of the button, even at the very edge. `isTrue(state, isTapped)`: what the game may also do
   * by itself counts only after the tap.
   */
  async choose(name, what, isTrue, { seconds = 20 } = {}) {
    const isTime = this.nowAndThen()
    let pulled = null
    let isTapped = false
    return this.until(what, state => isTrue(state, isTapped), {
      seconds,
      meanwhile: async state => {
        const button = this.find(state, name)
        // A slow game may not have seen the finger yet.
        if (!button || (pulled && state.frame < pulled.frame + 4)) return
        const [, y] = button.at
        const isFixed = pulled && Math.abs(pulled.y - y) < 1 && y > 0 && y < state.size[1]
        if (!this.isInSight(button.at) && !isFixed) {
          await this.bringIntoSight(button.at)
          pulled = { y, frame: this.state.frame }
        } else if (isTime(state)) {
          await this.click(button.at)
          pulled = null
          isTapped = true
        }
      },
    })
  }

  async bringIntoSight([x, y]) {
    const [width, height] = this.state.size
    const by = Math.max(-height * 0.5, Math.min(height * 0.5, height * 0.5 - y))
    const middle = [Math.min(width * 0.9, Math.max(width * 0.1, x)), height * 0.5 - by / 2]
    await this.swipe(middle, [middle[0], middle[1] + by], { milliseconds: 300, rest: 120 })
    await sleep(150)
    await this.look()
  }
}

export const Fingers = withFingers(Player)

/**
 * The same player with fingers: what the other one knows, waits for and is told, such as its limits, counts for both of them. For the script
 * for the phone (e2e/touch/phone/movers.mjs), whose player takes keys.
 */
export function byTouch(player) {
  const twin = Object.create(withFingers(player.constructor).prototype)
  for (const name of Object.keys(player)) {
    Object.defineProperty(twin, name, { get: () => player[name], set: value => { player[name] = value }, configurable: true, enumerable: true })
  }
  const touch = async (id, phase, x, y) => { await player.driver.send({ touch: [id, phase, x, y] }) }
  Object.defineProperty(twin, 'driver', { value: { ...player.driver, touch } })
  Object.defineProperty(twin, 'held', { value: null, writable: true })
  twin.liftAll()
  return twin
}

/** Runs in the page before the game: what a browser does with fingers besides telling the page about them. */
function watchGestures() {
  if (window.__gestures) return
  window.__gestures = { mouse: 0, cancelled: 0, scrolled: 0 }
  const count = (name, what) => addEventListener(name, event => { if (event.pointerType !== 'touch') window.__gestures[what]++ }, true)
  count('mousedown', 'mouse')
  addEventListener('pointercancel', () => window.__gestures.cancelled++, true)
  addEventListener('scroll', () => window.__gestures.scrolled++, true)
}

/**
 * Runs in the page before the game. The game asks how many pixels its canvas really covers. Chrome counts those of the screen of this computer
 * there, whatever density it pretends elsewhere, and never more than three for one of the page. A Galaxy S26 Ultra has 3.5.
 */
function countPixelsAsTheDevice() {
  const { get } = Object.getOwnPropertyDescriptor(ResizeObserverEntry.prototype, 'contentBoxSize')
  const inPixels = length => Math.round(length * devicePixelRatio)
  Object.defineProperty(ResizeObserverEntry.prototype, 'devicePixelContentBoxSize', {
    configurable: true,
    get() { return get.call(this).map(box => ({ inlineSize: inPixels(box.inlineSize), blockSize: inPixels(box.blockSize) })) },
  })
}

/** The game in Chrome, as a device with this screen shows it. `window` is `{ width, height, density }` of the device. */
export async function playByTouch({ url, window, watch }) {
  const { width, height } = window
  const density = window.density ?? 2
  // Chrome asks the page about every finger only while the screen of the device lies within its own window. So it shows the device smaller if
  // it has to, as its developer tools do.
  const { page, version, close } = await openBrowser('chrome', { width: 1920, height: 1080, isFullscreen: true, isSoundFree: false })
  const cdp = await page.context().newCDPSession(page)
  const room = await page.evaluate(() => [innerWidth, innerHeight])
  const hold = isUpright => {
    const [across, down] = isUpright ? [height, width] : [width, height]
    return cdp.send('Emulation.setDeviceMetricsOverride', {
      width: across, height: down, deviceScaleFactor: density, mobile: true, scale: Math.min(1, room[0] / across, room[1] / down),
      screenOrientation: isUpright ? { type: 'portraitPrimary', angle: 0 } : { type: 'landscapePrimary', angle: 90 },
    })
  }
  await hold(false)
  await cdp.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 10 })
  await page.addInitScript(watch)
  await page.addInitScript(watchGestures)
  await page.addInitScript(countPixelsAsTheDevice)
  const errors = []
  const messages = []
  page.on('pageerror', error => errors.push(String(error)))
  page.on('console', message => messages.push(`${message.type()}: ${message.text()}`))
  await page.goto(url, { timeout: 60_000 })
  /** The `evaluate` of Playwright counts as a touch of the player, which would wake the sound. This does not. */
  const ask = async expression => {
    const { result, exceptionDetails } = await cdp.send('Runtime.evaluate', { expression, userGesture: false, awaitPromise: true, returnByValue: true })
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
    return result.value
  }
  const nobody = what => async () => { throw new Error(`nobody has a ${what} here`) }
  let clock = 0
  return {
    version: `${version} as a screen of ${width} x ${height}, density ${density}`, errors, messages, Player: Fingers, ask,
    state: () => ask('window.__thespade?.state() ?? null').catch(() => null),
    send: (...orders) => ask(`${JSON.stringify(orders)}.map(order => JSON.parse(window.__thespade.command(JSON.stringify(order))))`),
    sound: () => ask('window.__sound'),
    isSecure: () => ask('window.isSecureContext'),
    gestures: () => ask('({ ...window.__gestures, isFull: Boolean(document.fullscreenElement), selected: String(getSelection()) })'),
    async touch(id, phase, x, y) {
      const type = { start: 'touchStart', move: 'touchMove', end: 'touchEnd', cancel: 'touchCancel' }[phase]
      // Never back in time, however the events of several fingers overtake each other.
      clock = Math.max(clock + 0.001, Date.now() / 1000)
      await cdp.send('Input.dispatchTouchEvent', { type, touchPoints: phase === 'cancel' ? [] : [{ id, x, y }], timestamp: clock })
    },
    key: nobody('keyboard'), pointer: nobody('mouse'), button: nobody('mouse'), wheel: nobody('mouse'),
    async picture(file) {
      const format = file.endsWith('.png') ? { format: 'png' } : { format: 'jpeg', quality: 88 }
      const { data } = await cdp.send('Page.captureScreenshot', { ...format, optimizeForSpeed: true })
      writeFileSync(file, Buffer.from(data, 'base64'))
    },
    restart: () => page.reload({ timeout: 60_000 }),
    /** Somebody turns the device: upright, or on its side as everybody holds it for this game. */
    turn: hold,
    close,
  }
}
