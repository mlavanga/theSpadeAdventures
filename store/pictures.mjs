// Makes the pictures with which the game appears in Google Play and in the App Store: real scenes of the game, in three languages and in every
// size that the stores want, and icon and banner for Google.
//
//   node store/pictures.mjs --web FOLDER --server PROGRAM [--out dist/store] [--only google/en-US/phone] [--scene swing]
//
// Nothing is painted over and nothing is added: the game runs in Chrome as on a phone or a tablet of the wanted size, fingers play it, and at
// the right moment its time stands still (test hook `slow`). Then the camera goes around the hero as it does for every player, and the same moment
// is photographed in all sizes. Every language is played anew. How to use it: store/README.md.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { dirname, join, relative, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { pathToFileURL } from 'node:url'
import { parseArgs } from 'node:util'
import { startServer } from '../e2e/play/drivers.mjs'
import { angleOf, checksum, flatDistance, heading, minus, plus, readTexts, times, turnBetween, turned } from '../e2e/play/helpers.mjs'
import { Fingers, isOn } from '../e2e/play/touch.mjs'
import { openBrowser } from '../e2e/tools/browser.mjs'
import { hide } from '../e2e/tools/screen.mjs'

const ROOT = resolve(import.meta.dirname, '..')

// ---------------------------------------------------------------------------------------------------------------------------------------------
// What is made
// ---------------------------------------------------------------------------------------------------------------------------------------------

/**
 * The screens: width and height in points, which decide how large buttons and words are, and pixels per point. `scenes`: in this order. `hasMouse`: this one is not
 * touched, so the display shows keys instead of buttons for the thumbs.
 */
const DEVICES = {
  phone: {
    store: 'google', points: [768, 432], density: 2.5, // 1920 x 1080
    scenes: ['swing', 'mapinguari', 'heroes', 'water', 'colosso', 'village', 'map', 'ceiba'],
  },
  tablet: {
    store: 'google', points: [1280, 720], density: 2, // 2560 x 1440: the console takes nothing but 16:9 for tablets, too
    scenes: ['swing', 'mapinguari', 'heroes', 'water'],
  },
  iphone: {
    store: 'apple', points: [956, 440], density: 3, // 2868 x 1320
    scenes: ['swing', 'mapinguari', 'heroes', 'water', 'colosso', 'village'],
  },
  // The iPhones of most people. Without pictures of its own App Store Connect shows those of the large one there, pale and as "0 of 10".
  'iphone-medium': {
    store: 'apple', points: [874, 402], density: 3, // 2622 x 1206
    scenes: ['swing', 'mapinguari', 'heroes', 'water', 'colosso', 'village'],
  },
  ipad: {
    store: 'apple', points: [1376, 1032], density: 2, // 2752 x 2064
    scenes: ['swing', 'mapinguari', 'heroes', 'water'],
  },
  // The last one, because the display stays with the keys until the next finger.
  mac: {
    store: 'apple', points: [1440, 900], density: 2, hasMouse: true, // 2880 x 1800
    scenes: ['swing', 'mapinguari', 'heroes', 'water', 'colosso', 'village', 'map', 'ceiba'],
  },
}

/** What the browser has to say so that the game speaks this language, and the name of its folder in each store. */
const LANGUAGES = {
  it: { locale: 'it-IT', google: 'it-IT', apple: 'it' },
  en: { locale: 'en-US', google: 'en-US', apple: 'en-US' },
  es: { locale: 'es-ES', google: 'es-ES', apple: 'es-ES' },
}

/**
 * One entry for each scene.
 *
 *   game     what differs from `gameOf` in the saved game with which it begins; without it the scene is in the main menu
 *   play     leads to the moment and stops the time there
 *   look     where the camera looks then: `yaw` in degrees (0 south, 90 east, 180 north, -90 west) or `beside` the way to the enemy (to the left),
 *            and `down`. `looks`: what is different on one kind of screens: `iphone` counts for both of them
 *   open     opens the page that is shown. If it returns a function, that one waits for the best moment of the picture on a screen
 *
 * Angles and places are those of assets/data/world.ron: x runs to the east and z to the south, in metres. The light comes from the north-west.
 */
const SCENES = [
  {
    name: 'swing', about: 'Iara flies on a vine from tree to tree, high above the village, through the shafts of light',
    game: { hero: 'iara' },
    play: player => swing(player, { vine: [-53, 250], towards: -150, far: 3.1 }),
    look: { yaw: -60, down: 16 },
  },
  {
    name: 'mapinguari', about: 'Toro makes the ground burst before the lord of the Tana',
    game: { hero: 'toro', level: 10 },
    play: player => hitLord(player, { arena: [-76, -286], from: 0, near: 5.6, power: 0, far: 3.8 }),
    look: { beside: -42, down: 9 },
    // The display is large there: beside its bars, not below them.
    looks: { iphone: { beside: -65, down: 8 } },
  },
  {
    name: 'heroes', about: 'the page on which the player chooses one of the four heroes',
    open: async player => {
      await player.choose('menu-nuova', 'the four heroes', isIn('CharacterSelect'))
      const opened = Date.now()
      // The second weapon looks better in her hands. On the iPhone its row is at the edge of the list, half faded out, so there it is the first one.
      return device => untilFace(opened, kindOf(device) === 'iphone' ? 1 : 2)
    },
  },
  {
    name: 'water', about: 'Iara sends the water snake against a troll, in the flooded wood',
    game: { hero: 'iara', level: 10 },
    play: player => hitGuest(player, { at: [-270, 70], towards: -140, guest: 'troll_di_fango', power: 1, later: 8, far: 3.8 }),
    look: { beside: -32, down: 8 },
  },
  {
    name: 'colosso', about: 'Zeno sends his pulse through the largest of the robots, in the Cantiere',
    game: { hero: 'zeno', level: 10 },
    play: player => hitLord(player, { arena: [286, -46], from: 150, near: 8, when: 'Windup', power: 0, far: 4 }),
    look: { beside: -62, down: 7 },
    looks: { iphone: { beside: -75, down: 6 } },
  },
  {
    name: 'village', about: 'Toro asks Ambra for help, in the village',
    game: { hero: 'ambra' },
    open: player => talk(player, { to: 'toro', from: -100, line: 1 }),
  },
  {
    name: 'map', about: 'the whole map of the forest, with Zeno in the middle of it',
    game: { hero: 'zeno', place: [-7, 1, -22] },
    open: player => unfoldMap(player),
  },
  {
    name: 'ceiba', about: 'Ambra before the Grande Ceiba in the sun, where nobody is after her',
    game: { hero: 'ambra' },
    play: player => rest(player, { at: [-7, -22], towards: [0, 0], far: 4 }),
    look: { yaw: 36, down: 6 },
  },
]

