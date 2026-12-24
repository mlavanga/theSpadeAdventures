// What clothes and gear are made of. Every function here makes a painter for `canvas.mjs`; the painters expect a place { x, y } in
// metres and may use its shares { u, v }, the size { w, h } of the piece and its distance { e } from the nearest edge.
import { crumple, FLAT, noiseAround } from './folds.mjs'
import { bump, clamp, clouds, lerp, mix, noise, ramp } from './maths.mjs'

export const hex = text => [0, 2, 4].map(i => parseInt(text.slice(i, i + 2), 16) / 255)
const dim = (c, share) => c.map(x => x * share)
const edgeOf = ({ x, y, w, h, e }) => e ?? Math.min(x, y, w - x, h - y)
/** Where the stains of cloth are looked up. A piece that is sewn to a ring (`isRound`) is rolled up, so its colours meet at the seam. */
const rolled = ({ x, y, z = 0, u, w, isRound }) => {
  if (!isRound) return { x, y, z }
  const [turn, radius] = [2 * Math.PI * u, w / (2 * Math.PI)]
  return { x: radius * Math.sin(turn), y, z: radius * Math.cos(turn) }
}

/**
 * Threads across each other, about -1 to 1. A pixel is 1.5 to 2 mm wide, so single threads of a real cloth cannot be shown: these are
 * the thicker ones that make linen look uneven, 3 mm wide and 3 to 5 cm long.
 */
function threads({ x, y, z = 0 }, seed) {
  const s = x + z
  return noise(330 * s + seed, 24 * y, 3) + noise(26 * s, 330 * y + seed, 7) - 1
}

/** Woven cloth in folds (`drape`, see folds.mjs), pale where it is rubbed. `mud(place)` says from 0 to 1 how dirty it is. */
export function linen(color, { weave = 1, wrinkle = 1, worn = 0.5, seed = 0, dark = 0.42, drape = () => FLAT, mud = () => 0 } = {}) {
  const base = hex(color)
  // Faded cloth is lighter and has less colour.
  const faded = dim(mix(base, [0.74, 0.7, 0.6], 0.3), 1.12)
  return place => {
    const { e } = place
    const spot = rolled(place)
    const large = clouds(7 * spot.x + seed, 7 * spot.y, 7 * spot.z, 4)
    const thread = threads(place, seed)
    const dent = crumple(spot, seed)
    const fold = drape(place)
    const back = ramp(0.0022, 0.006, fold.h)
    const edge = e === undefined ? 0 : bump(0.004, 0.006, e)
    const rubbed = clamp(0.4 * ramp(0.5, 0.75, large) + 0.45 * back + 0.5 * edge) * worn
    let c = dim(base, 0.82 + 0.24 * (large - 0.5) + 0.1 * weave * thread + 0.16 * wrinkle * (dent - 0.3))
    c = mix(c, faded, rubbed)
    c = soiled(dim(c, lerp(dark, 1, fold.o)), spot, mud(place))
    return {
      c, h: fold.h + 0.0016 * wrinkle * dent + 0.00028 * weave * thread + 0.0012 * edge,
      r: 0.93 - 0.08 * rubbed - 0.05 * weave * Math.abs(thread), a: 0.55 + 0.45 * fold.o,
    }
  }
}

const EARTH = hex('4a3a28')
/** Earth from the forest floor: dry splashes, thicker where `share` is larger. */
function soiled(c, { x, y, z = 0 }, share) {
  if (share <= 0) return c
  const splash = ramp(0.62 - 0.45 * share, 0.8 - 0.3 * share, clouds(24 * x + 3, 24 * y, 24 * z, 4))
  return mix(c, dim(EARTH, 0.75 + 0.5 * noise(120 * x, 120 * y, 120 * z)), clamp(0.75 * splash * share + 0.3 * share))
}
/** The same over any other paint. */
export const muddy = (paint, mud) => place => {
  const below = paint(place)
  const share = mud(place)
  return share <= 0 ? below : { ...below, c: soiled(below.c, place, share), r: lerp(below.r, 0.95, 0.6 * share) }
}

