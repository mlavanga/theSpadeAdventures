// One wild game, step by step: mashed keys, windows of every size, a page that loses the focus, a server that goes away and comes back. Each step
// begins in the running game, wherever the one before it has ended, and waits for what the game shows, never only for a time.
//
// In its second argument a step finds `seed` and `minutes` for the dice, `server` with `stop()`, `start()` and `saved()`, which is the saved game
// as another device would get it, `picture(name)` for a picture in between, and `log(line)`. `loads`: so often the step loads the page again.
import { setTimeout as sleep } from 'node:timers/promises'
import { memory } from '../play/costs.mjs'
import { brief, failureOf, flatDistance, heading, isNewer, lostBetween } from '../play/helpers.mjs'
import { textsIn } from '../play/language.mjs'
import { SEEN_FRAMES } from '../play/player.mjs'
import { STEPS as PLAYED } from '../play/steps.mjs'
import { changesOf, deeds, dice, fits, isOpenToChance, keyOf, missesOf } from './helpers.mjs'

const isIn = (screen, phase) => state => state.screen === screen && (!phase || state.phase === phase)
const isInGame = isIn('InGame')
const isRunning = isIn('InGame', 'Running')
const isPaused = isIn('InGame', 'Paused')

/** So long the wild hands may be lost in the pages of the menu, before somebody leads them back into the forest. */
const LOST_MS = 5000
/** After so many deeds the test hooks add what chance hardly ever brings within a minute: enemies, and one defeat. Then it begins anew. */
const GUESTS = {
  30: { summon: ['troll_di_fango', 6] }, 80: { summon: ['ragno_tessitore', 6] }, 130: { summon: ['drone_segatore', 6] }, 180: { hurt: 1000 },
  210: { summon: ['troll_di_fango', 5] },
}
const GUESTS_AGAIN_AFTER = 260
/** Enough harm for every enemy. */
const DEADLY = 100_000
/** The village around the place where a new game begins, with an altar in the middle: no ambush comes there. Metres. */
const VILLAGE = 40
/** A hero who stands may still settle on a slope, but he goes nowhere: metres. */
const STANDS = 0.4
/** So long the server stays away at least. The game tries again after 2, 4, 8, 16 and then every 30 seconds (PAUSES in crates/net/src/desk.rs). */
const AWAY_MS = 15_000
const LONGEST_PAUSE = 30
/** So long it takes at most until a running game is stored without a word: twice UNSTORED in the same file. */
const BY_ITSELF_MS = 20_000
/** Megabytes that the tab may hold (row 24 of ADR-001), also while the page is loaded again and the browser still has the old game. */
const TAB = 1200
/** The four controls that make him walk, in the order in which `walk` tries them, and the same ones the other way round. */
const HERE = ['avanti', 'sinistra', 'indietro', 'destra']
const BACK = ['indietro', 'destra', 'avanti', 'sinistra']
/** The entries of the pause in their order. */
const PAUSE = ['pausa-riprendi', 'pausa-salva', 'pausa-scheda', 'pausa-mappa', 'menu-opzioni', 'menu-superpoteri', 'menu-comandi', 'pausa-menu']
/** Pages that may lie on the pause, the topmost first. */
const PAGES = ['opzioni', 'mappa', 'scheda', 'superpoteri', 'comandi', 'pausa']

