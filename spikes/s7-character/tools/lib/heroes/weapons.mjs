// The eight weapons of plan 5.3. The grip lies in the origin, +Y points to the side of the thumb, where a blade is, and +Z along
// the arm, where a shot goes. Every weapon is a list of parts: { hand, mesh, wear } with `wear` for its place while the other one
// is in hand. A mesh may move single corners with another joint through `string`.
import { add, bump, clouds, lerp, mix, mul, noise, ramp, unit } from './maths.mjs'
import { curve, facing, set } from './gear.mjs'
import { facet, join } from './mesh.mjs'
import * as stuff from './stuff.mjs'

const { feather, glass, hex, leather, light, metal, over, rope, wood, zigzag } = stuff

/** A blade between two outlines: `spine(t)` and `edge(t)` give places in the plane of Y and Z, `thick` the middle. */
function blade(shop, spine, edge, { steps = 8, thick = 0.008, paint, w, h, back = 0 }) {
  const rings = Array.from({ length: steps + 1 }, (_, i) => {
    const t = i / steps
    const [a, b] = [spine(t), edge(t)]
    const x = thick * Math.min(1, 6 * (1 - t) + 0.05)
    const ridge = mix(a, b, 0.38)
    return [[back * x, ...a], [x, ...ridge], [0, ...b], [-x, ...ridge]]
  })
  return facet(shop.hull(rings, paint, { density: 1 }))
}

const wrapped = color => over(leather(color, { worn: 0.3 }), leather('1f1712', {}), ({ x, y }) => bump(0.5, 0.18, ((x * 0.7 + y) / 0.018) % 1))

function bow(shop) {
  const way = curve([[0, -0.66, 0.03], [0, -0.6, -0.045], [0, -0.4, -0.055], [0, -0.16, 0.0], [0, 0, 0.012], [0, 0.16, 0.0], [0, 0.4, -0.055], [0, 0.6, -0.045], [0, 0.66, 0.03]], 22)
  const limbs = shop.tube(way, t => lerp(0.0065, 0.0155, bump(0.5, 0.52, t)) + 0.004 * bump(0.5, 0.09, t), over(wood('4a2f1c', { gloss: 0.5 }), wrapped('7a4a26'), ({ v }) => ramp(0.42, 0.43, v) * ramp(0.58, 0.57, v)), { sides: 7, flat: 1.35 })
  const tips = [1, -1].flatMap(side => [0.2, 0.3, 0.4, 0.5].map((y, i) => {
    const shard = shop.lathe([[0.0001, 0], [0.011, 0.016], [0.007, 0.05], [0.0001, 0.085 - 0.008 * i]], glass('1a1a20', { seed: i }), { sides: 4, isHard: true })
    return set(shard, [0, side * y, 0.004 - 0.052 * ramp(0.16, 0.4, y)], facing([1, 0, 0], unit([0, side * 0.75, 1])), [0.6, 1, 1])
  }))
  const string = shop.tube([[0, -0.645, 0.012], [0, -0.3, -0.09], [0, 0, -0.17], [0, 0.3, -0.09], [0, 0.645, 0.012]].map(([x, y, z], i) => [x, y, [z, -0.075, -0.16, -0.075, z][i]]), 0.0022, stuff.linen('cdbb93', { wrinkle: 0 }), { sides: 4 })
  for (const corner of string.v) corner.string = Math.max(0, 1 - Math.abs(corner.p[1]) / 0.3) > 0.99
  const charm = [0.02, -0.02].map((x, i) => shop.feather({ at: [x, -0.2, 0.0], way: [x, -1, -0.1], out: [1, 0, 0.3], long: 0.11 - 0.02 * i, wide: 0.024 }, feather('c8782a', '2c1a12', { bars: 3 })))
  return join([limbs, ...tips, string, ...charm])
}

function arrow(shop) {
  const shaft = shop.tube([[0, 0, -0.02], [0, 0, 0.62]], 0.0038, wood('8a6a42'), { sides: 5 })
  const head = set(shop.lathe([[0.0001, -0.012], [0.012, 0.004], [0.0001, 0.055]], glass('22222a'), { sides: 4, isHard: true }), [0, 0, 0.62], facing([0, 1, 0], [0, 0, 1]), [0.45, 1, 1])
  const vanes = [0, 120, 240].map(angle => {
    const out = [Math.sin(angle * Math.PI / 180), Math.cos(angle * Math.PI / 180), 0]
    return shop.plate((u, v) => add([0, 0, 0.02 + 0.09 * u], mul(out, 0.004 + 0.02 * (1 - v) * ramp(0, 0.25, u) * (1 - 0.3 * u))), { across: 2, down: 1, thick: 0, paint: feather('d08a34', '7a3f18'), w: 0.09, h: 0.02 })
  })
  return join([shaft, head, ...vanes])
}