/** Leather with grain, darker in the creases and lighter where it is worn. `stitch` sews along the edges, `drape` lays it in folds. */
export function leather(color, { stitch = 0, worn = 0.6, seed = 0, gloss = 0.62, thread = 'b59a6a', grain = 1, drape = () => FLAT } = {}) {
  const base = hex(color)
  const yarn = hex(thread)
  return place => {
    const { x, y, z = 0 } = place
    const large = clouds(9 * x + seed, 9 * y, 9 * z, 4)
    const fine = clouds(130 * x + seed, 130 * y, 130 * z, 2)
    // Fine cracks that cross each other, as old leather has them.
    const crack = ramp(0.13, 0.02, Math.abs(noise(85 * x + seed, 85 * y, 85 * z) - 0.5)) * ramp(0.35, 0.65, large)
    const fold = drape(place)
    const back = ramp(0.0018, 0.005, fold.h)
    const e = edgeOf(place)
    const rub = worn * Math.max(ramp(0.012, 0.001, e) * 0.9, ramp(0.6, 0.85, large) * 0.6, 0.7 * back)
    let c = dim(base, 0.7 + 0.42 * large + 0.22 * (fine - 0.5) - 0.22 * grain * crack)
    c = mix(c, mix(base, [0.8, 0.68, 0.5], 0.5), rub * 0.7)
    c = dim(c, lerp(0.4, 1, fold.o))
    let h = fold.h + 0.0007 * grain * fine + 0.0025 * large - 0.0006 * grain * crack
    if (stitch) {
      const run = (x + y + z) / 0.011
      const isThread = Math.abs(e - stitch) < 0.0016 && run - Math.floor(run) < 0.62
      const groove = bump(stitch, 0.005, e)
      h -= 0.0009 * groove
      c = dim(c, 1 - 0.3 * groove)
      if (isThread) {
        c = yarn
        h += 0.0014
      }
    }
    // Rubbed leather shines, dry leather does not.
    return { c, h, r: gloss + 0.2 * (1 - large) + 0.05 * fine - 0.12 * back * worn, a: (0.8 + 0.2 * large) * (0.6 + 0.4 * fold.o) }
  }
}

/** Hammered metal, dark and dull in the hollows. */
export function metal(color, { rough = 0.38, patina = '2c2a26', dents = 1, seed = 0, rust = 0.4 } = {}) {
  const base = hex(color)
  const old = hex(patina)
  return place => {
    const { x, y, z = 0 } = place
    const large = clouds(22 * x + seed, 22 * y, 22 * z, 4)
    const blows = noise(70 * x + seed, 70 * y, 70 * z)
    const scratch = ramp(0.82, 0.95, noise(400 * x + 60 * y + seed, 30 * y, 90 * z))
    const e = edgeOf(place)
    const bright = ramp(0.007, 0.0005, e)
    const dull = clamp(rust * ramp(0.42, 0.7, large) * (1 - bright))
    const c = mix(mix(dim(base, 0.82 + 0.3 * blows), old, dull * 0.8), dim(base, 1.25), Math.max(bright * 0.6, scratch * 0.4))
    return { c, h: 0.0011 * dents * blows + 0.0004 * large, r: clamp(rough + 0.35 * dull - 0.12 * bright, 0.12), m: 1 - 0.55 * dull, a: 1 - 0.3 * dull }
  }
}

/** Wood with its grain along `y`. */
export function wood(color, { seed = 0, knots = 1, gloss = 0.7 } = {}) {
  const base = hex(color)
  return ({ x, y }) => {
    const bend = 0.012 * knots * noise(9 * y + seed, 30 * x)
    const grain = clouds(260 * (x + bend) + seed, 9 * y, 0, 3)
    const large = clouds(12 * x + seed, 5 * y, 3, 3)
    return { c: dim(base, 0.55 + 0.6 * grain + 0.25 * (large - 0.5)), h: 0.0012 * grain, r: gloss + 0.15 * grain, a: 0.75 + 0.25 * grain }
  }
}

