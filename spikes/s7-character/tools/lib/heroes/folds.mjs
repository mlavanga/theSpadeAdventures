// Folds of cloth. Every function here makes a function from a place to { h, o }: the height in metres and how open it is there, from 0
// in the depth of a valley to 1 on a back. `linen` and `leather` of stuff.mjs take it as `drape`. Folds always have a cause and run
// away from it: a belt gathers, a bent knee crushes, an armpit pulls.
//
// What goes around a leg, an arm, the trunk or the neck has to close: a turn jumps from 180 to -180 degrees somewhere, and whatever is
// counted or made uneven along it breaks off there (tests/seams.test.mjs). So the turn itself is never given to `noise`, only its place
// on a `ring`; folds that are counted around something are a whole number, `round`; and no number depends on x > 0 or z > 0 where the
// cloth goes on.
import { bump, clamp, clouds, lerp, noise, ramp } from './maths.mjs'

export const FLAT = Object.freeze({ h: 0, o: 1 })

const TURN = 2 * Math.PI
/** A turn in radians as a place on a circle. A step along it is `rate` times as long as the turn, and it ends where it began. */
const ring = (turn, rate) => [rate * Math.cos(turn), rate * Math.sin(turn)]
/** `noise(rate * turn + seed, y)` that is the same again after a full turn. `other` gives another one, for the other leg or arm. */
export const noiseAround = (turn, rate, seed = 0, y = 0, other = 0) => {
  const [a, b] = ring(turn, rate)
  return noise(a + seed, y + other, b)
}

/**
 * A row of folds with round backs and narrow valleys. `across(place)` counts them, `strength(place)` goes from 0, smooth, to 1.
 * `along(place)` in metres, one number or two, lets each of them begin and end somewhere else: two for folds that run around something, a
 * place on its `ring`. If the row itself goes around something, `round` says after how many folds it is back at the first one. No fold
 * is as deep or as straight as the next one.
 */
export function folds(across, strength, { deep = 0.006, seed = 0, along = () => 0, sharp = 0.8, uneven = 0.6, round = 0 } = {}) {
  const counted = number => round ? (number % round + round) % round : number
  return place => {
    const share = strength(place)
    if (share < 0.01) return FLAT
    const way = along(place)
    const [a, b] = typeof way === 'number' ? [way, 0] : way
    const count = across(place)
    const [c, d] = round ? ring(TURN * count / round, 0.45 * round / TURN) : [0.45 * count, 0]
    const t = count + 0.8 * (noise(c + seed, 6 * a, d + 6 * b + seed) - 0.5)
    const whole = Math.floor(t)
    const number = counted(whole)
    const own = 1 - uneven * noise(7.31 * number + seed, 5 * a + 3.1 * number, 5 * b)
    // They lean to one side.
    const inside = (t - whole) ** (0.75 + 0.6 * noise(3.7 * number + seed, 9.1))
    const crest = Math.sin(Math.PI * inside) ** sharp
    // A valley belongs to the folds on both sides of it, so it is counted by itself.
    const valley = inside < 0.5 ? number : counted(whole + 1)
    const dark = 1 - 0.55 * noise(5.3 * valley + seed, 4 * a + 1.7 * valley, 4 * b)
    return { h: deep * share * own * crest, o: 1 - share * dark * (1 - crest) ** 1.6 }
  }
}

/** Folds of several causes in one piece of cloth. */
export const together = (...causes) => place => {
  let sum = FLAT
  for (const cause of causes) {
    const own = cause(place)
    if (own !== FLAT) sum = { h: sum.h + own.h, o: sum.o * own.o }
  }
  return sum
}

// The next three are for painted rectangles. Most of them are sewn to a ring, so the left edge meets the right one.
/** Noise with so many bumps over the width of the rectangle. */
const noiseOver = (u, bumps, seed, y) => noiseAround(TURN * u, bumps / TURN, seed, y)
const ringOver = (u, metres) => ring(TURN * u, metres / TURN)

/** Cloth that falls from its upper edge: `count` wide folds at the hem, narrow ones where it is sewn on. */
export function hanging({ count, deep = 0.008, seed = 0, gather = 0.6 }) {
  const narrow = Math.round(2.7 * count)
  return together(
    folds(({ u, v }) => count * u + 0.9 * (noiseOver(u, 6, seed, 1.6 * v) - 0.5), ({ v }) => 0.15 + 0.85 * ramp(0.05, 0.9, v), { deep, seed, along: ({ v, h }) => 0.4 * v * h, round: count }),
    folds(({ u, v }) => narrow * u + 0.5 * noiseOver(u, 20, 0, 3 * v + seed), ({ v }) => gather * ramp(0.42, 0, v), { deep: 0.45 * deep, seed: seed + 5, along: ({ y }) => y, round: narrow }),
  )
}