function twin(shop) {
  const grip = shop.tube([[0, -0.055, 0.004], [0, 0, 0], [0, 0.055, 0.002]], t => 0.0135 + 0.002 * Math.sin(Math.PI * t), wrapped('8a5a30'), { sides: 8, flat: 1.25 })
  const pommel = set(shop.lathe([[0.0001, -0.02], [0.017, -0.012], [0.019, 0], [0.012, 0.012]], metal('a8763c')), [0, -0.065, 0.004])
  const guard = set(shop.box([0.026, 0.014, 0.07], metal('a8763c', { seed: 3 }), { round: 0.4 }), [0, 0.06, 0.004])
  const spine = t => [0.06 + 0.42 * t, 0.026 * Math.sin(2.2 * t) - 0.022 - 0.004 * t + 0.062 * t * t]
  const edge = t => [0.06 + 0.42 * t + 0.02 * t * t, 0.018 + 0.036 * Math.sin(2.7 * t) + 0.055 * t * t * t]
  const steel = over(metal('b9bcc0', { rough: 0.26, rust: 0.2 }), glass('1d1b22', { seed: 5 }), ({ u, y }) => ramp(0.3, 0.42, Math.abs(((u + 0.62) % 1) - 0.5) * 2 + 0.05 * Math.sin(150 * y)))
  return join([grip, pommel, guard, blade(shop, spine, edge, { paint: steel, thick: 0.0062, w: 0.1, h: 0.44, steps: 9 })])
}

function hammer(shop) {
  const haft = shop.tube([[0, -0.52, 0], [0, 0, 0], [0, 0.62, 0]], t => 0.018 + 0.003 * noise(14 * t), over(wood('5a3c22'), wrapped('4a2c18'), ({ v }) => Math.max(ramp(0.3, 0.31, v) * ramp(0.56, 0.55, v), ramp(0.07, 0.06, v))), { sides: 8 })
  const cap = set(shop.lathe([[0.0001, -0.05], [0.028, -0.035], [0.03, 0.01], [0.02, 0.03]], metal('6d6a66', { rust: 0.7 }), { sides: 8 }), [0, -0.52, 0])
  const glow = ({ x, y, w, h }) => {
    const [a, b] = [x - w / 2, y - h / 2]
    const ring = Math.sqrt(a * a + b * b)
    return Math.max(bump(0.05, 0.007, ring), bump(0.0, 0.006, Math.abs(a) - Math.abs(b)) * ramp(0.05, 0.045, ring) * ramp(0.012, 0.018, ring))
  }
  const stone = place => {
    const { x, y } = place
    const large = clouds(16 * x, 16 * y, 1)
    const fine = clouds(110 * x, 110 * y, 2, 3)
    const crack = ramp(0.045, 0.0, Math.abs(noise(24 * x, 24 * y, 4) - 0.5))
    const c = mix(mul([0.36, 0.34, 0.31], 0.62 + 0.55 * large + 0.35 * (fine - 0.5)), [0.09, 0.085, 0.08], crack * 0.8)
    return { c, h: 0.004 * large + 0.0014 * fine - 0.002 * crack, r: 0.86, a: 1 - 0.4 * crack }
  }
  const rune = over(stone, light('ff9a3a', 1), glow)
  const block = shop.box([0.21, 0.2, 0.36], stone, { round: 0.3 })
  const faces = [1, -1].map(side => set(shop.box([0.19, 0.17, 0.02], rune, { round: 0.5 }), [side * 0.105, 0, 0], facing([side, 0, 0])))
  const rims = [0.15, -0.15].map(z => set(shop.box([0.236, 0.226, 0.045], metal('5d5a57', { rust: 0.75, seed: z * 20 }), { round: 0.25 }), [0, 0, z]))
  const band = set(shop.box([0.226, 0.075, 0.24], metal('8c6233', { rust: 0.55 }), { round: 0.2 }), [0, 0, 0])
  const head = set(join([block, ...faces, ...rims, band]), [0, 0.66, 0])
  return join([haft, cap, head])
}

