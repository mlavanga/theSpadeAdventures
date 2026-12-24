// Iara, shaman of the waters: deep blue and foam, long panels of cloth, bare feet, shells, feathers in her long hair.
import { folds, hanging, trousersFolds, trunk } from './folds.mjs'
import { add, bump, clouds, lerp, mix, mul, noise, ramp, unit } from './maths.mjs'
import { curve, facing, set } from './gear.mjs'
import { join } from './mesh.mjs'
import { armlet, around, bracer, shroud, SIDES, skirt } from './wardrobe.mjs'
import { diamonds, dots, feather, hex, leather, light, linen, metal, over, rope, stripe, waves } from './stuff.mjs'
import { WEAPONS } from './weapons.mjs'

export const look = {
  tint: [0.98, 0.88, 0.84], hairColor: [0.05, 0.065, 0.1], iris: [0.55, 1.5, 2.3],
  /** Waves around the arms, dots under the eyes, a line over chin and brow. */
  paint({ p: [x, y, z] }, color) {
    const side = Math.abs(x)
    let ink = 0
    if (side > 0.18 && side < 0.62) {
      const turn = Math.atan2(z + 0.055, y - 1.418) * 0.045
      ink = Math.max(waves(turn, side - 0.335, { step: 0.047, high: 0.008, thick: 0.0032 }), waves(turn + 0.01, side - 0.355, { step: 0.047, high: 0.008, thick: 0.002 }), stripe(side - 0.312, 0.0022), dots(turn, side - 0.296, { step: 0.0157, size: 0.0028 }))
    }
    if (z > 0.03 && y > 1.55) {
      const cheek = Math.max(...[0, 1, 2].map(i => ramp(0.0036, 0.0024, Math.hypot(side - 0.032 - 0.011 * i, y - 1.63 - 0.0035 * i * i))))
      ink = Math.max(ink, cheek, ramp(0.0022, 0.0012, side) * ramp(1.578, 1.574, y), ramp(0.0022, 0.0012, side) * ramp(1.692, 1.696, y) * ramp(1.73, 1.725, y))
    }
    return mix(color, [0.16, 0.5, 0.56], 0.8 * ink * (0.75 + 0.25 * noise(260 * x, 260 * y, 260 * z)))
  },
}