/** Two devices are of one kind if their names begin alike. */
const kindOf = device => device.split('-')[0]

/**
 * The wide pictures without words, the same for all languages: scenes as above, but the camera stands farther away. Each is a part of the picture of a
 * very large screen, on which the display keeps to the edges. `cut`: left, top and width of that part.
 *
 * Google may cut the edges off its banner and lay a button over the middle, so the heroine is in the left third. Apple cuts the sides off, more or less
 * of them on every device, so the heroine is in the middle: 1646 x 661 pixels of the header and 1084 x 515 of the other one are always seen.
 */
const WIDE = {
  'google/banner.png': {
    game: { hero: 'iara' },
    play: player => swing(player, { vine: [-53, 250], towards: -150, far: 4.2 }),
    look: { yaw: -60, down: 14 },
    points: [2560, 1440], density: 1, cut: [516, 172, 2040], size: [1024, 500],
  },
  'apple/header.png': {
    game: { hero: 'iara' },
    play: player => swing(player, { vine: [-53, 250], towards: -150, far: 4.2 }),
    look: { yaw: -60, down: 14 },
    points: [3840, 2160], density: 1, cut: [0, 250, 3840], size: [3840, 1646],
  },
  'apple/search.png': {
    game: { hero: 'iara' },
    play: player => swing(player, { vine: [-53, 250], towards: -150, far: 3.7 }),
    look: { yaw: -60, down: 14 },
    points: [2880, 1620], density: 1, cut: [480, 190, 1920], size: [1920, 1280],
  },
}

/** The icon for Google Play: the drawings of the app, and this square of their 108 units, as for the icon of the App Store. */
const ICON = { drawings: ['forest', 'emblem'], square: [16, 16, 76], size: 512 }

// ---------------------------------------------------------------------------------------------------------------------------------------------
// The game in the browser
// ---------------------------------------------------------------------------------------------------------------------------------------------

const read = path => readFileSync(join(ROOT, path), 'utf8')
const textsOf = language => readTexts(...readdirSync(join(ROOT, 'assets/i18n', language)).filter(file => file.endsWith('.ftl'))
  .map(file => read(join('assets/i18n', language, file))))

const isIn = (screen, phase) => state => state.screen === screen && (!phase || state.phase === phase)
const isRunning = state => isIn('InGame', 'Running')(state) && Boolean(state.hero)

/** The screen on which the scenes are played: small, so that the game has many pictures in every second. */
const PLAY = { points: [768, 432], density: 1 }
/** The forest has at most so many pixels, whatever the screen has (`largest` in assets/data/graphics.ron). */
const LARGEST = [2560, 1440]

/** Runs in the page before the game. */
function prepare() {
  // The game asks how many pixels its canvas really covers. Chrome counts those of the screen of this computer there.
  const { get } = Object.getOwnPropertyDescriptor(ResizeObserverEntry.prototype, 'contentBoxSize')
  const inPixels = length => Math.round(length * devicePixelRatio)
  Object.defineProperty(ResizeObserverEntry.prototype, 'devicePixelContentBoxSize', {
    configurable: true,
    get() { return get.call(this).map(box => ({ inlineSize: inPixels(box.inlineSize), blockSize: inPixels(box.blockSize) })) },
  })
  // A device for the hand draws the forest with at most 1080 lines (assets/data/graphics.ron). This one may draw as many as a computer.
  const ask = window.matchMedia.bind(window)
  window.matchMedia = query => ask(query === '(pointer: coarse)' ? 'not all' : query)
}