export const STEPS = [
  ...['title', 'menu', 'new-game', 'hero', 'run', 'save'].map(name => PLAYED.find(step => step.name === name)),
  { name: 'mashing', about: 'wild hands on keys, both mouse buttons and the wheel, in the forest and on every page', screen: isInGame, play: mash },
  size('smallest', 'the smallest window that Chrome makes', [500, 300]),
  size('small', '400 x 300, which Chrome gives to a page but not to a window', [400, 300], { isPretended: true }),
  size('wide', 'a very wide and low window', [1800, 320]),
  size('large', 'a window that is larger than the screen', [2560, 1440]),
  size('usual', 'back to a usual window', [1280, 720]),
  {
    name: 'size-often', about: 'three sizes at once, then many as if somebody drags the rim of the window, while the hero runs', screen: isInGame,
    async play(player, { log }) {
      await calm(player)
      const { resize } = player.driver
      const key = keyOf(player.state.settings, 'avanti')
      await player.hold(key)
      const start = Date.now()
      for (const size of [[700, 620], [1500, 500], [1100, 700]]) await resize(size)
      const milliseconds = Date.now() - start
      if (milliseconds > 1000) throw new Error(`the three sizes took ${milliseconds} ms, so this proves nothing`)
      await filled(player, [1100, 700], log)
      const [steps, began] = [25, Date.now()]
      for (let step = 1; step <= steps; step++) {
        await resize([1100 - step * 16, 700 - step * 12])
        await sleep(30)
      }
      player.note(`three sizes in ${milliseconds} ms, then ${steps} in ${Date.now() - began} ms`)
      await filled(player, [1100 - steps * 16, 700 - steps * 12], log)
      if (!isRunning(player.state)) throw new Error(`a new size must not stop the running game. Now: ${brief(player.state)}`)
      await player.release(key)
      await answers(player)
    },
  },
  {
    name: 'size-map', about: 'other sizes while the map is open, and then a click on the map', screen: isInGame,
    async play(player, { picture, log }) {
      await calm(player)
      await player.openPage(keyOf(player.state.settings, 'mappa'), 'mappa-titolo')
      for (const size of [[820, 460], [1500, 520]]) {
        await player.driver.resize(size)
        await filled(player, size, log)
        const isOpen = state => isPaused(state) && player.find(state, 'mappa-titolo')
        const title = isOpen(await player.until('the map to stay open', isOpen, { seconds: 3 }))
        if (!fits(title, size)) throw new Error(`the title does not fit into ${size.join(' x ')}`)
        await player.frames(SEEN_FRAMES * 3)
        await picture(`${size[0]}`)
      }
      // The sign in the legend, on the left side, is no place.
      const isPlace = ({ text, at }) => text === player.label('mappa-ignoto-segno') && at[0] > player.state.size[0] * 0.42
      const place = player.state.texts.find(isPlace)
      if (!place) throw new Error('the map shows no place where to go')
      await player.click(place.at)
      const { journey } = await player.until('the hero to set out', state => isRunning(state) && typeof state.journey === 'number', { seconds: 15 })
      player.note(`a click on the map sends him on a way of ${Math.round(journey)} m`)
      await walk(player, 1)
      if (typeof player.state.journey === 'number') throw new Error('a key does not end the journey')
    },
  },
  {
    name: 'size-full', about: 'F fills the whole screen, and F again ends it', screen: isInGame,
    async play(player, { picture, log }) {
      await player.driver.resize([1280, 720])
      await calm(player)
      const key = keyOf(player.state.settings, 'schermo')
      await player.press(key)
      const { screen } = await until(player, 'the full screen', ({ isFullscreen, inner, screen }) => isFullscreen && `${inner}` === `${screen}`)
      await filled(player, screen, log)
      // Here Escape belongs to the browser: it ends the full screen. P is the key of the game.
      await player.pressUntil(keyOf(player.state.settings, 'pausa'), 'the pause', isPaused)
      await picture('pause')
      await player.choose('pausa-riprendi', 'the forest after a click', isRunning)
      await player.frames(SEEN_FRAMES * 3)
      await picture('forest')
      await player.press(key)
      await until(player, 'the end of the full screen', ({ isFullscreen }) => !isFullscreen)
      await filled(player, [1280, 720], log)
      if (!isRunning(player.state)) throw new Error(`F must not stop the running game. Now: ${brief(player.state)}`)
    },
  },
  {
    name: 'focus-window', about: 'another window comes in front while a key is held down', screen: isInGame,
    async play(player, { picture }) {
      await calm(player)
      const key = keyOf(player.state.settings, 'avanti')
      await leaves(player, 'window', async () => {
        const { at } = player.state.hero
        await player.driver.strand(key)
        return player.until('the hero to run', ({ hero }) => flatDistance(hero.at, at) > 2, { seconds: 8 })
      }, picture)
      // It is not lost for ever: pressed anew it leads him on, and he stops when it is let go.
      const { at } = player.state.hero
      await walk(player, 2)
      await stands(player)
      player.note(`the same key leads him on for ${flatDistance(player.state.hero.at, at).toFixed(1)} m`)
    },
  },
  {
    name: 'focus-tab', about: 'another tab comes in front while the hero runs after the pointer', screen: isInGame,
    async play(player, { picture }) {
      await calm(player)
      const { at } = player.state.hero
      const way = heading(at, (await walk(player, 1.5)).hero.at)
      try {
        await leaves(player, 'tab', async () => {
          const start = player.state.hero.at
          await player.pointAhead(way)
          await player.driver.button('left', true)
          // Only a button that is held for half a second leads him after the pointer (`press` in assets/data/hero.ron). Before that it is a click,
          // and whoever clicked on a place still goes there after a pause.
          return player.until('the hero to run after the pointer', ({ hero }) => flatDistance(hero.at, start) > 6, {
            seconds: 8, meanwhile: () => player.pointAhead(way),
          })
        }, picture)
      } finally {
        // Not before: nobody tells a page behind another one that the button went up.
        await player.driver.button('left', false)
      }
    },
  },
  {
    name: 'by-itself', about: 'the running game reaches the server every few seconds, although nobody asks for it and nothing is said', screen: isInGame,
    async play(player, { server }) {
      await calm(player)
      let before = await server.saved()
      let start = Date.now()
      for (let times = 0; ; times++) {
        await walk(player, 4, times % 2 ? HERE : BACK)
        const { state } = player
        const now = await server.saved()
        const seconds = ((Date.now() - start) / 1000).toFixed(1)
        // An altar on the way stores the game as well, and says so.
        if (state.saving !== 'Idle' || ['salvataggio-corso', 'salvataggio-fatto'].some(name => player.find(state, name))) {
          before = now
          start = Date.now()
        } else if (isNewer(now, before)) {
          player.note(`after ${seconds} s the server had a game that is ${(now.seconds_played - (before?.seconds_played ?? 0)).toFixed(0)} s newer`)
          return
        }
        if (Date.now() - start > BY_ITSELF_MS * player.patience) throw new Error(`after ${seconds} s the server still has the old game`)
        if (times > 60) throw new Error('altars on every way: this place proves nothing')
      }
    },
  },
  {
    name: 'server-away', about: 'the server stops: the game goes on, and says that it could not save', screen: isInGame,
    async play(player, { server, picture }) {
      await calm(player)
      await save(player, 'a saved game', state => state.saving === 'Idle' && player.find(state, 'salvataggio-fatto'))
      await back(player)
      player.stored = await server.saved()
      const { hero } = player.state
      await server.stop()
      const start = Date.now()
      const { frame } = player.state
      await walk(player, 4)
      player.note(`he walks on for ${flatDistance(player.state.hero.at, hero.at).toFixed(1)} m`)
      const refused = await save(player, 'the word that nothing could be saved', state =>
        state.saving.startsWith('Failed') && player.find(state, 'salvataggio-errore'))
      await picture('refused')
      player.note(`after "${player.label('pausa-salva')}" the display says "${player.label('salvataggio-errore')}", saving is ${refused.saving}`)
      if (!isNewer(refused.saved, player.stored)) throw new Error('the game that waits is not newer than the one on the server')
      await back(player)
      for (let times = 0; Date.now() - start < AWAY_MS; times++) await walk(player, 3, times % 2 ? HERE : BACK)
      const { saved, saving, frame: now } = player.state
      if (!saving.startsWith('Failed')) throw new Error(`without a server the game says ${saving}`)
      player.waiting = saved
      const seconds = (Date.now() - start) / 1000
      player.note(`${now - frame} frames in ${seconds.toFixed(0)} s without a server`)
    },
  },
  {
    name: 'server-back', about: 'the server is there again: the last state is stored, and nobody does anything for it', screen: isInGame,
    async play(player, { server, picture }) {
      await server.start()
      const start = Date.now()
      if (!player.waiting) throw new Error('no game waits to be stored')
      const isTold = state => state.saving === 'Idle' && player.find(state, 'salvataggio-fatto')
      const { saved } = await player.until('the game to be stored by itself', isTold, { seconds: LONGEST_PAUSE + 5 })
      player.note(`stored by itself ${((Date.now() - start) / 1000).toFixed(1)} s after the server was back`)
      await picture('stored')
      const now = await server.saved()
      const lost = lostBetween(player.waiting, { id: now?.hero, at: now?.place }, now ?? {})
      // Meanwhile the game may have stored itself once more.
      if (lost.length || now.seconds_played < saved.seconds_played) {
        throw new Error(`the server has another game: ${lost.join('; ') || `of second ${now.seconds_played} and not of ${saved.seconds_played}`}`)
      }
      const [older, newer] = [player.stored, now].map(({ seconds_played }) => seconds_played.toFixed(1))
      player.note(`it has the game of second ${newer} now, and had the one of second ${older} before it went away`)
      await save(player, 'one more save', isTold)
      if (!isNewer(await server.saved(), now)) throw new Error('one more save has not reached the server')
      await back(player)
    },
  },
  {
    name: 'reload', about: 'the page is loaded again, and "Continua" leads to where the hero was', screen: isInGame, loads: 1,
    async play(player, { server, picture }) {
      await calm(player)
      const unsaved = ({ saved, hero }) => flatDistance(saved.place, hero.at)
      for (let tries = 0; tries < 6 && unsaved(player.state) < 5; tries++) await walk(player, 4)
      await stands(player)
      // Nobody saves here: the game does it when the page goes away. Twice a second it notes where the hero is.
      await sleep(1000)
      const { hero, game } = await player.look()
      player.note(`${unsaved(player.state).toFixed(1)} m from the place that was saved last`)
      player.state = null
      let megabytes = 0
      const watch = setInterval(() => { megabytes = Math.max(megabytes, memory() ?? 0) }, 100)
      try {
        await player.driver.restart()
        await player.until('the title after the page was loaded again', isIn('Title'), { seconds: 90 })
      } finally {
        clearInterval(watch)
      }
      if (megabytes) player.note(`the tab held at most ${megabytes.toFixed(0)} MB while the page was loaded again`)
      if (megabytes > TAB) throw new Error(`the tab may hold ${TAB} MB`)
      await player.pressUntil('Enter', 'the menu', isIn('MainMenu'))
      await player.until('"Continua" in the menu', state => player.find(state, 'menu-continua'))
      await player.frames(SEEN_FRAMES * 6, 4)
      await picture('menu')
      await player.choose('menu-continua', 'the forest', isRunning, { seconds: 40 })
      const state = await player.until('the hero in the forest', state => state.hero && state.game)
      const lost = lostBetween({ ...game, place: hero.at }, state.hero, state.game)
      if (lost.length) throw new Error(`the game is not the same: ${lost.join('; ')}`)
      player.note(`after "${player.label('menu-continua')}" he stands ${flatDistance(state.hero.at, hero.at).toFixed(2)} m from where he was`)
      if ((await server.saved())?.seed !== game.seed) throw new Error('the server has another game')
    },
  },
]