/** Cloth that lies around the neck: folds that run around it and hang down a little. `row` is their distance in metres. */
export const slung = ({ row = 0.024, deep = 0.006, seed = 0, strength = () => 1 }) =>
  folds(({ u, y }) => y / row + 1.6 * noiseOver(u, 7, seed, 0.3) + 0.5 * noiseOver(u, 23, 0, seed), strength, { deep, seed, along: ({ u, w }) => ringOver(u, 0.5 * w), uneven: 0.75 })

/** Leather that creases across a limb: `places` are shares of its height, from the top. */
export const creases = (places, { deep = 0.004, seed = 0, wide = 0.12, row = 0.017 } = {}) =>
  folds(({ u, y }) => y / row + 1.5 * noiseOver(u, 5, seed, 0.7) + 0.6 * noiseOver(u, 13, 0, seed), ({ v }) => clamp(places.reduce((sum, at) => sum + bump(at, wide, v), 0)), { deep, seed, along: ({ u, w }) => ringOver(u, w), uneven: 0.8 })

/** The turn around a line that is upright at `x`, `z`: 0 in front, and it jumps behind. */
const around = ({ x, z }, [cx, cz]) => Math.atan2(x - cx, z - cz)

/** Something that differs left and right, in front and behind, for folds that begin at the same number on all four sides. */
const apart = ({ x, z }) => 3 * x + 2.5 * z

/**
 * A garment on the trunk of the body: gathered by the belt at `waist`, crushed in the small of the back and pulled by the armpits.
 * `loose` makes all of it deeper.
 */
export function trunk(tools, { waist, loose = 1, seed = 0 }) {
  const middle = [0, tools.at('spine_02')[2]]
  const pit = [Math.abs(tools.at('upperarm_l')[0]) - 0.01, tools.at('upperarm_l')[1] - 0.07]
  const turn = place => around(place, middle)
  // From the armpit folds run down and towards the middle, more of them behind than over the breast.
  const pull = ({ x, y }) => Math.hypot(Math.abs(x) - pit[0], y - pit[1])
  const slope = ({ x, y }) => Math.atan2(pit[1] - y, pit[0] - Math.abs(x))
  const front = ({ z }) => ramp(-0.03, 0.03, z)
  const gathered = 27
  return together(
    folds(place => turn(place) * gathered / TURN + 0.8 * noiseAround(turn(place), 2.5, seed, 7 * place.y), ({ y }) => ramp(waist + 0.2, waist + 0.035, y), { deep: 0.007 * loose, seed, along: ({ y }) => y, round: gathered }),
    folds(({ x, y }) => (y + 1.3 * Math.abs(x) ** 1.5) / 0.05 + 1.2 * noise(9 * x + seed, 2), ({ x, y, z }) => 0.6 * bump(waist + 0.12, 0.09, y) * ramp(0.01, -0.05, z) * ramp(0.02, 0.08, Math.abs(x)), { deep: 0.006 * loose, seed: seed + 2, along: ({ x }) => 3 * x, uneven: 0.85 }),
    folds(place => slope(place) / 0.36 + 0.5 * noise(12 * pull(place), seed),
      place => ramp(0.03, 0.06, pull(place)) * ramp(lerp(0.19, 0.11, front(place)), 0.05, pull(place)) * bump(0.55, 0.85, slope(place)) * lerp(0.85, 0.55, front(place)), { deep: 0.006 * loose, seed: seed + 4, along: place => [pull(place), apart(place)], uneven: 0.8 }),
  )
}