/** Opens the game with a server of its own, whose folder is thrown away afterwards. `parent`: where to make it, not in the memory of this computer. */
async function openGame({ web, program, parent, language = 'it' }) {
  const lessons = [...read('assets/i18n/it/hud.ftl').matchAll(/^(impara-[a-z-]+) =/gm)].map(([, name]) => name)
  Object.assign(process.env, {
    THESPADE_SETTINGS_QUALITY: 'alto', THESPADE_SETTINGS_IS_SMOOTH: 'false', THESPADE_SETTINGS_CAMERA_SHAKE: '0', THESPADE_SETTINGS_VOLUME: '0',
    // No hints: he has learnt everything.
    THESPADE_SETTINGS_LEARNT: JSON.stringify(lessons),
  })
  mkdirSync(parent, { recursive: true })
  const folder = mkdtempSync(join(parent, '.game-'))
  const server = await startServer({ program, web, folder })
  const { page, version, close } = await openBrowser('chrome', { width: 1920, height: 1080, isFullscreen: true, locale: LANGUAGES[language].locale })
  const cdp = await page.context().newCDPSession(page)
  const room = await page.evaluate(() => [innerWidth, innerHeight])
  const errors = []
  page.on('pageerror', error => errors.push(String(error)))
  page.on('console', message => { if (message.type() === 'error') errors.push(message.text()) })
  const ask = async expression => {
    const { result, exceptionDetails } = await cdp.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
    return result.value
  }
  const nobody = what => async () => { throw new Error(`there is no ${what} here`) }
  let clock = 0
  const driver = {
    version, errors, ask,
    state: () => ask('window.__thespade?.state() ?? null').catch(() => null),
    send: (...orders) => ask(`${JSON.stringify(orders)}.map(order => JSON.parse(window.__thespade.command(JSON.stringify(order))))`),
    async touch(id, phase, x, y) {
      const type = { start: 'touchStart', move: 'touchMove', end: 'touchEnd', cancel: 'touchCancel' }[phase]
      clock = Math.max(clock + 0.001, Date.now() / 1000)
      await cdp.send('Input.dispatchTouchEvent', { type, touchPoints: phase === 'cancel' ? [] : [{ id, x, y }], timestamp: clock })
    },
    pointer: (x, y) => cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y }),
    key: nobody('keyboard'), button: nobody('mouse'), wheel: nobody('mouse'),
    async picture(file, { quality = null } = {}) {
      const { data } = await cdp.send('Page.captureScreenshot', quality ? { format: 'jpeg', quality } : { format: 'png' })
      writeFileSync(file, Buffer.from(data, 'base64'))
    },
    /** How much there is to see in a part of the screen: bytes for every point of a picture of it. */
    async detail(clip) {
      const { data } = await cdp.send('Page.captureScreenshot', { format: 'png', clip: { ...clip, scale: 1 } })
      return (data.length * 0.75) / (clip.width * clip.height)
    },
    /** Leaves the game, does something while nobody plays, and opens it again. */
    async restart(meanwhile) {
      await page.goto('about:blank')
      await meanwhile()
      await page.goto(server.url, { timeout: 60_000 })
    },
    /** Another screen for the same game. Whatever does not fit into the window is shown smaller; pictures have all pixels all the same. */
    show: ({ points: [width, height], density }) => cdp.send('Emulation.setDeviceMetricsOverride', {
      width, height, deviceScaleFactor: density, mobile: true, scale: Math.min(1, room[0] / width, room[1] / height),
      screenOrientation: { type: 'landscapePrimary', angle: 90 },
    }),
  }
  await driver.show(PLAY)
  await cdp.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 10 })
  await page.addInitScript(prepare)
  await page.goto(server.url, { timeout: 60_000 })
  return {
    player: understand(new Fingers(driver, {}, 4), language), driver, page, server,
    async close() {
      await close()
      await server.stop()
      rmSync(folder, { recursive: true, force: true })
    },
  }
}

/** From now on the player reads this language. */
const understand = (player, language) => Object.assign(player, { language, texts: textsOf(language), passing: passingTexts(language) })

/** All places of the forest by the names that a saved game has for them. */
const PLACES = [...new Set([...read('assets/data/world.ron').matchAll(/name: "(luogo-[a-z]+)"/g)].map(([, name]) => name))]
const MAP = Number(read('crates/core/src/progress.rs').match(/MAP: u32 = (\d+)/)[1])

/** The saved game of somebody who has played for an hour and a half: he knows every place, so none is announced. */
const gameOf = more => ({
  hero: 'ambra', weapon: 0, difficulty: 'facile', seed: 1, level: 9, experience: 160, life: 1, energy: 1, place: [0, 2, 205], altar: null, seeds_found: 1,
  places_found: PLACES, is_won: false, enemies_defeated: 41, bosses_defeated: 0,
  errands: [{ name: 'passi', step: 255, count: 0 }, { name: 'signori', step: 0, count: 0 }], follows: null, sap: 3, map: MAP, seconds_played: 5400,
  ...more,
})

/** Puts a saved game on the server, or takes the one away that is there. */
async function store(server, game) {
  const slot = new URL('api/save', server.url)
  const { save_version: version } = await fetch(new URL('api/health', server.url)).then(answer => answer.json())
  const headers = { 'if-match': (await fetch(slot)).headers.get('etag') }
  const content = JSON.stringify(game)
  const answer = await fetch(slot, game
    ? { method: 'PUT', headers, body: `{"version":${version},"checksum":"${checksum(version, content)}","content":${content}}` }
    : { method: 'DELETE', headers })
  if (!answer.ok) throw new Error(`the server refuses the saved game: ${answer.status} ${await answer.text()}`)
}

/** Loads the page anew, chooses the language, and goes on with this game, or stays in the menu if there is none. */
async function begin({ player, driver, server }, game, language = player.language) {
  // A finger that is still down would be so on the new page as well, and nobody would hear the next one.
  await player.letGoOfEverything()
  await driver.touch(1, 'cancel').catch(() => {})
  // Not before the page is gone: as long as it plays the last scene, it saves that one.
  await driver.restart(() => store(server, game))
  player.state = null
  player.liftAll()
  await player.until('the title', isIn('Title'), { seconds: 30 })
  await player.pressUntil('Enter', 'the menu', isIn('MainMenu'))
  await speak(player, language)
  if (!game) return player.look()
  await player.choose('menu-continua', 'the forest', isRunning)
  // The first moments are dark, and nobody listens to fingers.
  await player.until('a hero who stands', ({ hero }) => hero?.is_on_ground)
  await player.frames(30, 5)
  await sleep(500)
  return player.look()
}

/** Another language, chosen in the options of the main menu as a player does it. The game keeps it. */
async function speak(player, language) {
  if (player.language === language) return
  await player.choose('menu-opzioni', 'the options', state => player.find(state, 'opzioni-lingua'))
  // The name of the section is on the page all the time, the choice only when the section is open. Every tap on it brings the next language.
  await player.choose('opzioni-lingua', 'the languages', state => player.find(state, 'opzione-lingua-nota'))
  const [wanted, notes] = [textsOf(language), Object.keys(LANGUAGES).map(name => textsOf(name)['opzione-lingua-nota'])]
  const isTime = player.nowAndThen({ milliseconds: 900 })
  await player.until(`the language ${language}`, ({ texts }) => texts.some(({ text }) => text === wanted['opzione-lingua-nota']), {
    meanwhile: async state => {
      const row = state.texts.find(({ text }) => notes.includes(text))
      if (row && isTime(state)) await player.tap(row.at)
    },
  })
  understand(player, language)
  await player.pressUntil('Escape', 'the menu', state => player.find(state, 'menu-nuova'))
}