function axe(shop) {
  const haft = shop.tube([[0, -0.42, 0], [0, 0, 0], [0, 0.58, 0]], t => 0.0165 + 0.002 * noise(14 * t), over(wood('4d3420'), wrapped('6a3a20'), ({ v }) => ramp(0.28, 0.29, v) * ramp(0.58, 0.57, v)), { sides: 8 })
  const cap = set(shop.lathe([[0.0001, -0.04], [0.024, -0.025], [0.024, 0.01], [0.017, 0.02]], metal('8c6233'), { sides: 8 }), [0, -0.42, 0])
  const spike = set(shop.lathe([[0.022, 0], [0.018, 0.03], [0.0001, 0.11]], metal('77777a'), { sides: 6 }), [0, 0.57, 0])
  const iron = over(metal('74757a', { rough: 0.34, rust: 0.55 }), metal('c9cbd0', { rough: 0.22, rust: 0.05 }), ({ v }) => ramp(0.74, 0.86, v))
  const carved = over(iron, '2a2422', ({ u, v, h, w }) => zigzag((u - 0.5) * w, (v - 0.6) * h, { step: 0.045, high: 0.009, thick: 0.0026 }) * ramp(0.1, 0.2, u) * ramp(0.9, 0.8, u))
  const wing = side => {
    const at = (u, v, x) => {
      const a = (u - 0.5) * 2
      const half = lerp(0.045, 0.17, v ** 1.4)
      const out = lerp(0.012, 0.2 - 0.055 * a * a, v)
      return [x, 0.47 + a * half, side * out]
    }
    const thick = v => 0.013 * (1 - v) ** 0.7 + 0.0008
    const faces = [1, -1].map(x => shop.plate((u, v) => at(x * side > 0 ? u : 1 - u, v, x * thick(v)), { across: 8, down: 4, thick: 0, paint: carved, w: 0.3, h: 0.2 }))
    return join(faces)
  }
  const socket = set(shop.box([0.044, 0.13, 0.055], metal('8c6233', { seed: 8 }), { round: 0.35 }), [0, 0.47, 0])
  return join([haft, cap, spike, wing(1), wing(-1), socket])
}

function staff(shop) {
  const twist = Array.from({ length: 21 }, (_, i) => {
    const t = i / 20
    const swing = 0.012 * Math.sin(9 * t) + 0.02 * ramp(0.75, 1, t)
    return [swing, -0.78 + 1.52 * t, 0.011 * Math.cos(7 * t) - 0.011]
  })
  const pole = shop.tube(twist, t => 0.0165 + 0.005 * noise(16 * t) + 0.006 * ramp(0.8, 1, t), over(wood('9a8360', { knots: 2 }), wrapped('2f5a66'), ({ v }) => ramp(0.44, 0.45, v) * ramp(0.6, 0.59, v)), { sides: 8 })
  const horn = side => {
    const path = curve([[0.02, 0.72, 0], [0.02, 0.8, side * 0.075], [0.01, 0.92, side * 0.105], [0, 1.02, side * 0.045]], 9)
    return shop.tube(path, t => 0.019 * (1 - t) ** 0.7 + 0.002, wood('a89270', { knots: 2, seed: side }), { sides: 6, up: [1, 0, 0] })
  }
  const orb = set(shop.lathe(Array.from({ length: 8 }, (_, i) => [Math.max(0.0001, 0.052 * Math.sin(Math.PI * i / 7)), -0.052 * Math.cos(Math.PI * i / 7)]), ({ x, y }) => ({ c: [0.42, 0.8, 0.86], r: 0.12, g: mul(hex('3fd0dd'), 0.4 + 0.75 * clouds(30 * x, 30 * y, 0, 3)) }), { sides: 12 }), [0.012, 0.885, 0])
  const ring = shop.tube(curve([[0.034, 0.7, 0.004], [0.004, 0.71, 0.034], [-0.012, 0.7, 0], [0.004, 0.69, -0.034], [0.034, 0.7, 0.004]], 10), 0.007, rope('d8c9a4'), { sides: 5 })
  const plumes = [[-0.03, 0.02], [0.0, -0.03], [0.03, 0.02]].map(([x, z], i) => shop.feather({ at: [0.01 + 0.4 * x, 0.69, z], way: [x * 4, -1, z * 4], out: [x, 0, 0.5], long: 0.17 - 0.02 * i, wide: 0.032 }, feather(['e8e4d8', '2f8f9d', 'e8e4d8'][i], ['2f8f9d', '16394a', '1c5a6e'][i])))
  const shells = [0, 1, 2].map(i => set(shop.lathe([[0.0001, -0.014], [0.012, 0], [0.0001, 0.016]], () => ({ c: [0.9, 0.84, 0.74], r: 0.35 }), { sides: 6 }), [0.03 * Math.cos(2.1 * i) + 0.01, 0.655 - 0.012 * i, 0.03 * Math.sin(2.1 * i)]))
  return join([pole, horn(1), horn(-1), orb, ring, ...plumes, ...shells])
}

