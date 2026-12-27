// What the chaos trial knows without looking at the game: the dice and what they press, which line of the console is a fault, and whether a
// picture fills its window. Pure functions, tested in e2e/tests/chaos.test.mjs.

/** Numbers that look like chance, and the same ones again for the same seed (mulberry32). */
export function dice(seed) {
  let state = seed >>> 0
  /** From 0 up to 1, without 1 itself. */
  const roll = () => {
    state = (state + 0x6d2b79f5) >>> 0
    let bits = Math.imul(state ^ (state >>> 15), state | 1)
    bits ^= bits + Math.imul(bits ^ (bits >>> 7), bits | 61)
    return ((bits ^ (bits >>> 14)) >>> 0) / 2 ** 32
  }
  const between = (from, to) => from + Math.floor(roll() * (to - from + 1))
  /** One of the names of `weights`, each as often as its number says. */
  const among = weights => {
    let left = roll() * Object.values(weights).reduce((sum, weight) => sum + weight, 0)
    return Object.keys(weights).find(name => (left -= weights[name]) < 0)
  }
  return { roll, between, among }
}

/** What each control of the game is called in the settings, and its usual keys (crates/core/src/controls.rs). The first one can be changed. */
const CONTROLS = {
  avanti: ['KeyW', 'ArrowUp'], indietro: ['KeyS', 'ArrowDown'], sinistra: ['KeyA', 'ArrowLeft'], destra: ['KeyD', 'ArrowRight'],
  azione: ['Enter', 'NumpadEnter'], potere_uno: ['Tab', 'KeyQ'], potere_due: ['ShiftLeft', 'ShiftRight', 'KeyE'], schiva: ['Space'],
  arma_uno: ['Digit1'], arma_due: ['Digit2'], cura: ['KeyH'], viaggio: ['KeyG'], mappa: ['KeyM'], scheda: ['KeyC'], pausa: ['KeyP', 'Escape'],
  schermo: ['KeyF'],
}

/** The key that does something now, as the player may have changed it. */
export function keyOf({ keys }, control) {
  if (!CONTROLS[control]) throw new Error(`the game has no control ${control}`)
  return keys[control]?.code ?? CONTROLS[control][0]
}

/** So often each key is mashed, compared with the others. The full screen has a step of its own. */
export const KEYS = {
  KeyW: 6, KeyA: 4, KeyS: 4, KeyD: 4, ArrowUp: 4, ArrowLeft: 3, ArrowDown: 4, ArrowRight: 3,
  Enter: 6, NumpadEnter: 1, Tab: 4, KeyQ: 2, ShiftLeft: 4, ShiftRight: 1, KeyE: 2, Space: 6, Digit1: 2, Digit2: 2, KeyH: 2, KeyG: 2,
  KeyM: 1, KeyC: 1, Escape: 2, KeyP: 1,
  // Nothing in the game hears these. A hand that falls on the keyboard hits them all the same.
  Digit0: 1, Digit3: 1, Digit4: 1, Digit5: 1, Digit6: 1, Digit7: 1, Digit8: 1, Digit9: 1,
  KeyR: 1, KeyT: 1, KeyY: 1, KeyU: 1, KeyI: 1, KeyO: 1, KeyJ: 1, KeyK: 1, KeyL: 1, KeyZ: 1, KeyX: 1, KeyV: 1, KeyB: 1, KeyN: 1, Comma: 1, Period: 1,
}

/** Keys that belong to the browser or to the system: they load the page again, leave it, or change its size. */
export const FORBIDDEN = /^(F\d+|(Control|Alt|Meta)(Left|Right)|Backspace|Browser\w+|ContextMenu|PrintScreen)$/

const KINDS = { tap: 48, hold: 14, click: 22, drag: 9, wheel: 7 }
const BUTTONS = { left: 3, right: 2 }

/**
 * What a pair of wild hands does next, without end. The dice alone decide it and never the state of the game, so a seed does the same things in
 * the same order, however fast the computer is. Places are shares of the window, from 0 to 1.
 *
 *   tap    some keys at the same moment
 *   hold   one key stays down while so many more deeds happen
 *   click  anywhere, or if `text` is not null on one of the texts that can be seen, which are the buttons of a page
 */