// ---------------------------------------------------------------------------------------------------------------------------------------------
// How a scene is made
// ---------------------------------------------------------------------------------------------------------------------------------------------

/**
 * The time of the forest stands still, or goes on. The camera obeys the fingers all the same. The hook lets at least a tenth of a millisecond pass with
 * every picture: that is little enough for all screens of one language, but not for all languages.
 */
const freeze = (player, isFrozen = true) => player.driver.send({ slow: isFrozen ? 0.1 : 0 })
/** So slowly that nobody misses a moment, however busy the computer is: at most so many milliseconds of the forest for every picture. */
const crawl = player => player.driver.send({ slow: 6 })
/** One step of the game for every picture: a button is noticed, and nobody gets far meanwhile. */
const step = player => player.driver.send({ slow: 17 })

/** Puts the hero on his feet there. `from`: height from which the ground is looked for, below the platforms. */
async function land(player, [x, z], { from = 6 } = {}) {
  await freeze(player)
  await player.driver.send({ teleport: [x, from, z] })
  await player.frames(4, 4)
  const { hero } = await player.look()
  await player.driver.send({ teleport: [x, hero.at[1] - hero.height + 0.05, z] })
  await freeze(player, false)
  await player.until('the hero on his feet', ({ hero }) => hero?.is_on_ground && flatDistance(hero.at, [x, 0, z]) < 1)
  await sleep(400)
}

/** Two fingers around a point of the screen: first they are so many points away from each other, then so many. */
async function pinch(player, [x, y], from, to) {
  const places = far => [['pinch', [x - far / 2, y]], ['other', [x + far / 2, y]]]
  for (const [name, at] of places(from)) await player.down(name, at)
  // Until the game knows that this will be no tap. From then on every point of the way counts.
  await sleep(450)
  await player.frames(4, 3)
  await player.glide(300, share => places(from + (to - from) * share))
  await sleep(60)
  for (const [name] of places(to)) await player.lift(name)
}

/**
 * Brings the camera so many metres behind the hero with two fingers. After every leap of the test hooks it stands at the usual distance again.
 * On a vine it stays a quarter farther away, in the fight with a lord a third.
 */
async function zoom(player, metres, usual = 5.5) {
  const [width, height] = player.state.size
  const ratio = usual / metres
  await pinch(player, [width * 0.7, height * 0.4], ...(ratio > 1 ? [80, 80 * ratio] : [80 / ratio, 80]))
}

/** So far away that it does not matter where exactly the camera stands. */
const FAR = 20_000

/** Where the camera looks: `yaw` as in SCENES, and `down`, in degrees. */
async function lookOf(player) {
  const { hero, size } = player.state
  const point = ([yaw, down]) => {
    const [a, b] = [yaw, down].map(angle => (angle * Math.PI) / 180)
    return plus(hero.at, [Math.sin(a) * Math.cos(b) * FAR, -Math.sin(b) * FAR, Math.cos(a) * Math.cos(b) * FAR])
  }
  const best = async angles => {
    const answers = await player.driver.send(...angles.map(angle => ({ project: point(angle) })))
    const away = answers.map(({ at }) => (at ? Math.hypot(at[0] - size[0] / 2, at[1] - size[1] / 2) : Infinity))
    const nearest = away.indexOf(Math.min(...away))
    if (away[nearest] === Infinity) throw new Error('nobody knows where the camera looks')
    return angles[nearest]
  }
  const around = ([yaw, down], step, count) => Array.from({ length: (2 * count + 1) ** 2 }, (_, i) =>
    [yaw + (Math.floor(i / (2 * count + 1)) - count) * step, down + ((i % (2 * count + 1)) - count) * step])
  let found = await best(Array.from({ length: 24 * 8 }, (_, i) => [Math.floor(i / 8) * 15 - 180, (i % 8) * 15 - 30]))
  for (const [step, count] of [[4, 3], [1, 4], [0.25, 4]]) found = await best(around(found, step, count))
  return { yaw: turnBetween(0, found[0]), down: found[1] }
}

/** How far one point of the way of a finger turns the view, in degrees, and which points only tell that it is no tap (assets/data/camera.ron). */
const DEGREES = (0.0055 * 180) / Math.PI
const FIRST = 12

/** Turns the view with one finger until it looks there. Between the buttons of the pages above and those of the thumb below there is room for it.
 * Only on the screen on which the scenes are played: on larger ones the same way of a finger turns the view farther. */
async function lookAt(player, { yaw, down }, { within = 0.6 } = {}) {
  for (let tries = 0; ; tries++) {
    await player.frames(7, 8)
    const look = await lookOf(player)
    const [across, along] = [turnBetween(yaw, look.yaw), down - look.down]
    if (Math.abs(across) < within && Math.abs(along) < within) return
    if (tries === 12) throw new Error(`the camera looks to ${look.yaw}, ${look.down} down instead of ${yaw}, ${down} down`)
    const [width, height] = player.state.size
    const [left, right, top, bottom] = [width * 0.48, width - 14, height * 0.17, height * 0.42]
    const limit = (value, most) => Math.max(-most, Math.min(most, value))
    const way = [limit(across / DEGREES, right - left - FIRST), limit(along / DEGREES, bottom - top - FIRST)]
    const long = Math.hypot(...way)
    const from = [way[0] > 0 ? left : right, way[1] > 0 ? top : bottom]
    if (Object.values(player.pads).some(pad => isOn(pad, from))) from[0] = width * 0.7
    await player.swipe(from, from.map((at, axis) => at + way[axis] * (1 + FIRST / long)), { milliseconds: 200, rest: 60, what: 'view' })
  }
}