function sickle(shop) {
  const haft = shop.tube(curve([[0, -0.38, -0.012], [0, -0.1, 0.004], [0, 0.2, -0.004], [0, 0.48, 0.016]], 12), t => 0.0145 + 0.003 * noise(12 * t), over(wood('8b7350', { seed: 4 }), wrapped('2b5562'), ({ v }) => ramp(0.32, 0.33, v) * ramp(0.62, 0.61, v)), { sides: 8 })
  const cap = set(shop.lathe([[0.0001, -0.035], [0.019, -0.02], [0.021, 0.008], [0.014, 0.02]], metal('b9bec6', { rust: 0.15 }), { sides: 8 }), [0, -0.38, -0.012])
  const arc = (radius, from, to, y, z) => t => {
    const angle = lerp(from, to, t) * Math.PI / 180
    return [y + radius * Math.sin(angle), z + radius * Math.cos(angle)]
  }
  const silver = over(metal('cfd6df', { rough: 0.24, rust: 0.12, patina: '3c5560' }), light('8fe6f2', 0.55), ({ u, y }) => bump(0.36, 0.05, Math.abs(((u + 0.62) % 1) - 0.5) * 2) * ramp(0.1, 0.5, noise(60 * y, 3)) * 0.7)
  const moon = blade(shop, arc(0.235, 160, -40, 0.43, 0.235), arc(0.275, 168, -58, 0.405, 0.205), { paint: silver, thick: 0.008, steps: 18, w: 0.12, h: 0.86 })
  const tie = shop.tube(curve([[0, 0.4, 0.0], [0.022, 0.42, 0.012], [0, 0.44, 0.03], [-0.022, 0.46, 0.012], [0, 0.48, -0.006], [0.02, 0.5, 0.014]], 14), 0.007, rope('d8c9a4'), { sides: 5 })
  const plume = shop.feather({ at: [0.012, 0.39, -0.01], way: [0.25, -1, -0.3], out: [1, 0, 0.2], long: 0.15, wide: 0.03 }, feather('2f8f9d', '16394a'))
  return join([haft, cap, moon, tie, plume])
}

/** Sits on the hand: the wrist lies about 9 cm behind the grip. */
function gauntlet(shop) {
  const brass = metal('b98a3e', { rough: 0.32, rust: 0.45, patina: '3d3a22' })
  const riveted = over(brass, metal('e0b566', { rust: 0 }), ({ x, y, w, h }) => ramp(0.0042, 0.003, Math.hypot(((x / 0.03) % 1 - 0.5) * 0.03, Math.min(y, h - y) - 0.009)))
  const cuff = set(shop.lathe([[0.041, 0], [0.043, 0.02], [0.047, 0.07], [0.056, 0.135], [0.06, 0.15], [0.054, 0.15]], riveted, { sides: 14 }), [0, 0.018, -0.075], facing([0, 1, 0], [0, 0, -1]), [0.95, 1, 1.05])
  const back = shop.plate((u, v) => {
    const a = (u - 0.5) * 2
    return [-0.047 + 0.02 * a * a + 0.004 * v, 0.004 + 0.044 * a, -0.075 + 0.105 * (1 - v)]
  }, { across: 5, down: 4, thick: 0.007, paint: riveted, w: 0.09, h: 0.1 })
  const knuckles = shop.tube([[-0.035, -0.038, 0.034], [-0.041, 0, 0.042], [-0.035, 0.04, 0.036]], 0.0125, metal('8f9296', { rust: 0.3 }), { sides: 7 })
  const coil = shop.tube(Array.from({ length: 41 }, (_, i) => {
    const t = i / 40
    const angle = 2 * Math.PI * 5 * t
    return [-0.066 + 0.017 * Math.cos(angle), 0.004 + 0.017 * Math.sin(angle), -0.17 + 0.105 * t]
  }), 0.0036, metal('c4703a', { rough: 0.25, rust: 0.1 }), { sides: 5 })
  const core = shop.tube([[-0.066, 0.004, -0.176], [-0.066, 0.004, -0.06]], 0.0085, light('6fd3ff', 1), { sides: 7 })
  const caps = [-0.18, -0.055].map(z => set(shop.lathe([[0.0001, -0.008], [0.021, -0.006], [0.021, 0.006], [0.0001, 0.008]], brass, { sides: 9 }), [-0.066, 0.004, z], facing([0, 1, 0], [0, 0, 1])))
  const points = [-0.026, 0.004, 0.034].map(y => set(shop.lathe([[0.007, 0], [0.005, 0.012], [0.0001, 0.03]], light('9fe4ff', 0.9), { sides: 5 }), [-0.044, y, 0.045], facing([0, 1, 0], unit([-0.5, 0, 1]))))
  return join([cuff, back, knuckles, coil, core, ...caps, ...points])
}