export function dress(tools) {
  const { shop, at, skin } = tools
  const waist = 1.03
  const foam = 'e4dcc6'
  const aqua = '3d98a3'
  const deep = { worn: 0.45 }

  // Leggings of dark cloth, tied at the calf. The feet stay bare.
  const trousers = tools.wear([({ p }) => waist + 0.02 - p[1], ({ p }) => p[1] - 0.115], {
    gap: ({ p }) => 0.005 + 0.004 * bump(0.7, 0.3, p[1]), rounds: 8,
    paint: over(over(linen('2d5866', { worn: 0.35, drape: trousersFolds(tools, { bottom: 0.13, loose: 0.7 }), mud: ({ y }) => 0.35 * ramp(0.3, 0.12, y) }), foam, ({ x, y, z }) => {
      const turn = Math.atan2(z + 0.05, Math.abs(x) - 0.111) * 0.05
      return Math.max(stripe(y - 0.128, 0.0045), waves(turn, y - 0.15, { step: 0.039, high: 0.006, thick: 0.0022 })) * 0.9
    }), rope('b8a27a', { twist: 0.011 }), ({ x, y, z }) => {
      // Two cords wind up the calf in opposite directions and cross in front and behind.
      if (y > 0.45 || y < 0.165) return 0
      const turn = 2 * Math.atan2(Math.abs(x) - 0.111, z + 0.05) / (2 * Math.PI)
      return Math.max(...[turn, -turn].map(wind => {
        const t = y / 0.1 + wind
        return ramp(0.0062, 0.0048, Math.abs(t - Math.floor(t) - 0.5) * 0.1)
      }))
    }),
  })

  // A wrapped bodice without sleeves.
  const neck = ({ p: [x, y, z] }) => Math.max((1.455 - 0.42 * (z + 0.03) - y) / 1.09, Math.abs(x) - 0.1)
  const wrapped = trunk(tools, { waist, loose: 0.95, seed: 3 })
  const blue = linen('28607a', { ...deep, seed: 2, drape: wrapped })
  const tunic = tools.wear([({ p }) => p[1] - (waist - 0.05), neck, ({ p }) => 0.152 - Math.abs(p[0]) + 0.1 * ramp(1.4, 1.33, p[1])], {
    gap: ({ p }) => 0.008 + 0.004 * bump(1.1, 0.1, p[1]) + 0.02 * bump(1.2, 0.075, p[1]) * ramp(0, 0.05, p[2]), rounds: 60,
    fold: ({ p }) => 0.005 * Math.sin(75 * (p[1] + 0.55 * p[0])) * ramp(1.36, 1.28, p[1]) * ramp(0.0, 0.05, p[2]) + 0.004 * (noise(18 * p[0], 9 * p[1], 18 * p[2]) - 0.5),
    paint: over(over(blue, linen('368798', { ...deep, seed: 5, drape: wrapped }), ({ x, y, z }) => z < 0 ? 0 : ramp(0.0, 0.004, y - 1.2 + 0.75 * x) * ramp(0.075, 0.071, y - 1.2 + 0.75 * x)), foam, ({ x, y, z, e }) => Math.max(stripe(e - 0.011, 0.0035) * ramp(1.12, 1.14, y), z < 0 ? 0 : Math.max(stripe(y - 1.203 + 0.75 * x, 0.0024), stripe(y - 1.272 + 0.75 * x, 0.0024)))),
  })

  // A short skirt all around, then the long panels in front and behind.
  const sea = (seed, count) => {
    const mud = ({ v }) => 0.3 * ramp(0.8, 1, v)
    const [upper, lower] = ['28607a', '479aa2'].map(color => linen(color, { ...deep, seed, mud, drape: hanging({ count, deep: 0.009, seed }) }))
    return over(upper, lower, ({ x, y, v }) => ramp(0.2, 1, v + 0.25 * (noise(9 * x, 9 * y, seed) - 0.5)) * 0.85)
  }
  const surf = ({ x, y, h }) => {
    const up = h - y
    return Math.max(stripe(up - 0.007, 0.003), waves(x, up - 0.028, { step: 0.05, high: 0.007, thick: 0.0028 }), waves(x + 0.012, up - 0.046, { step: 0.05, high: 0.007, thick: 0.002 }), dots(x, up - 0.066, { step: 0.025, size: 0.003 }))
  }
  const short = skirt(tools, tunic, {
    top: waist, bottom: 0.79, rows: 4, count: 32, gap: 0.01, flare: (angle, down) => 0.04 * down + 0.012 * down * Math.cos(9 * angle),
    hem: (angle, down) => -0.075 * down * Math.max(0, Math.sin(angle)) ** 2 + 0.03 * down * Math.max(0, -Math.sin(angle)), paint: over(sea(3, 13), foam, surf),
  })
  tools.hang(short.mesh, short.legs)
  short.tuck(trousers)
  for (const [name, turn, long, half, out] of [['front', 0, 0.36, 0.085, 0.032], ['back', 0.5, 0.33, 0.105, 0.036]]) {
    const panel = skirt(tools, tunic, {
      top: waist - 0.005, bottom: long, rows: 9, count: 8, gap: 0.016, from: turn - half, to: turn + half,
      flare: (angle, down) => out * ramp(0, 0.35, down) + 0.045 * down + 0.012 * down * Math.cos(11 * angle),
      hem: (angle, down) => 0.05 * down * Math.abs(angle - 2 * Math.PI * turn) ** 2 * 4,
      paint: over(over(sea(turn * 10 + 4, 4), foam, surf), foam, ({ x, y, w, h }) => Math.max(stripe(Math.min(x, w - x) - 0.008, 0.003), ...[0.3, 0.48, 0.66].map((place, i) => {
        const [a, b] = [x - w / 2, y - h * place]
        const ring = Math.hypot(a, b)
        return Math.max(stripe(ring - 0.026, 0.0026), ramp(0.012, 0.01, ring), i === 1 ? stripe(ring - 0.036, 0.0016) : 0) * 0.9
      }))),
    })
    const z = Math.sign(0.25 - turn) * 0.115 + at('pelvis')[2]
    const weights = tools.tail(name, 'pelvis', [0, 1, 2, 3].map(i => [0, lerp(waist - 0.03, long, i / 3), z]))
    tools.hang(panel.mesh, weights)
  }

  // Sash of rope with shells.
  const girdle = join([tunic, short.mesh])
  tools.drape(shop.band(girdle, { origin: [0, waist + 0.03, -0.016], axis: [0, 1, 0], side: [0, 0, 1], width: 0.06, gap: 0.004, thick: 0.006, count: 28 }, over(linen('d9cfb4', { seed: 4, drape: folds(({ y, u }) => y / 0.013 + 0.55 * Math.sin(6 * Math.PI * u + 1) + 0.35 * Math.sin(14 * Math.PI * u), () => 0.8, { deep: 0.003, along: ({ u }) => 0.25 * Math.sin(2 * Math.PI * u) }) }), aqua, ({ x, y, h }) => diamonds(x, y - h / 2, { step: 0.04, high: 0.015 }))), 6)
  tools.drape(shop.band(girdle, { origin: [0, waist - 0.008, -0.016], axis: [0.13, 1, 0.02], side: [0, 0, 1], width: 0.02, gap: 0.012, thick: 0.007, count: 28 }, rope('b8a27a', { twist: 0.015 })), 6)
  const shell = seed => ({ u, v }) => ({ c: mix([0.93, 0.87, 0.77], [0.78, 0.55, 0.45], 0.5 + 0.5 * Math.sin(16 * v + 6 * noise(4 * u, seed))), r: 0.3, h: 0.0006 * Math.sin(40 * u) })
  for (const [i, degrees] of [-78, -58, -38, 34, 56, 76].entries()) {
    const { at: place, out } = around(tools, short.mesh, waist - 0.035 - 0.012 * (i % 2), degrees, 0.014)
    const conch = shop.lathe([[0.0001, -0.022], [0.007, -0.016], [0.0135, 0.0], [0.009, 0.012], [0.0001, 0.02]], shell(i), { sides: 7 })
    tools.fix(set(conch, place, facing(out), [1, 1, 0.6]), 'pelvis')
  }
  const { at: hip, out: aside } = around(tools, short.mesh, waist - 0.075, 100, 0.03)
  const vial = join([
    shop.lathe([[0.0001, -0.05], [0.022, -0.046], [0.027, -0.02], [0.022, 0.012], [0.011, 0.026], [0.012, 0.034]], ({ x, y, v }) => ({ c: [0.25, 0.62, 0.68], r: 0.12, g: mul(hex('2aa7b5'), ramp(0.72, 0.6, v) * (0.35 + 0.5 * clouds(40 * x, 40 * y))) }), { sides: 10 }),
    set(shop.lathe([[0.0125, 0.03], [0.013, 0.045], [0.0001, 0.047]], leather('7a5a38'), { sides: 8 }), [0, 0, 0]),
    shop.tube(curve([[0, 0.03, 0], [0.012, 0.055, -0.006], [0, 0.085, -0.014]], 5), 0.0035, rope('b8a27a'), { sides: 4 }),
  ])
  tools.fix(set(vial, hip, facing(aside)), 'pelvis')

  // A broad collar of beads.
  const beads = ({ x, y, h, v }) => {
    const row = Math.min(6, Math.floor(v * 7))
    const across = (v * 7 - row - 0.5) * h / 7
    const step = 0.012
    const along = ((x / step + 0.5 * (row % 2)) % 1 - 0.5) * step
    const height = Math.sqrt(Math.max(0, 1 - (along / 0.0058) ** 2 - (across / (h / 14)) ** 2))
    const tone = [['e4dcc6'], ['2f8f9d'], ['1d4d63'], ['2f8f9d', 'e4dcc6'], ['c9a45a'], ['1d4d63', '3fb0b8'], ['e4dcc6']][row]
    const c = hex(tone[Math.floor(Math.abs(x / step / 2)) % tone.length])
    return { c: mul(c, 0.4 + 0.65 * height), h: 0.004 * height, r: 0.35, a: 0.45 + 0.55 * height }
  }
  const collar = shroud(tools, tunic, {
    center: [0, 1.35, -0.03], high: angle => 60 - 14 * Math.cos(angle), rows: 4, count: 36, gap: 0.01, limit: 0.26, collar: 0.068,
    low: angle => lerp(lerp(26, 20, 0.5 - 0.5 * Math.cos(angle)), 38, Math.abs(Math.sin(angle)) ** 1.4), paint: beads,
  })
  tools.drape(collar, 8)
  const chest = [0, 1.352, 0]
  const moonAt = add(chest, [0, 0, tools.reach(join([tunic, skin]), chest, [0, 0, 1]) + 0.014])
  const silver = metal('cfd4da', { rough: 0.25, rust: 0.15 })
  const moon = shop.tube(Array.from({ length: 10 }, (_, i) => {
    const angle = lerp(-2.45, 2.45, i / 9) - Math.PI / 2
    return [0.024 * Math.cos(angle), 0.024 * Math.sin(angle), 0]
  }), t => 0.0065 * Math.sin(Math.PI * clampShare(t)) + 0.0006, silver, { sides: 6 })
  const pearl = shop.lathe(Array.from({ length: 6 }, (_, i) => [Math.max(0.0001, 0.0085 * Math.sin(Math.PI * i / 5)), -0.0085 * Math.cos(Math.PI * i / 5)]), light('7fe0e6', 0.8), { sides: 8 })
  tools.fix(set(join([moon, pearl]), moonAt, facing([0, 0.25, 1])), 'spine_03')

  // Arms: rings with feathers, wrapped wrists.
  for (const [side, sign] of SIDES) {
    armlet(tools, side, 0.36, { width: 0.024, thick: 0.006, gap: 0.003, paint: over(metal('c9a45a', { rust: 0.25 }), light('3fb0b8', 0.12), ({ x, y, h }) => dots(x, y - h / 2, { step: 0.022, size: 0.0048 })) })
    const shoulder = mix(at(`upperarm_${side}`), at(`lowerarm_${side}`), 0.38)
    for (const [i, z] of [-0.02, 0.004, 0.026].entries()) {
      const plume = shop.feather({ at: add(shoulder, [0, 0.043 - 0.4 * Math.abs(z), z]), way: [sign, 0.12 - 0.1 * i, z * 6], out: [0, 1, z * 8], long: 0.12 - 0.012 * i, wide: 0.026, bend: -0.012 }, feather(['e4dcc6', '2f8f9d', '1d4d63'][i], ['2f8f9d', '123244', '2f8f9d'][i], { bars: i === 0 ? 3 : 0 }))
      tools.fix(plume, `upperarm_${side}`)
    }
    bracer(tools, side, { from: 0.42, to: 0.97, gap: 0.0045, flare: 0.003, paint: over(over(linen('d9cfb4', { seed: 8, wrinkle: 1.6 }), linen('1f4a5e', { seed: 9 }), ({ y, h }) => Math.max(ramp(0.016, 0.013, y), ramp(h - 0.016, h - 0.013, y))), '7d6a48', ({ x, y, w }) => ramp(0.0016, 0.0008, Math.abs((((y + 0.02 * x / w) / 0.0135) % 1) - 0.5) * 0.0135) * 0.6) })
  }
  for (const [side, sign] of SIDES) {
    const ankle = at(`foot_${side}`)
    tools.drape(shop.band(skin, { origin: [ankle[0], ankle[1] + 0.038, ankle[2] + 0.006], axis: [0, 1, 0.1], side: [0, 0, 1], width: 0.016, gap: 0.006, thick: 0.006, count: 14, wants: p => p[0] * sign > 0 && p[2] < 0.02 }, dotted), 4)
  }

  // Circlet with a crescent, feathers behind.
  const head = join([skin, ...tools.hair])
  const brow = at('Head')[1] + 0.168
  tools.fix(shop.band(head, { origin: [0, brow, -0.008], axis: [0, 1, 0.16], side: [0, 0, 1], width: 0.014, gap: 0.002, thick: 0.005, count: 26 }, over(silver, light('3fb0b8', 0.25), ({ x, y, h }) => dots(x, y - h / 2, { step: 0.026, size: 0.0036 }))), 'Head')
  const crest = [0, brow - 0.016, tools.reach(head, [0, brow - 0.014, 0], [0, 0, 1]) + 0.012]
  tools.fix(set(join([set(moon, [0, 0, 0], undefined, 0.62), set(pearl, [0, -0.001, 0.002], undefined, 0.75)]), crest, facing([0, 0.05, 1])), 'Head')
  for (let i = 0; i < 7; i++) {
    const a = (i - 3) * 0.33
    const root = [0.085 * Math.sin(a), brow + 0.022 * Math.cos(a), -0.108 + 0.03 * Math.abs(a)]
    const plume = shop.feather({ at: root, way: unit([1.05 * Math.sin(a), Math.cos(a) * 1.1, -0.38]), out: [0.25 * Math.sin(a), 0.3, -1], long: 0.235 - 0.02 * Math.abs(i - 3) - 0.012 * (i % 2), wide: 0.042, bend: 0.04 },
      feather(i % 2 ? 'e4dcc6' : '2a8292', i % 2 ? '2f8f9d' : '10303f', { bars: i % 2 ? 4 : 0, bar: '1d4d63' }))
    tools.fix(plume, 'Head')
  }
  for (const [i, sign] of [[0, 1], [1, 1], [0, -1]]) {
    const root = [sign * 0.098, brow - 0.05 - 0.03 * i, 0.012 - 0.02 * i]
    tools.hang(shop.feather({ at: root, way: [sign * 0.12, -1, 0.1], out: [sign, 0.1, 0.35], long: 0.15 - 0.02 * i, wide: 0.026, bend: 0.01 }, feather(i ? '2a8292' : 'e4dcc6', i ? '10303f' : '2f8f9d', { bars: i ? 0 : 3 })), () => ({ Head: 1 }))
  }

  // The moon of the sickle lies around her back and its shaft hangs down at the left side. The staff crosses the back further out.
  tools.arm(0, WEAPONS.bastone_delle_maree, [{ on: 'spine_03', at: [0.134, 0.95, -0.243], out: [-0.187, -0.193, 0.963], up: [-0.565, 0.823, 0.055] }])
  tools.arm(1, WEAPONS.falce_di_luna, [{ on: 'spine_03', at: [0.287, 0.8, -0.141], out: [-0.859, -0.043, -0.51], up: [0.019, 0.993, -0.116] }])
}

const clampShare = t => Math.min(1, Math.max(0, t))
const dotted = place => over(leather('6b4c2e'), () => ({ c: [0.88, 0.82, 0.7], r: 0.35, h: 0.003 }), ({ x, y, h }) => dots(x, y - h / 2, { step: 0.0125, size: 0.0046 }))(place)