/** How far a vine swings out to where `direction` points, in degrees, and how fast the hero goes there. */
function swingOf({ hero, vines }, vine, direction) {
  const rope = vines.find(({ index }) => index === vine.index)
  if (!rope || hero?.way !== `Vine(${vine.index})`) return null
  const along = way => way[0] * direction[0] + way[2] * direction[2]
  const out = minus(rope.tip, rope.anchor)
  return { angle: (Math.atan2(along(out), -out[1]) * 180) / Math.PI, speed: along(hero.velocity) }
}

/** Hangs the hero on the vine next to a place and lets him swing to where `towards` points, until he is high up and still rises. */
async function swing(player, { vine: [x, z], towards, far, angle: [least, most] = [34, 47] }) {
  const direction = turned([0, 0, 1], towards)
  await freeze(player)
  await player.driver.send({ teleport: [x, 11, z] })
  await player.frames(3, 3)
  const near = ({ tip }) => flatDistance(tip, [x, 0, z])
  const [vine] = (await player.look()).vines.filter(({ is_ladder }) => !is_ladder).sort((a, b) => near(a) - near(b))
  await player.driver.send({ teleport: plus(vine.tip, [0, -1.7, 0]) })
  await player.frames(3, 3)
  // The page has so much to do at first that he would fall past the vine from one picture to the next.
  await step(player)
  await player.until('the hero on the vine', ({ hero }) => hero.way === `Vine(${vine.index})`, {
    seconds: 6, meanwhile: async ({ action }) => {
      if (!action?.startsWith('Grab')) return
      await player.press('Enter', 30)
      // The next press would let go of it again.
      await player.frames(6, 3)
    },
  })
  await freeze(player, false)
  await zoom(player, far)
  await player.until('the best moment of the swing', state => {
    const now = swingOf(state, vine, direction)
    return now && now.angle > least && now.angle < most && now.speed > 1.5
  }, {
    // The thumb pushes him along, to and fro.
    seconds: 12, meanwhile: async state => {
      const now = swingOf(state, vine, direction)
      if (now) await player.pointAhead(now.speed > 0 ? direction : times(direction, -1))
    },
  })
  await freeze(player)
  await player.letGoOfEverything()
  await player.look()
}

/** The button of a superpower: the first or the second one. */
const POWERS = ['Tab', 'ShiftLeft']

/** The hero uses a superpower, and time stands still in the moment in which it hits whoever is before him, or `later`: so many slow pictures after it. */
async function strike(player, power, later) {
  const lives = ({ enemies }) => enemies.reduce((sum, { life }) => sum + life[0], 0)
  await step(player)
  const before = lives(await player.look())
  await player.press(POWERS[power])
  await crawl(player)
  await player.until('the blow', state => lives(state) < before - 1, { seconds: 8 })
  if (later) await player.frames(later, later)
  await freeze(player)
  await player.look()
}

/**
 * Leads the hero to the lord of an arena and lets him use a superpower when both stand close to each other. `from`: on which side he comes in, as an
 * angle, `stop`: metres before the middle at which he waits, `when`: what the lord has just begun when the hero strikes, `later`: see `strike`.
 */
async function hitLord(player, { arena: [x, z], from, power, far, stop = 3, near = 7, when, later }) {
  const side = turned([0, 0, 1], from)
  await land(player, [x + side[0] * 30, z + side[2] * 30], { from: 12 })
  const place = [x + side[0] * stop, player.state.hero.at[1], z + side[2] * stop]
  const isNear = ({ enemies }) => enemies.some(({ distance }) => distance < near)
  await player.turnTo(place)
  await player.runTo(place, { near: 1.5, seconds: 10, isEnough: isNear })
  await player.run(false)
  await zoom(player, far)
  // First his name is announced, for three seconds. Then the hero waits until he is free to strike.
  await player.until('the lord before the hero', state => !passes(player, state) && isNear(state) && state.hero.deed === 'None', { seconds: 10 })
  if (when) {
    // So the lord stands the same way in every language.
    await step(player)
    let before = when
    await player.until(`the lord's ${when}`, state => {
      const now = state.enemies[0]?.deed
      const isBeginning = now === when && before !== when
      before = now
      return isBeginning && isNear(state) && state.hero.deed === 'None'
    }, { seconds: 15 })
  }
  await strike(player, power, later)
}

/** The same with any enemy, whom a test hook calls. `towards`: where the hero looks. */
async function hitGuest(player, { at, towards, guest, power, later, far }) {
  await land(player, at)
  await zoom(player, far)
  await lookAt(player, { yaw: towards, down: 12 }, { within: 4 })
  await player.pointAhead(turned([0, 0, 1], towards))
  await player.run(true)
  await sleep(400)
  await player.run(false)
  await step(player)
  await player.driver.send({ summon: [guest, 5.4] })
  await player.until('the enemy', ({ enemies }) => enemies.some(({ distance }) => distance < 7), { seconds: 5 })
  await strike(player, power, later)
}

/** Goes a few steps to where he looks at that place, and stands still. */
async function rest(player, { at, towards: [x, z], far }) {
  await land(player, at)
  await zoom(player, far)
  const way = heading(player.state.hero.at, [x, 0, z])
  await lookAt(player, { yaw: angleOf(way), down: 8 }, { within: 5 })
  await player.pointAhead(way)
  await player.run(true)
  await sleep(500)
  await player.run(false)
  await player.until('the hero at rest', ({ hero }) => Math.hypot(...hero.velocity) < 0.01)
  await sleep(1000)
  await freeze(player)
}

/** On the page of the heroes the chosen one turns round, so many radians in a second, and begins with the face to the player (crates/ui/src/figure.rs). */
const TURNS = 0.6
/** Waits until she shows her face, a little to the side, with her first or her second weapon: whenever her back is seen, she changes them. */
async function untilFace(opened, weapon) {
  const round = (2000 * Math.PI) / TURNS
  const late = (Date.now() - opened - (weapon - 1) * round - 150) % (2 * round)
  await sleep(late > 0 ? 2 * round - late : -late)
}