function crossbow(shop) {
  const stock = set(shop.box([0.042, 0.06, 0.56], over(wood('6a4526', { gloss: 0.5 }), metal('b98a3e'), ({ x, w }) => Math.max(bump(0.1, 0.02, x / w), bump(0.62, 0.02, x / w))), { round: 0.3 }), [0, 0.075, 0.1])
  const grip = shop.tube([[0, 0.06, 0.012], [0, 0, 0], [0, -0.055, -0.012]], t => 0.0165 - 0.002 * t, wrapped('7a4a26'), { sides: 8, flat: 1.25 })
  const butt = set(shop.box([0.036, 0.085, 0.16], wood('5c3a20', { gloss: 0.5, seed: 2 }), { round: 0.4 }), [0, 0.055, -0.235], facing([0, -0.12, 1]))
  const arms = shop.tube(curve([[-0.3, 0.09, 0.2], [-0.2, 0.092, 0.285], [0, 0.092, 0.335], [0.2, 0.092, 0.285], [0.3, 0.09, 0.2]], 14), t => 0.006 + 0.009 * bump(0.5, 0.55, t), metal('8a8d92', { rough: 0.3 }), { sides: 6, up: [0, 1, 0], flat: 1.6 })
  const string = shop.tube([[-0.295, 0.095, 0.2], [0, 0.112, 0.07], [0.295, 0.095, 0.2]], 0.0024, stuff.linen('cdbb93', { wrinkle: 0 }), { sides: 4, up: [0, 1, 0] })
  const drum = set(shop.lathe([[0.0001, -0.03], [0.046, -0.028], [0.046, -0.02], [0.036, -0.018], [0.036, 0.018], [0.046, 0.02], [0.046, 0.028], [0.0001, 0.03]], over(metal('b98a3e', { rust: 0.4 }), rope('b59a6a', { twist: 0.009 }), ({ v }) => ramp(0.36, 0.37, v) * ramp(0.64, 0.63, v)), { sides: 14 }), [0, 0.03, 0.17], facing([0, 0, 1], [1, 0, 0]))
  const bolt = shop.tube([[0, 0.113, 0.08], [0, 0.113, 0.4]], 0.0055, metal('5f6266'), { sides: 6 })
  const hooks = [0, 120, 240].map(angle => {
    const out = [Math.sin(angle * Math.PI / 180), Math.cos(angle * Math.PI / 180), 0]
    const at = (r, z) => add([0, 0.113, z], mul(out, r))
    return shop.tube(curve([at(0.002, 0.455), at(0.02, 0.45), at(0.042, 0.425), at(0.05, 0.385)], 6), t => 0.0062 * (1 - 0.8 * t), metal('77797d', { rough: 0.3 }), { sides: 5, up: [0.3, 0.2, 1] })
  })
  const head = shop.tube([[0, 0.113, 0.4], [0, 0.113, 0.47]], 0.0075, metal('77797d'), { sides: 6 })
  const lens = set(shop.lathe([[0.012, -0.03], [0.014, 0.03], [0.0001, 0.031]], over(metal('b98a3e'), light('6fd3ff', 0.7), ({ v }) => ramp(0.86, 0.88, v)), { sides: 9 }), [0, 0.135, -0.02], facing([0, 1, 0], [0, 0, 1]))
  return join([stock, grip, butt, arms, string, drum, bolt, head, ...hooks, lens])
}

/** Hands: `r` or `l`. `on` is the joint that carries the part while it is not used, `at`, `up` and `out` its place there. */
export const WEAPONS = {
  arco_di_ossidiana: { parts: [{ hand: 'l', make: bow }], arrow },
  lame_gemelle: { parts: [{ hand: 'r', make: twin }, { hand: 'l', make: twin }] },
  martello_sismico: { parts: [{ hand: 'r', make: hammer }] },
  ascia_bipenne: { parts: [{ hand: 'r', make: axe }] },
  bastone_delle_maree: { parts: [{ hand: 'r', make: staff }] },
  falce_di_luna: { parts: [{ hand: 'r', make: sickle }] },
  guanto_voltaico: { parts: [{ hand: 'r', make: gauntlet }] },
  balestra_a_rampino: { parts: [{ hand: 'r', make: crossbow }] },
}