/** One size of the window, or of the page alone. */
function size(name, about, size, { isPretended = false } = {}) {
  return {
    name: `size-${name}`, about, screen: isInGame,
    async play(player, { picture, log }) {
      await calm(player)
      const { driver } = player
      try {
        await (isPretended ? driver.pretend(size) : driver.resize(size))
        await filled(player, size, log)
        await answers(player, picture)
        // The picture of the step comes when the page has its old size again.
        if (isPretended) await picture('forest')
      } finally {
        if (isPretended) await driver.pretend(null)
      }
    },
  }
}

/** Asks the page itself until `isTrue(view)`. */
async function until(player, what, isTrue, seconds = 10) {
  const end = Date.now() + seconds * 1000 * player.patience
  for (;;) {
    const view = await player.driver.view()
    if (isTrue(view)) return view
    if (Date.now() > end) throw new Error(`waited ${seconds * player.patience} s in vain for ${what}. Now: ${JSON.stringify(view)}`)
    await sleep(50)
  }
}

/** The window has got this size, and the picture of the game fills it. */
async function filled(player, wanted, log) {
  await until(player, `a window of ${wanted.join(' x ')}`, ({ inner }) => inner.every((length, i) => Math.abs(length - wanted[i]) <= 1))
  let view = null
  let misses = ['the game says nothing']
  await player.until('the picture to fill the window', () => !misses.length, {
    seconds: 10,
    meanwhile: async state => {
      view = await player.driver.view()
      misses = missesOf(view, state)
    },
  }).catch(error => {
    // Unless the game has stopped altogether, this says more than that somebody has waited in vain.
    throw view && failureOf(player.state) === null ? new Error(misses.join('; ')) : error
  })
  const { pixels } = player.state
  log(`the window: ${JSON.stringify(view)}, the forest: ${pixels.join(' x ')}`)
  player.note(`${view.inner.join(' x ')} filled, the forest drawn with ${pixels.join(' x ')}`)
}