/** Goes to somebody of the village, stands on that side before her, and listens until her line with this number. */
async function talk(player, { to, from, line }) {
  const { people } = await player.look()
  const { at } = people.find(({ id }) => id === to)
  await player.driver.send({ teleport: plus(plus(at, times(turned([0, 0, 1], from), 1.5)), [0, 0.05, 0]) })
  await sleep(300)
  await player.pressUntil('Enter', `${to} to speak`, isIn('InGame', 'Talking'), { seconds: 6 })
  for (let next = 1; next < line; next++) {
    const said = JSON.stringify((await player.look()).texts.map(({ text }) => text))
    await player.pressUntil('Enter', 'the next line', ({ texts }) => JSON.stringify(texts.map(({ text }) => text)) !== said, { seconds: 6 })
  }
  await sleep(1500)
}

/** Opens the map and makes it so small that the whole forest is on it. */
async function unfoldMap(player) {
  await player.pressUntil('KeyM', 'the map', state => state.phase === 'Paused' && player.find(state, 'mappa-titolo'))
  // The game paints it little by little in its first seconds. Blank paper makes a small picture, all the trees make a large one.
  const [width, height] = player.state.size
  const middle = { x: width * 0.5, y: height * 0.25, width: width * 0.3, height: height * 0.5 }
  for (const end = Date.now() + 60_000; (await player.driver.detail(middle)) < 1.2; await sleep(500)) {
    if (Date.now() > end) throw new Error('the map stays blank')
  }
  await pinch(player, [width * 0.64, height * 0.5], 200, 100)
  // A little upwards, so that the names on its lower edge are not cut.
  await player.swipe([width * 0.64, height * 0.6], [width * 0.64, height * 0.6 - FIRST - 10], { milliseconds: 200, rest: 60, what: 'view' })
  await sleep(600)
}

/** What the game says and takes back again after some seconds: none of it belongs on a picture. */
const PASSING = /^(scoperta|salvataggio-|avviso-|capo-|storia-|viaggio-|nota-|impara-)/
/** All these texts of a language without what stands in braces, because that is different every time. Some have several forms, one in each line. */
const passingTexts = language => readdirSync(join(ROOT, 'assets/i18n', language)).filter(file => file.endsWith('.ftl'))
  .flatMap(file => read(join('assets/i18n', language, file)).split(/^(?=[a-z][\w-]* =)/m)).filter(entry => PASSING.test(entry))
  .flatMap(entry => entry.replace(/^[\w-]+ =/, '').replaceAll(/\{[^{}]*->|^ *\*?\[[\w-]+\]/gm, '\n').split(/\{[^{}]*\}|[{}\n]/))
  .map(part => part.trim()).filter(part => part.length > 9 && !part.startsWith('#'))

/** Is there anything of that kind on the screen? It goes away with the time of the forest: while that stands still, it stays. */
function passes({ passing }, { texts }) {
  return texts.map(({ text }) => text).find(text => passing.some(part => text.includes(part))) ?? null
}

/** Waits until nothing moves any more: size, pixels and words stay as they are. */
async function isQuiet(player, { milliseconds = 1300 } = {}) {
  let last = { is: '', since: 0, frame: 0 }
  const state = await player.until('a picture that stands still', ({ size, pixels, texts, frame }) => {
    const is = JSON.stringify([size, pixels, texts.map(({ text }) => text).toSorted()])
    if (is !== last.is) last = { is, since: Date.now(), frame }
    return Date.now() - last.since > milliseconds && frame > last.frame + 15
  }, { seconds: 10 })
  const passing = passes(player, state)
  if (passing) throw new Error(`"${passing}" is on the picture`)
}

/**
 * Another screen in the middle of a game. The game hears of another size, but not of another density alone: it would go on with the pixels that it had,
 * and take every finger for one at another place. So the size changes twice.
 */
async function change(player, { points, density }) {
  for (const size of [points.map(length => length + 20), points]) {
    await player.driver.show({ points: size, density })
    await player.until('the new screen', state => state.size.every((length, axis) => Math.abs(length - size[axis]) < 1))
  }
}

/** Turns the camera as a scene wants it, shows the scene on this screen, and waits until the picture is sharp. */
async function pose(player, screen, look) {
  if (look) {
    await change(player, PLAY)
    const { hero, enemies } = player.state
    await lookAt(player, { yaw: look.yaw ?? angleOf(heading(hero.at, enemies[0].at)) + look.beside, down: look.down })
  }
  await change(player, screen)
  // Whatever the player used last decides what the display shows. The mouse rests at the edge, where nothing lights up below it.
  if (screen.hasMouse) for (const y of [0.6, 0.62]) await player.driver.pointer(screen.points[0] - 2, screen.points[1] * y)
  await isQuiet(player)
  // The words have every pixel of the screen, and the forest as many as the game draws at most.
  const [width, height] = screen.points.map(length => length * screen.density)
  const canvas = await player.driver.ask(`(({ width, height }) => [width, height])(document.querySelector('canvas'))`)
  const share = Math.min(1, LARGEST[0] / width, LARGEST[1] / height)
  const drawn = player.state.pixels
  if (canvas[0] !== width || canvas[1] !== height || drawn[1] < height * share - 2) {
    throw new Error(`the picture is not sharp: ${canvas.join(' x ')} for ${width} x ${height}, and the forest has ${drawn.join(' x ')}`)
  }
}

/** Plays a scene in one language and photographs its moment. `wanted`: device and file of every picture. */
async function shoot(game, scene, language, wanted) {
  const { player, driver } = game
  await driver.show(PLAY)
  await begin(game, scene.game ? gameOf(scene.game) : null, language)
  await scene.play?.(player)
  const best = await scene.open?.(player)
  for (const { device, file } of wanted) {
    await pose(player, DEVICES[device], scene.look && { ...scene.look, ...scene.looks?.[kindOf(device)] })
    mkdirSync(dirname(file), { recursive: true })
    await best?.(device)
    await driver.picture(file)
  }
  await freeze(player, false)
}

/** Plays the scene of a wide picture and cuts that out of the picture of a very large screen. */
async function drawWide(game, file, wide) {
  const { player, driver, page } = game
  await driver.show(PLAY)
  await begin(game, gameOf(wide.game))
  await wide.play(player)
  await pose(player, wide, wide.look)
  mkdirSync(dirname(file), { recursive: true })
  await driver.picture(file)
  await cutOut(page, file, wide)
  await freeze(player, false)
}

/** Does something with an empty tab beside the game, which has this size. */
async function inTab(page, [width, height], what) {
  const tab = await page.context().newPage()
  try {
    const cdp = await tab.context().newCDPSession(tab)
    await cdp.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false })
    return await what(tab)
  } finally {
    await tab.close()
  }
}