export function* deeds({ roll, between, among }) {
  const place = () => [roll(), roll()]
  for (;;) {
    const kind = among(KINDS)
    if (kind === 'tap') {
      const keys = new Set()
      for (let count = between(1, 5); count > 0; count--) keys.add(among(KEYS))
      yield { kind, keys: [...keys], milliseconds: between(20, 200) }
    } else if (kind === 'hold') {
      yield { kind, key: among(KEYS), deeds: between(2, 12) }
    } else if (kind === 'click') {
      yield { kind, button: among(BUTTONS), at: place(), text: roll() < 0.5 ? roll() : null, milliseconds: between(10, 120) }
    } else if (kind === 'drag') {
      yield { kind, button: among(BUTTONS), from: place(), to: place(), moves: between(2, 10) }
    } else {
      yield { kind, notches: between(1, 6) * (roll() < 0.5 ? -1 : 1) }
    }
  }
}

/**
 * Whether anything may be pressed here. In the menus outside of the forest one key too many could begin a new game over the one that is saved.
 */
export const isOpenToChance = state => state?.screen === 'InGame' && ['Running', 'Paused', 'Talking', 'Fallen'].includes(state.phase)

/** A request that fails is told a moment later. */
const TOLD_AFTER_MS = 1500
/** What the browser says about a request to a server that is not there. */
const UNANSWERED = /^Failed to load resource: net::ERR_(CONNECTION_\w+|EMPTY_RESPONSE|FAILED)$/
/** What the game says about a saved game or settings that it could not store (crates/net/src/desk.rs). */
const UNSAVED = /%cWARN%c \S*crates\/net\/src\/desk\.rs\S*%c (save|settings): .*Next attempt in/
/** Parts of the engine that WebGL2 has no room for. They say so in every browser, and the game uses none of them. */
const ALWAYS = /Plugin not loaded\. GPU lacks support/

/**
 * What the lines of the console mean, each of them `{ at, type, text, url }`: `faults`, then what is `expected` while the server is away, and
 * `remarks`, which are only worth a look. `outages` are `{ from, to }` in the time of the lines; `to` is null as long as one lasts.
 */
export function sortLines(lines, outages) {
  const sorted = { faults: [], expected: [], remarks: [] }
  for (const line of lines) {
    const { at, type, text, url } = line
    const isAway = outages.some(({ from, to }) => at >= from && (to === null || at <= to + TOLD_AFTER_MS))
    const isUnsaved = UNSAVED.test(text)
    const isAboutSaving = isUnsaved || (UNANSWERED.test(text) && /^https?:\/\/[^/]+\/api\//.test(url))
    if (isAway && isAboutSaving) sorted.expected.push(line)
    else if (type === 'error' || isUnsaved || /%cERROR%c|\bpanicked at\b/.test(text)) sorted.faults.push(line)
    else if ((type === 'warning' || text.includes('%cWARN%c')) && !ALWAYS.test(text)) sorted.remarks.push(line)
  }
  return sorted
}

/** Sizes may differ by the pixel that is lost when they are rounded. */
const isNear = (a, b, by = 1) => a.every((value, i) => Math.abs(value - b[i]) <= by)
const sized = size => size.map(Math.round).join(' x ')

/**
 * Why the picture does not fill the window. `view` is what the page says: the size of the window, the box of the canvas in it, its pixels, and
 * how many of them one pixel of the page has. `state` is what the game says.
 */
export function missesOf({ inner, box, canvas, density }, { size, pixels }) {
  const misses = []
  const window = sized(inner)
  if (!isNear(box, [0, 0, ...inner])) misses.push(`the canvas covers ${sized(box.slice(2))} at ${sized(box.slice(0, 2))} of a window of ${window}`)
  if (!isNear(canvas, inner.map(length => length * density), 2)) misses.push(`the canvas has ${sized(canvas)} pixels in a window of ${window}`)
  if (!isNear(size, inner)) misses.push(`the game believes in a window of ${sized(size)}, and it has ${window}`)
  // The forest is drawn with fewer pixels than the interface, but never in another shape: that would stretch it.
  const width = pixels ? pixels[1] * (inner[0] / inner[1]) : null
  const isStretched = width !== null && Math.abs(pixels[0] - width) > Math.max(3, width * 0.01)
  if (isStretched) misses.push(`the forest is drawn with ${sized(pixels)} for a window of ${window}`)
  return misses
}

/** Whether a text of the screen lies in the window with all of its letters. */
export const fits = ({ at, size }, window) => [0, 1].every(i => at[i] - size[i] / 2 >= -1 && at[i] + size[i] / 2 <= window[i] + 1)

/** Which settings are no longer the same. That the player has learnt something is no change of his. */
export function changesOf(before, after) {
  const told = value => (value !== null && typeof value === 'object' ? JSON.stringify(value) : String(value))
  return Object.keys(after).filter(name => name !== 'learnt' && told(before[name]) !== told(after[name]))
    .map(name => `${name} ${told(before[name])} -> ${told(after[name])}`)
}