/** The game answers in this window: Escape opens the pause, and a click on "Riprendi", where it is drawn, leads back and moves nobody. */
async function answers(player, picture = null) {
  await player.pressUntil('Escape', 'the pause', state => isPaused(state) && player.find(state, 'pausa-riprendi'))
  await player.frames(SEEN_FRAMES * 3)
  if (picture) await picture('pause')
  const { texts, size } = await player.look()
  const cut = PAUSE.map(name => player.label(name)).filter(label => !texts.some(text => text.text === label && fits(text, size)))
  if (cut.length) player.note(`not wholly in the window: ${cut.join(', ')}`)
  await player.choose('pausa-riprendi', 'the forest after a click', isRunning)
  await stands(player)
}

/** Back into the running game, as somebody who wants to go on with his own one. Nothing here begins a new one. */
async function back(player) {
  const isTime = player.nowAndThen({ milliseconds: 900, frames: 20 })
  return player.until('the running game', isRunning, {
    seconds: 60,
    meanwhile: async state => {
      speak(player, state)
      if (!isTime(state)) return
      const { screen, phase } = state
      if (phase === 'Fallen') {
        const button = player.find(state, 'caduta-avanti')
        return button && player.click(button.at)
      }
      if (phase === 'Talking' || screen === 'Title') return player.press('Enter')
      const own = screen === 'MainMenu' && !player.find(state, 'domanda-nuova') && player.find(state, 'menu-continua')
      if (own) return player.click(own.at)
      // One page after the other, and the choice of a hero as well
      if (screen !== 'Loading') await player.press('Escape')
    },
  })
}