/** Keeps a part of a picture, in another size. The picture of a tab has no transparency, that of a canvas would have. */
const cutOut = (page, file, { cut: [left, top, width], size }) => inTab(page, size, async tab => {
  await tab.evaluate(async ({ data, left, top, width, size }) => {
    const image = new Image()
    image.src = `data:image/png;base64,${data}`
    await image.decode()
    const canvas = Object.assign(document.createElement('canvas'), { width: size[0], height: size[1] })
    const context = canvas.getContext('2d')
    context.imageSmoothingQuality = 'high'
    context.drawImage(image, left, top, width, (width * size[1]) / size[0], 0, 0, ...size)
    canvas.style.display = 'block'
    document.body.style.margin = 0
    document.body.replaceChildren(canvas)
  }, { data: readFileSync(file).toString('base64'), left, top, width, size })
  await tab.screenshot({ path: file })
})

/** Draws the icon out of the drawings of the app for Android, which are nearly SVG. */
async function drawIcon(page, file, { drawings, square, size } = ICON) {
  mkdirSync(dirname(file), { recursive: true })
  const texts = drawings.map(name => read(`xtask/package/android/res/drawable/${name}.xml`))
  const url = await inTab(page, [size, size], tab => tab.evaluate(async ({ texts, square: [left, top, side], size }) => {
    const of = (node, name, otherwise) => node.getAttributeNS('http://schemas.android.com/apk/res/android', name) ?? otherwise
    const definitions = []
    const fillOf = path => {
      const [gradient] = path.getElementsByTagName('gradient')
      if (!gradient) return of(path, 'fillColor', 'none')
      if (of(gradient, 'type') !== 'radial') throw new Error('only radial gradients are known here')
      const stops = [['startColor', 0], ['centerColor', 0.5], ['endColor', 1]].map(([name, at]) => `<stop offset="${at}" stop-color="${of(gradient, name)}"/>`)
      const place = `cx="${of(gradient, 'centerX')}" cy="${of(gradient, 'centerY')}" r="${of(gradient, 'gradientRadius')}"`
      definitions.push(`<radialGradient id="g${definitions.length}" gradientUnits="userSpaceOnUse" ${place}>${stops.join('')}</radialGradient>`)
      return `url(#g${definitions.length - 1})`
    }
    const shapes = node => [...node.children].map(child => {
      if (child.tagName === 'group') {
        const [x, y, wide, high] = [['translateX', 0], ['translateY', 0], ['scaleX', 1], ['scaleY', 1]].map(([name, usual]) => of(child, name, usual))
        return `<g transform="translate(${x} ${y}) scale(${wide} ${high})">${shapes(child)}</g>`
      }
      if (child.tagName !== 'path') throw new Error(`unknown part of a drawing: ${child.tagName}`)
      const line = `stroke="${of(child, 'strokeColor', 'none')}" stroke-width="${of(child, 'strokeWidth', 0)}"`
      const ends = `stroke-linecap="${of(child, 'strokeLineCap', 'butt')}" stroke-linejoin="${of(child, 'strokeLineJoin', 'miter')}"`
      return `<path d="${of(child, 'pathData')}" fill="${fillOf(child)}" ${line} ${ends}/>`
    }).join('')
    const parts = texts.map(text => shapes(new DOMParser().parseFromString(text, 'text/xml').documentElement)).join('')
    const inside = `<defs>${definitions.join('')}</defs>${parts}`
    const image = new Image()
    image.src = `data:image/svg+xml,${encodeURIComponent(
      `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${left} ${top} ${side} ${side}" width="${size}" height="${size}">${inside}</svg>`)}`
    await image.decode()
    const canvas = Object.assign(document.createElement('canvas'), { width: size, height: size })
    canvas.getContext('2d').drawImage(image, 0, 0, size, size)
    // It has a value for transparency, because Google wants 32 bits, although nothing is transparent.
    return canvas.toDataURL('image/png')
  }, { texts, square, size }))
  writeFileSync(file, Buffer.from(url.split(',')[1], 'base64'))
}

/** All pictures of a store and a language on one page, for whoever looks at them. */
async function drawSheet(page, file, pictures) {
  mkdirSync(dirname(file), { recursive: true })
  const cells = pictures.map(({ path, file }) => `<figure><img src="${pathToFileURL(file)}"><figcaption>${path}</figcaption></figure>`)
  const list = `${file}.html`
  writeFileSync(list, `<!doctype html><style>
    body { margin: 0; padding: 6px; width: 2388px; display: flex; flex-wrap: wrap; gap: 6px; background: #222; color: #fff; font: 15px sans-serif }
    figure { margin: 0 } img { display: block; height: 330px } figcaption { padding: 4px }</style>${cells.join('')}`)
  await inTab(page, [2400, 400], async tab => {
    await tab.goto(pathToFileURL(list).href)
    await tab.screenshot({ path: file, type: 'jpeg', quality: 88, fullPage: true })
  })
  rmSync(list, { force: true })
}

