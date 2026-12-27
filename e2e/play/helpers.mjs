// What the player knows without looking at the game: directions, distances, the Italian words on the buttons. Pure functions, tested in
// e2e/tests/helpers.test.mjs. Places are [x, y, z] in metres, y points up.

export const minus = (a, b) => a.map((value, i) => value - b[i])
export const plus = (a, b) => a.map((value, i) => value + b[i])
export const times = (a, factor) => a.map(value => value * factor)

/** Distance on the map: height does not count. */
export const flatDistance = (a, b) => Math.hypot(a[0] - b[0], a[2] - b[2])

/** Direction from `a` to `b` on the map, as long as 1. No direction is no direction: [0, 0, 0]. */
export function heading(a, b) {
  const length = flatDistance(a, b)
  return length < 1e-6 ? [0, 0, 0] : [(b[0] - a[0]) / length, 0, (b[2] - a[2]) / length]
}

/** A direction on the map, turned to the left by an angle in degrees, seen from above. */
export function turned([x, , z], degrees) {
  const [sin, cos] = [Math.sin((degrees * Math.PI) / 180), Math.cos((degrees * Math.PI) / 180)]
  return [x * cos + z * sin, 0, z * cos - x * sin]
}

/** The direction of a way on the map as an angle in degrees, the one that `turned` counts in. */
export const angleOf = ([x, , z]) => (Math.atan2(x, z) * 180) / Math.PI

/** The shortest turn from one angle to another, from -180 to 180 degrees. */
export const turnBetween = (from, to) => ((((to - from + 180) % 360) + 360) % 360) - 180

export const along = (a, direction) => a[0] * direction[0] + a[1] * direction[1] + a[2] * direction[2]

/** The one that crates/save/src/document.rs writes: FNV-1a over the version, as four bytes, and the text of the content. */
export function checksum(version, content) {
  const bytes = [...[0, 8, 16, 24].map(shift => (version >>> shift) & 255), ...new TextEncoder().encode(content)]
  const sum = bytes.reduce((sum, byte) => BigInt.asUintN(64, (sum ^ BigInt(byte)) * 0x100000001b3n), 0xcbf29ce484222325n)
  return sum.toString(16).padStart(16, '0')
}

/** What many times between frames say, in milliseconds: how many, how fast, and how bad the bad ones are. */
export function summary(times) {
  const sorted = times.toSorted((a, b) => a - b)
  const share = part => Number((sorted[Math.round((sorted.length - 1) * part)] ?? NaN).toFixed(1))
  const seconds = times.reduce((sum, time) => sum + time, 0) / 1000
  return {
    seconds: Number(seconds.toFixed(1)), frames: times.length, rate: Number((times.length / seconds).toFixed(1)),
    p95: share(0.95), p99: share(0.99), longest: share(1),
  }
}

/**
 * The part of a run in which one frame took most of a kind of work, and how many milliseconds. Nothing if nobody can tell: only Chrome and its
 * relatives give the game a thread of its own.
 */
export function dearest(parts, kind) {
  const known = Object.entries(parts).map(([part, { work }]) => ({ part, ms: work?.[kind] })).filter(({ ms }) => Number.isFinite(ms))
  return known.sort((a, b) => b.ms - a.ms)[0]
}

/** Texts of the game by their names. Reads what the files need of the Fluent format: `name = text`, no selections, no `{ }`. */
export function readTexts(...files) {
  const entries = files.flatMap(file => [...file.matchAll(/^([a-z][\w-]*) = (.+)$/gm)])
  return Object.fromEntries(entries.map(([, name, text]) => [name, text.trim()]))
}

/**
 * Where the camera looks, as an angle, from the places on the canvas of points all around the hero. `marks` are `{ angle, x }`, with x
 * from 0 to 1 across the canvas, or null for those that are not in the picture. Null if there are not enough of them.
 */
export function viewAngle(marks) {
  const shown = marks.filter(({ x }) => x !== null).sort((a, b) => Math.abs(a.x - 0.5) - Math.abs(b.x - 0.5))
  if (!shown.length) return null
  const [first, second] = shown
  if (!second || Math.abs(second.x - first.x) < 1e-3) return first.angle
  // Between the two points next to the middle
  return first.angle + (turnBetween(first.angle, second.angle) * (0.5 - first.x)) / (second.x - first.x)
}

/**
 * The next vine for somebody who stands at `feet` on a platform: one that hangs within reach, is no ladder and was not used yet.
 * Behind it, as far as it is away, lies the next platform; the vine whose platform is nearest to `goal` wins.
 */
export function nextVine(vines, feet, goal, used) {
  const reachable = vines.filter(({ index, is_ladder, tip }) =>
    !is_ladder && !used.has(index) && flatDistance(tip, feet) < 14 && Math.abs(tip[1] - feet[1]) < 4)
  const beyond = ({ anchor }) => flatDistance(plus(anchor, minus(anchor, feet)), goal)
  return reachable.sort((a, b) => beyond(a) - beyond(b))[0] ?? null
}

/** On a platform, where the ground is far below. */
export const isHigh = ({ hero }) => hero.height > 5

/** The nearest enemy who is a matter for the hero: whoever is up in the trees goes on, whatever waits for him on the ground. */
export function nearestOnHisLevel(state) {
  const isFarBelow = ({ at }) => isHigh(state) && at[1] < state.hero.at[1] - 5
  return state.enemies.find(enemy => enemy.life[0] > 0 && !isFarBelow(enemy)) ?? null
}