/** Finds the words on the screen in the language that the game speaks now: the mashing may have chosen another one. */
function speak(player, { settings }) {
  const language = settings?.language ?? player.language
  if (player.speaks === language) return
  player.speaks = language
  player.texts = textsIn(language)
}

const isAlive = ({ life }) => life[0] > 0

/** The running game at a quiet place, so that no fight and no way of the step before disturbs this one. */
async function calm(player) {
  await back(player)
  let fallen = 0
  for (; fallen < 12 && player.state.enemies.some(isAlive); fallen++) {
    const { enemies_defeated: before } = player.state.game
    await player.driver.send({ strike: DEADLY })
    await player.until('the enemy to fall', ({ enemies, game }) => game.enemies_defeated > before || !enemies.some(isAlive), { seconds: 5 })
  }
  if (fallen) player.note(`${fallen} enemies struck down by the test hooks`)
  const { hero, journey, places } = player.state
  if (!hero.is_on_ground || hero.height > 1 || typeof journey === 'number' || flatDistance(hero.at, places.start) > VILLAGE) {
    await player.land(places.start)
    player.note('brought back to the village by the test hooks')
  }
  return stands(player)
}

/** The hero stands still, although nobody holds him: in the mind of the game no key and no button is down any more. */
async function stands(player) {
  await player.until('the hero to stand still', ({ hero }) => hero.is_on_ground && Math.hypot(...hero.velocity) < 0.1, { seconds: 10 })
  const { at } = player.state.hero
  await player.frames(45, 3)
  const moved = flatDistance(player.state.hero.at, at)
  if (moved > STANDS) throw new Error(`the hero goes on by himself for ${moved.toFixed(1)} m, although nothing is held down`)
  return player.state
}

/** So many metres with a key, in the first direction in which nothing stands in his way. */
async function walk(player, metres, controls = HERE) {
  const from = player.state.hero.at
  for (const control of controls) {
    const key = keyOf(player.state.settings, control)
    await player.hold(key)
    const isThere = await player.until(`${metres} m`, ({ hero }) => flatDistance(hero.at, from) > metres, { seconds: 1 + metres / 2 })
      .catch(() => null)
    await player.release(key)
    if (!isRunning(await player.look())) throw new Error(`the game stopped running on the way. Now: ${brief(player.state)}`)
    if (isThere) return player.state
  }
  throw new Error(`no key leads the hero ${metres} m away. Now: ${brief(player.state)}`)
}