// ---------------------------------------------------------------------------------------------------------------------------------------------
// From the command line
// ---------------------------------------------------------------------------------------------------------------------------------------------

const USAGE = `Usage: node store/pictures.mjs [options]
  --web FOLDER       website with the test hooks (default: dist/e2e, which cargo xtask e2e builds)
  --server PROGRAM   thespade-server (default: target/release/thespade-server)
  --out FOLDER       default: dist/store
  --only PATH,PATH   only what has a path that begins like this: google, google/en-US/phone, apple/it, google/icon, google/banner,
                     apple/header, apple/search
  --scene NAME       only this scene, by name or number: ${SCENES.map(({ name }, i) => `${i + 1} ${name}`).join(', ')}
  --visible          show the window instead of hiding it`

/** Everything that the stores want. Google takes pictures of up to 8 MB and an icon of up to 1 MB; Apple does not name a limit. */
const MEGABYTE = 1_000_000
const PICTURES = [
  ...Object.entries(DEVICES).flatMap(([device, { store, scenes, points, density }]) => Object.entries(LANGUAGES).flatMap(([language, folders]) =>
    scenes.map((scene, i) => ({
      path: `${store}/${folders[store]}/${device}/${i + 1}-${scene}.png`, device, language, scene, size: points.map(length => length * density),
      most: store === 'google' ? 8 * MEGABYTE : Infinity,
    })))),
  { path: 'google/icon.png', size: [ICON.size, ICON.size], hasAlpha: true, most: MEGABYTE },
  ...Object.entries(WIDE).map(([path, { size }]) => ({ path, size, most: path.startsWith('google') ? 8 * MEGABYTE : Infinity })),
]

/** What a picture is, and what is wrong with it: what the store would not like, or that it is older than this run because its scene has failed now. */
function check({ path, file, size, hasAlpha = false, most }, began) {
  if (!existsSync(file)) return `${path}: MISSING`
  const bytes = readFileSync(file)
  const [width, height, kind] = [bytes.readUInt32BE(16), bytes.readUInt32BE(20), bytes[25]]
  const wrong = [
    (width !== size[0] || height !== size[1]) && `should be ${size.join(' x ')}`, (kind === 6) !== hasAlpha && `colours of kind ${kind}`,
    bytes.length > most && 'too many bytes', statSync(file).mtimeMs < began && 'left over from an earlier run',
  ].filter(Boolean)
  return `${path}: ${width} x ${height}, ${(bytes.length / MEGABYTE).toFixed(2)} MB${wrong.length ? `, WRONG: ${wrong.join(', ')}` : ''}`
}

async function main() {
  const { values: options } = parseArgs({
    options: {
      web: { type: 'string', default: join(ROOT, 'dist/e2e') }, server: { type: 'string', default: join(ROOT, 'target/release/thespade-server') },
      out: { type: 'string', default: join(ROOT, 'dist/store') }, only: { type: 'string' }, scene: { type: 'string' },
      visible: { type: 'boolean', default: false }, help: { type: 'boolean', default: false },
    },
  })
  if (options.help) return console.log(USAGE)
  const chosen = options.scene && SCENES.find(({ name }, i) => [name, String(i + 1)].includes(options.scene))
  if (options.scene && !chosen) throw new Error(`no scene ${options.scene}. There are ${SCENES.map(({ name }) => name).join(', ')}`)
  const beginnings = options.only?.split(',') ?? ['']
  const wanted = PICTURES.filter(({ path, scene }) => beginnings.some(one => path.startsWith(one)) && (!chosen || scene === chosen.name))
  if (!wanted.length) throw new Error(`nothing begins with ${options.only}. There are, for example, google/it-IT/phone, apple/en-US/ipad and google/icon`)
  if (!options.visible) hide()

  const began = Date.now()
  const say = text => console.log(`${((Date.now() - began) / 1000).toFixed(0).padStart(5)} s  ${text}`)
  const out = resolve(options.out)
  for (const picture of PICTURES) Object.assign(picture, { file: join(out, picture.path) })
  const game = await openGame({ web: resolve(options.web), program: resolve(options.server), parent: out })
  try {
    /** A lord may stand somewhere else for once, or a swing be too short: then once more from the beginning. */
    const make = async (name, how) => {
      for (let tries = 1; ; tries++) {
        try {
          await how()
          return say(`${name} is done`)
        } catch (error) {
          say(`${name}, try ${tries}: ${error.message}`)
          if (tries === 3) return
        }
      }
    }
    for (const scene of SCENES) {
      const pictures = wanted.filter(picture => picture.scene === scene.name)
      for (const [language, of] of Map.groupBy(pictures, picture => picture.language)) {
        await make(`${scene.name} ${language}`, () => shoot(game, scene, language, of))
      }
    }
    const find = path => wanted.find(picture => picture.path === path)
    for (const [path, wide] of Object.entries(WIDE)) if (find(path)) await make(path, () => drawWide(game, find(path).file, wide))
    if (find('google/icon.png')) await make('icon', () => drawIcon(game.page, find('google/icon.png').file))
    const sheetOf = ({ path }) => path.split('/').slice(0, 2).join('-')
    for (const name of new Set(wanted.filter(({ scene }) => scene).map(sheetOf))) {
      await drawSheet(game.page, join(out, 'sheets', `${name}.jpg`), PICTURES.filter(picture => sheetOf(picture) === name && existsSync(picture.file)))
    }
  } finally {
    await game.close()
  }
  const report = wanted.map(picture => check(picture, began))
  console.log(report.join('\n'))
  if (game.driver.errors.length) console.log(`the game reported: ${[...new Set(game.driver.errors)].join('\n')}`)
  const bad = report.filter(line => /MISSING|WRONG/.test(line))
  say(`${wanted.length - bad.length} of ${wanted.length} pictures in ${relative(process.cwd(), out) || out}`)
  if (bad.length) process.exitCode = 1
}

await main()