/** Trousers: pulled at the crotch, crushed behind the knees and above the boots, with long folds down the thighs. */
export function trousersFolds(tools, { bottom, loose = 1, seed = 0 }) {
  const [hip, knee, ankle] = ['thigh_l', 'calf_l', 'foot_l'].map(tools.at)
  const crotch = hip[1] - 0.085
  const leg = y => {
    const [above, below, share] = y > knee[1] ? [hip, knee, (hip[1] - y) / (hip[1] - knee[1])] : [knee, ankle, (knee[1] - y) / (knee[1] - ankle[1])]
    return [lerp(above[0], below[0], clamp(share)), lerp(above[2], below[2], clamp(share))]
  }
  // Both legs are the same but for the number of their folds, and 0 is in front.
  const turn = place => around({ x: Math.abs(place.x), z: place.z }, leg(place.y))
  const side = ({ x }) => (x > 0 ? 50 : 0)
  const behind = place => 0.5 - 0.5 * Math.cos(turn(place))
  const pull = ({ x, y }) => Math.hypot(0.9 * x, y - crotch)
  const long = 9
  return together(
    folds(place => Math.atan2(place.y - crotch, Math.abs(place.x) + 0.012) / 0.36, place => 0.8 * ramp(0.01, 0.045, pull(place)) * ramp(0.18, 0.05, pull(place)), { deep: 0.007 * loose, seed, along: place => [pull(place), apart(place)], uneven: 0.75 }),
    // Behind the knee a few deep folds that run together on both sides of the leg. In front the cloth spans the kneecap.
    folds(place => (place.y - knee[1]) / (0.02 + 0.021 * behind(place)) + 0.7 * noiseAround(turn(place), 1.3, seed, 0, side(place)) + side(place), place => bump(knee[1], 0.095, place.y) * lerp(0.3 * ramp(0.03, 0.055, Math.abs(place.y - knee[1])), 1, ramp(0.35, 0.85, behind(place))), { deep: 0.008 * loose, seed: seed + 3, along: place => ring(turn(place), 0.12), uneven: 0.7 }),
    // Above the boots the cloth is too long: it lies in short folds that slant and break off.
    folds(place => (place.y + 0.04 * noiseAround(turn(place), 1.3, seed, 0, side(place)) + 0.012 * Math.sin(2 * turn(place) + seed)) / 0.037 + side(place), ({ y }) => ramp(bottom + 0.12, bottom + 0.045, y), { deep: 0.008 * loose, seed: seed + 6, along: place => ring(turn(place), 0.3), uneven: 0.85 }),
    // They end below the crotch: above it both legs are one piece of cloth, and here the numbers of the left one are not those of the right one.
    folds(place => turn(place) * long / TURN + 5.5 * place.y + side(place), ({ y }) => 0.6 * bump(lerp(knee[1], crotch, 0.6), 0.17, y) * ramp(crotch, crotch - 0.05, y), { deep: 0.007 * loose, seed: seed + 8, along: ({ y }) => y, uneven: 0.75, round: long }),
  )
}

/** A wide sleeve that is pushed together between `from` and `to`, metres from the middle of the body. */
export function sleeveFolds(tools, { from, to, loose = 1, seed = 0 }) {
  const [, y0, z0] = tools.at('upperarm_l')
  const turn = ({ y, z }) => Math.atan2(z - z0, y - y0)
  const far = ({ x }) => Math.abs(x)
  const side = ({ x }) => (x > 0 ? 50 : 0)
  const long = 8
  return together(
    folds(place => (far(place) + 0.045 * noiseAround(turn(place), 1.2, seed, 0, side(place)) + 0.012 * Math.sin(2 * turn(place) + 1)) / 0.036 + side(place), place => ramp(from, from + 0.06, far(place)) * lerp(0.5, 1, ramp(from, to, far(place))), { deep: 0.009 * loose, seed, along: place => ring(turn(place), 0.28), uneven: 0.8 }),
    folds(place => turn(place) * long / TURN + 10 * far(place) + side(place), place => 0.6 * bump(lerp(from, to, 0.35), 0.1, far(place)), { deep: 0.007 * loose, seed: seed + 3, along: far, uneven: 0.7, round: long }),
  )
}

/** A hood that is drawn up: pushed together at the neck, sagging behind the head, smooth over the crown. */
export function hooded(tools, { seed = 0, deep = 0.009 } = {}) {
  const [, y0, z0] = tools.at('Head')
  const neck = y0 - 0.075
  // 0 behind the head, and the same on both sides of it. It jumps in front, where the hood is open.
  const turn = ({ p: [x, , z] }) => Math.atan2(x, z0 - z)
  return together(
    folds(place => 3.1 * turn(place) + 0.9 * noise(2.2 * turn(place) + seed, 9 * place.p[1]), ({ p }) => ramp(neck + 0.2, neck + 0.03, p[1]), { deep, seed, along: ({ p }) => p[1], uneven: 0.7 }),
    folds(place => (place.p[1] + 0.035 * Math.cos(1.3 * turn(place)) - 0.022 * noise(2 * turn(place) + seed, 4)) / 0.047, place => 0.75 * bump(neck + 0.15, 0.11, place.p[1]) * ramp(2, 0.7, Math.abs(turn(place))), { deep: 0.9 * deep, seed: seed + 4, along: place => 0.12 * turn(place), uneven: 0.75 }),
  )
}

/** Small dents without a direction, from 0 to 1: cloth that was worn yesterday as well. */
export const crumple = ({ x, y, z = 0 }, seed = 0) => Math.abs(2 * clouds(10 * x + seed, 10 * y, 10 * z, 3) - 1)