/** "Salva" in the pause, until `isAnswered`. Stays there. */
async function save(player, what, isAnswered) {
  await player.pressUntil('Escape', 'the pause', isPaused)
  // The game also saves by itself. Its word about that has to be gone, or somebody might take it for the answer to the click.
  let quiet = null
  await player.until('the display to be silent', state => {
    const isSilent = state.saving !== 'Busy' && !player.find(state, 'salvataggio-fatto') && !player.find(state, 'salvataggio-errore')
    quiet = isSilent ? quiet ?? state.frame : null
    return quiet !== null && state.frame >= quiet + SEEN_FRAMES
  })
  return player.choose('pausa-salva', what, (state, isClicked) => isClicked && isAnswered(state))
}

/**
 * `run` makes the hero run with something that stays held down, and then the page loses the focus. The game has to pause by itself, and to go on
 * where it was with nothing held down, although nobody has told it that anything was let go.
 */
async function leaves(player, how, run, picture) {
  const { driver } = player
  await driver.heard()
  const { hero } = await run()
  const uncover = await driver.cover(how)
  try {
    if (how === 'window') {
      await player.until('the game to pause by itself', isPaused, { seconds: 5 })
      await picture('behind')
    } else {
      // Nobody draws what nobody sees: the frames stand still until the tab is in front again.
      await sleep(1000)
      const { frame } = await player.look()
      await sleep(1000)
      player.note(`${(await player.look()).frame - frame} frames in a second behind the other tab`)
    }
  } finally {
    await uncover()
  }
  await until(player, 'the page to be in front again', view => view.isInFront)
  const { hero: rested } = await player.until('the game to be paused', isPaused, { seconds: 5 })
  await player.frames(60, 4)
  if (!isPaused(player.state)) throw new Error(`the game went on by itself. Now: ${brief(player.state)}`)
  await picture('paused')
  const events = [...new Set(await driver.heard())]
  const heard = events.join(', ')
  if (!events.includes('blur') || (how === 'tab' && !events.includes('hidden'))) throw new Error(`the page did not lose the focus: ${heard}`)
  if (events.some(event => event.startsWith('keyup'))) throw new Error(`the page has heard that the key went up, so this proves nothing: ${heard}`)
  await player.choose('pausa-riprendi', 'the forest', isRunning)
  await stands(player)
  const moved = flatDistance(player.state.hero.at, rested.at)
  // Whoever runs takes one more step before he stands.
  if (moved > 1.5) throw new Error(`the hero is ${moved.toFixed(1)} m away from where the game paused`)
  const speed = Math.hypot(...hero.velocity).toFixed(1)
  player.note(`he ran at ${speed} m/s when the game paused by itself; afterwards he stood still, ${moved.toFixed(2)} m from there`)
  player.note(`the page heard: ${heard}`)
}