/** Bark in plates, for the guardian of the forest. */
export function bark(color, { seed = 0, moss = '5a6b34', green = 0.5 } = {}) {
  const base = hex(color)
  const grown = hex(moss)
  return ({ x, y }) => {
    const rift = Math.abs(noise(46 * x + 2 * noise(14 * y, seed), 9 * y + seed) - 0.5) * 2
    const fine = clouds(120 * x, 60 * y + seed, 0, 3)
    const deep = ramp(0.28, 0.02, rift)
    const moist = green * ramp(0.52, 0.72, clouds(11 * x + seed, 11 * y, 5, 3))
    const c = mix(mix(dim(base, 0.7 + 0.6 * fine), dim(base, 0.3), deep), dim(grown, 0.7 + 0.6 * fine), moist * (1 - deep))
    return { c, h: 0.004 * (1 - deep) + 0.0012 * fine, r: 0.92, a: 1 - 0.55 * deep }
  }
}

/**
 * Fur in locks that lie over each other in three layers, dark at the root, pale and ragged at the tip. `on(place)` says how many
 * metres `down` from the first root a place lies, which share of a `turn` around, and how long that turn is `round(down)`.
 */
export function fur(color, { tip = 'b9a078', seed = 0, length = 0.05, wide = 0.55 * length, on = ({ x, y, w }) => ({ down: y, turn: x / w, round: () => w }) } = {}) {
  const base = hex(color)
  const light = hex(tip)
  const step = length / 3
  return place => {
    const { down, turn, round } = on(place)
    const last = Math.floor(down / step)
    for (const row of [last - 2, last - 1, last]) {
      const share = (down - row * step) / length
      const count = Math.max(5, Math.round(round(row * step) / wide))
      const sway = 0.9 * (noiseAround(2 * Math.PI * turn, 2.1 * count / (2 * Math.PI), 7.7 * row + seed, 26 * down) - 0.5) * share
      const t = turn * count + 7.3 * noise(3.7 * row + seed, 1.3) + sway
      const number = (Math.floor(t) % count + count) % count
      const side = 2 * (t - Math.floor(t)) - 1
      const own = noise(5.13 * number + seed, 2.9 * row)
      const long = 0.6 + 0.4 * own
      const hair = noise(4.2 * side * (1.25 - 0.5 * share) + 11 * number, 2.3 * share + 3 * row, seed)
      if (row < last && share > long * (1 - 0.7 * Math.abs(side) ** 1.5) * (0.7 + 0.5 * hair)) continue
      const lit = ramp(0.12, 0.95, share / long)
      const round_ = 1 - 0.3 * side * side
      const c = mix(dim(base, 0.35 + 0.7 * hair), dim(light, 0.5 + 0.6 * hair), 0.85 * lit)
      return { c: dim(c, round_ * (0.82 + 0.36 * own)), h: 0.005 * lit * round_ + 0.0018 * hair, r: 0.95, a: 0.4 + 0.6 * ramp(0, 0.5, share) }
    }
  }
}

/** Twisted rope that runs along `y`. */
export function rope(color, { twist = 0.02, seed = 0 } = {}) {
  const base = hex(color)
  return ({ x, y }) => {
    const turn = (x * 1.2 + y) / twist
    const strand = Math.abs(2 * (turn - Math.floor(turn)) - 1)
    const fine = noise(500 * x + seed, 160 * y)
    return { c: dim(base, 0.45 + 0.5 * strand + 0.25 * fine), h: 0.0025 * strand, r: 0.9, a: 0.5 + 0.5 * strand }
  }
}

/** Braided hair that hangs along `y`: strands fall over each other from both sides and meet in the middle. */
export function plait(color, { step = 0.021, seed = 0 } = {}) {
  const base = hex(color)
  return ({ x, y, w }) => {
    const across = Math.abs((2 * x / w) % 1 - 0.5) * 2
    const place = y / step + 0.8 * across
    const along = place - Math.floor(place)
    const height = Math.sqrt(Math.max(0, 1 - (2 * along - 1) ** 2))
    const hair = noise(26 * along + seed, 5 * across + 3 * Math.floor(place))
    return { c: dim(base, 0.3 + 0.75 * height + 0.45 * (hair - 0.35)), h: 0.003 * height + 0.0004 * hair, r: 0.78, a: 0.35 + 0.65 * height }
  }
}