/** The ladder whose foot is nearest to the hero. */
export function nearestLadder({ vines, hero }) {
  const ladders = vines.filter(({ is_ladder }) => is_ladder)
  if (!ladders.length) throw new Error('no ladder nearby')
  return ladders.sort((a, b) => flatDistance(a.tip, hero.at) - flatDistance(b.tip, hero.at))[0]
}

/** Whether this game was saved later than that one, which may not be there at all: it knows of more time that was played. */
export const isNewer = (saved, before) => Boolean(saved) && (!before || saved.seconds_played > before.seconds_played)

/** What a saved game has to keep besides the hero and his place. A program of an older version does not tell of everything here. */
const KEPT = [
  'level', 'experience', 'seeds_found', 'difficulty', 'enemies_defeated', 'errands', 'follows', 'sap', 'bosses_defeated', 'places_found',
]

/** What differs between the game that was saved and the game that goes on after a restart. Empty means that nothing is lost. */
export function lostBetween(saved, hero, game) {
  const lost = []
  const told = value => (value !== null && typeof value === 'object' ? JSON.stringify(value) : value)
  const same = (what, before, after) => told(before) !== told(after) && lost.push(`${what}: ${told(before)} became ${told(after)}`)
  same('hero', saved.hero, hero.id)
  for (const what of KEPT) if (what in saved) same(what, saved[what], game[what])
  if (saved.place) {
    const distance = Math.hypot(...minus(hero.at, saved.place))
    if (distance > 2) lost.push(`place: ${distance.toFixed(1)} m away from where the hero was`)
  }
  return lost
}

/** The task of a quest that is finished. */
export const DONE = 255

/** The open task of a quest by its name in assets/data/quests.ron, counted from 0, or `DONE`. Null if nobody has asked for it yet. */
export const taskOf = ({ game }, quest) => game?.errands?.find(({ name }) => name === quest)?.step ?? null

/** How many places the page of the map says are found, and how many there are. `label` is its text with the names of the two numbers. */
export function foundPlaces({ texts }, label) {
  const pattern = new RegExp(`^${label.replace(/\{[^}]*\}/g, '(\\d+)')}$`)
  const [, found, all] = texts.map(({ text }) => text.match(pattern)).find(Boolean) ?? []
  return found === undefined ? null : { found: Number(found), all: Number(all) }
}

/** The middle of a place of the forest by its name, from the text of assets/data/world.ron. Null if there is no such place. */
export function landmark(world, name) {
  const [, x, z] = world.match(new RegExp(`\\(name: "${name}", at: \\((-?[\\d.]+), (-?[\\d.]+)\\)`)) ?? []
  return x === undefined ? null : [Number(x), 0, Number(z)]
}

/**
 * Why the game cannot go on, or null. Usually it says so itself. What it cannot notice or tell, such as a lost graphics card or a program
 * that never arrived, the page around it keeps in `boot` (web/boot.js).
 */
export const failureOf = state => state?.failure ?? state?.boot?.failure ?? null

/** Whether nothing but one colour can be seen on a PNG: that packs into 0.004 bytes a pixel, while the emptiest page of the game needs 0.03. */
export const isOfOneColour = png => png.length < 0.01 * png.readUInt32BE(16) * png.readUInt32BE(20)

/** Errors in the log that say nothing about the game. */
const EXCUSED = [
  // The test hooks move the pointer of the desktop program, and Wayland does not allow it.
  'could not set cursor position',
  // The computer was too busy to feed the sound card in time.
  'rodio::stream: audio stream error',
]

/** So the browser reports that the server did not replace a newer saved game, as it should: a step provokes that. */
const REFUSED = 'status of 409 (Conflict)'

/**
 * What went wrong according to the log, each thing once: `faults` of the game, with which a run has not passed, and `remarks`, which are
 * only worth a look, such as the complaints of the browser itself. In Chrome the marks for the colours belong to the text: `%cERROR%c`.
 */
export function complaintsOf(messages) {
  const complaints = new Set(messages.map(message => message.replace(/^\S+Z\s+/, ''))
    .filter(message => /^error:|(?:\b|%c)ERROR\b/.test(message) && !message.includes(REFUSED)))
  const isRemark = message => message.startsWith('error:') || EXCUSED.some(text => message.includes(text))
  return { faults: [...complaints].filter(message => !isRemark(message)), remarks: [...complaints].filter(isRemark) }
}

/** The state in one line, for messages. */
export function brief(state) {
  if (!state) return 'the game gives no state'
  const { screen = 'no screen yet', phase, loading, hero, action, enemies = [], saving } = state
  const failure = failureOf(state)
  const parts = [phase ? `${screen}/${phase}` : screen]
  if (screen === 'Loading') parts.push(`${Math.round(loading * 100)} % loaded`)
  if (hero) {
    parts.push(`${hero.id} at ${hero.at.map(value => value.toFixed(1)).join(' ')}`, hero.way, `life ${Math.round(hero.life[0])}`)
    parts.push(`Enter: ${action}`)
  }
  if (enemies.length) parts.push(`${enemies.length} enemies, nearest ${enemies[0].kind} at ${enemies[0].distance.toFixed(1)} m`)
  if (saving && saving !== 'Idle') parts.push(`saving: ${saving}`)
  if (failure !== null) parts.push(`failure: ${failure}`)
  return parts.join(', ')
}