/** Mashes what the dice say for so many minutes. The ways back into the game do not count. */
async function mash(player, { seed, minutes, picture, log }) {
  await back(player)
  const { driver } = player
  const first = player.state
  const next = deeds(dice(seed))
  /** Keys that stay down, and for how many more deeds. */
  const held = new Map()
  const counts = { deeds: 0, keys: 0, clicks: 0, drags: 0, wheel: 0 }
  const spent = { all: 0 }
  const pages = new Set()
  const ledBack = {}
  const guests = []
  let lostSince = null
  let shown = 0

  const down = key => {
    counts.keys++
    return driver.key(key, true)
  }
  async function letGo() {
    for (const key of held.keys()) await driver.key(key, false)
    held.clear()
  }
  async function act(deed, { size, texts }) {
    const place = shares => shares.map((share, i) => share * size[i])
    const told = at => at.map(Math.round).join(' ')
    if (deed.kind === 'tap') {
      log(`tap ${deed.keys.join(' + ')} for ${deed.milliseconds} ms`)
      await Promise.all(deed.keys.map(down))
      await sleep(deed.milliseconds)
      await Promise.all(deed.keys.filter(key => !held.has(key)).map(key => driver.key(key, false)))
    } else if (deed.kind === 'hold') {
      log(`hold ${deed.key} for ${deed.deeds} deeds`)
      await down(deed.key)
      held.set(deed.key, deed.deeds)
    } else if (deed.kind === 'click') {
      const text = deed.text === null ? null : texts[Math.floor(deed.text * texts.length)]
      const at = text?.at ?? place(deed.at)
      log(`click ${deed.button} at ${told(at)}${text ? ` on "${text.text.replaceAll('\n', ' ')}"` : ''}`)
      counts.clicks++
      await driver.pointer(...at)
      // A button takes a click only if the pointer was there a frame earlier.
      if (text) await sleep(40)
      await driver.button(deed.button, true)
      await sleep(deed.milliseconds)
      await driver.button(deed.button, false)
    } else if (deed.kind === 'drag') {
      const [from, to] = [place(deed.from), place(deed.to)]
      log(`drag ${deed.button} from ${told(from)} to ${told(to)}`)
      counts.drags++
      await driver.pointer(...from)
      await driver.button(deed.button, true)
      for (let move = 1; move <= deed.moves; move++) {
        await driver.pointer(...from.map((value, i) => value + ((to[i] - value) * move) / deed.moves))
        await sleep(16)
      }
      await driver.button(deed.button, false)
    } else {
      log(`wheel ${deed.notches}`)
      counts.wheel++
      await driver.wheel(deed.notches)
    }
    for (const [key, left] of held) {
      held.set(key, left - 1)
      if (left > 0) continue
      held.delete(key)
      await driver.key(key, false)
    }
  }
  /** Somebody else takes over the keyboard for a moment and leads the game back into the forest. */
  async function leadBack(why) {
    log(`led back from ${why}. ${brief(player.state)}`)
    ledBack[why] = (ledBack[why] ?? 0) + 1
    if (player.state.screen === 'CharacterSelect') player.note('the mashing got as far as the choice of a hero for a new game, and was led back')
    await letGo()
    await back(player)
    lostSince = null
  }

  try {
    while (spent.all < minutes * 60_000) {
      const from = Date.now()
      const state = await player.look()
      speak(player, state)
      if (!isOpenToChance(state)) {
        await leadBack(`the screen ${state.screen}`)
        continue
      }
      lostSince = isRunning(state) ? null : lostSince ?? from
      if (lostSince !== null && from - lostSince > LOST_MS) {
        await leadBack(`${LOST_MS / 1000} s without the forest (${state.phase})`)
        continue
      }
      const visitor = GUESTS[counts.deeds % GUESTS_AGAIN_AFTER]
      if (visitor && !guests.includes(visitor)) guests.push(visitor)
      if (isRunning(state) && guests.length) {
        const guest = guests.shift()
        log(`test hook ${JSON.stringify(guest)}`)
        await driver.send(guest)
      }
      counts.deeds++
      await act(next.next().value, state)
      const milliseconds = Date.now() - from
      spent.all += milliseconds
      spent[state.phase] = (spent[state.phase] ?? 0) + milliseconds
      if (isPaused(state)) pages.add(PAGES.find(name => player.find(state, `${name}-titolo`)))
      if (spent.all > ((shown + 1) * minutes * 60_000) / 6) {
        await picture(`wild-${++shown}`)
        log(`now: ${brief(state)}`)
      }
    }
  } finally {
    await letGo()
  }
  await back(player)
  if ((await driver.view()).isFullscreen) {
    player.note('the mashing had filled the whole screen')
    // Whoever ends it without the key of the game finds the game paused, in the middle of whatever the hero does. The page hears of it a moment later.
    await driver.leaveFullscreen()
    await player.until('the pause after the full screen', isPaused, { seconds: 5 })
  }
  const { game, settings, hero } = await back(player)
  const { deeds: all, keys, clicks, drags, wheel } = counts
  player.note(`${all} deeds: ${keys} keys, ${clicks} clicks, ${drags} drags, ${wheel} times the wheel`)
  player.note(Object.entries(spent).slice(1).map(([phase, time]) => `${phase} ${Math.round(time / 1000)} s`).join(', '))
  player.note(`pages: ${[...pages].filter(Boolean).join(', ') || 'none'}`)
  player.note(`led back: ${Object.entries(ledBack).map(([why, count]) => `${count} x from ${why}`).join(', ') || 'never'}`)
  player.note(`settings changed: ${changesOf(first.settings, settings).join(', ') || 'none'}`)
  if (game.seed !== first.game.seed || hero.id !== first.hero.id) {
    throw new Error(`the mashing has begun a new game with ${hero.id} over the one of ${first.hero.id} that was saved`)
  }
  await calm(player)
}