/** A feather with its quill along `y`; the tip is at the end. */
export function feather(color, tip, { bars = 0, bar = '2b211a' } = {}) {
  const [base, end, dark] = [color, tip, bar].map(hex)
  return ({ u, v, x, y }) => {
    const side = Math.abs(2 * u - 1)
    const barb = noise(520 * (y + 0.6 * side * 0.02) + 900 * x, 40 * side)
    let c = mix(base, end, ramp(0.55, 0.85, v))
    if (bars) c = mix(c, dark, ramp(0.55, 0.75, Math.sin(2 * Math.PI * bars * v + 1.4 * side)) * 0.8)
    const quill = ramp(0.14, 0.04, side)
    return { c: mix(dim(c, 0.72 + 0.45 * barb), [0.8, 0.75, 0.62], quill * 0.7), h: 0.0008 * barb + 0.0015 * quill, r: 0.75, a: 0.85 + 0.15 * barb }
  }
}

/** Dark volcanic glass, struck into shape. */
export function glass(color, { glow, seed = 0 } = {}) {
  const base = hex(color)
  const light = glow && hex(glow)
  return place => {
    const { x, y } = place
    const flake = noise(55 * x + seed, 38 * y)
    const fine = noise(150 * x, 120 * y + seed)
    const e = edgeOf(place)
    const thin = ramp(0.009, 0.0, e)
    const c = mix(dim(base, 0.6 + 0.8 * flake), [0.62, 0.6, 0.62], thin * 0.55)
    return { c, h: 0.0028 * flake + 0.0006 * fine, r: 0.16 + 0.12 * flake, m: 0.1, g: light && dim(light, 0.4 + 0.6 * flake) }
  }
}

/** Something that shines by itself. */
export const light = (color, strength = 1) => {
  const base = hex(color)
  return ({ x, y }) => ({ c: base, r: 0.35, g: dim(base, strength * (0.7 + 0.3 * noise(40 * x, 40 * y))) })
}

/** Lays a pattern over another painter. `where(place)` says from 0 to 1 how much of it. */
export function over(ground, top, where) {
  return place => {
    const share = clamp(where(place))
    const below = ground(place)
    if (share === 0) return below
    const above = typeof top === 'function' ? top(place) : { ...below, c: dim(mix(hex(top), below.c, 0.2), 0.72 + 0.4 * noise(260 * place.x, 260 * place.y, 260 * (place.z ?? 0))) }
    const [a, b] = [{ h: 0, r: 0.8, m: 0, a: 1, ...below }, { h: 0, r: 0.8, m: 0, a: 1, ...above }]
    const one = key => lerp(a[key], b[key], share)
    const g = a.g || b.g ? mix(a.g ?? [0, 0, 0], b.g ?? [0, 0, 0], share) : undefined
    return { c: mix(a.c, b.c, share), h: one('h'), r: one('r'), m: one('m'), a: one('a'), g }
  }
}

// Patterns: from 0 to 1, `along` and `across` in metres, `across` counted from the middle of the band.
export const stripe = (across, half) => ramp(half + 0.0012, half - 0.0012, Math.abs(across))
export const zigzag = (along, across, { step = 0.03, high = 0.012, thick = 0.004 } = {}) => {
  const t = along / step - Math.floor(along / step)
  return stripe(across - high * (Math.abs(2 * t - 1) * 2 - 1), thick)
}
export const waves = (along, across, { step = 0.05, high = 0.008, thick = 0.003 } = {}) =>
  stripe(across - high * Math.sin(2 * Math.PI * along / step), thick)
export const diamonds = (along, across, { step = 0.03, high = 0.011 } = {}) => {
  const t = along / step - Math.floor(along / step)
  return ramp(1.08, 0.92, Math.abs(across) / high + Math.abs(2 * t - 1))
}
export const dots = (along, across, { step = 0.03, size = 0.004 } = {}) => {
  const t = (along / step - Math.floor(along / step) - 0.5) * step
  return ramp(size + 0.001, size - 0.001, Math.sqrt(t * t + across * across))
}
