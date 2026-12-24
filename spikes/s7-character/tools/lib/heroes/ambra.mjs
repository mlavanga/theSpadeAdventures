// Ambra, the hunter: green hood, short tunic over leather trousers, high soft boots, quiver, amber trimmings.
import { creases, hanging, hooded, trousersFolds, trunk } from './folds.mjs'
import { add, bump, lerp, mix, mul, noise, ramp } from './maths.mjs'
import { curve, facing, set } from './gear.mjs'
import { join } from './mesh.mjs'
import { armlet, around, boots, bracer, cuff, hood, pouch, shroud, skirt, strap } from './wardrobe.mjs'
import { diamonds, dots, feather, hex, leather, linen, metal, muddy, over, plait, rope, stripe, wood, zigzag } from './stuff.mjs'
import { WEAPONS } from './weapons.mjs'

export const look = {
  tint: [0.8, 0.7, 0.66], hairColor: [0.2, 0.1, 0.055], iris: [1.7, 1.35, 0.8],
  /** Two strokes of ochre on each cheek and one over the nose. */
  paint({ p: [x, y, z] }, color) {
    if (z < 0.02 || y < 1.56 || y > 1.7) return color
    const side = Math.abs(x)
    const strokes = [0, 0.014].reduce((sum, drop) => Math.max(sum, ramp(0.0042, 0.0025, Math.abs(y - (1.622 - drop) + 0.35 * (side - 0.045))) * ramp(0.026, 0.031, side) * ramp(0.066, 0.056, side)), 0)
    return mix(color, [0.72, 0.4, 0.13], 0.75 * strokes * (0.6 + 0.4 * noise(300 * x, 300 * y)))
  },
}

export function dress(tools) {
  const { shop, at } = tools
  const green = { weave: 1, worn: 0.45, wrinkle: 1.1 }
  const amber = 'e09a35'
  const waist = 1.035
  const moss = linen('66743a', { ...green, drape: trunk(tools, { waist, loose: 1.1 }) })

  const legs = trousersFolds(tools, { bottom: 0.4, loose: 0.85 })
  const trousers = tools.wear([({ p }) => waist + 0.02 - p[1], ({ p }) => p[1] - 0.36], {
    gap: ({ p }) => 0.006 + 0.004 * bump(0.72, 0.3, p[1]) + 0.012 * bump(0.48, 0.08, p[1]), rounds: 14,
    fold: ({ p }) => 0.006 * (noise(14 * p[0], 34 * p[1], 14 * p[2]) - 0.5) * ramp(0.66, 0.5, p[1]),
    paint: over(leather('7a5636', { worn: 0.6, gloss: 0.7, grain: 0.35, drape: legs }), leather('563b25', { worn: 0.8, stitch: 0.006, drape: legs }), ({ x, y, z }) => {
      const side = Math.abs(x) - 0.111
      return Math.max(ramp(0.052, 0.056, Math.abs(side)) * ramp(0.4, 0.38, Math.abs(y - 0.7) + 0.1), ramp(0.02, 0.03, z) * bump(0.52, 0.09, y) * 1.4)
    }),
  })

  const neck = ({ p: [x, y, z] }) => Math.max((1.462 - 0.4 * (z + 0.03) - y) / 1.08, Math.abs(x) - 0.09)
  const tunic = tools.wear([({ p }) => p[1] - (waist - 0.045), neck, ({ p }) => 0.27 - Math.abs(p[0])], {
    gap: ({ p }) => 0.01 + 0.006 * bump(1.1, 0.1, p[1]) + 0.022 * bump(1.2, 0.075, p[1]) * ramp(0, 0.05, p[2]) + 0.004 * ramp(0.2, 0.27, Math.abs(p[0])), rounds: 60,
    fold: ({ p }) => 0.006 * (noise(18 * p[0], 9 * p[1] + 20 * Math.abs(p[0]), 18 * p[2]) - 0.5) * ramp(1.35, 1.1, p[1]),
    paint: over(over(moss, amber, ({ x, y, z, e }) => {
      const sleeve = Math.abs(x) > 0.2 ? diamonds(Math.atan2(z + 0.055, y - 1.418) * 0.052, Math.abs(x) - 0.253, { step: 0.024, high: 0.007 }) : 0
      return sleeve * 0.9
    }), 'c9a970', ({ x, y, z }) => z < 0.03 ? 0 : Math.max(ramp(0.0045, 0.003, Math.abs(Math.abs(Math.abs((y / 0.03) % 1) * 2 - 1) * 0.022 - Math.abs(x))), ramp(0.004, 0.0025, Math.abs(Math.abs(x) - 0.027))) * ramp(1.18, 1.2, y)),
  })

  const trim = ({ x, y, w, h }) => {
    const up = h - y
    return Math.max(zigzag(x, up - 0.026, { step: 0.032, high: 0.009, thick: 0.0028 }), stripe(up - 0.045, 0.0022), stripe(up - 0.007, 0.0025))
  }
  const flap = skirt(tools, tunic, {
    top: waist, bottom: 0.735, rows: 5, count: 34, gap: 0.01,
    flare: (angle, down) => 0.055 * down + 0.02 * down * (0.5 + 0.5 * Math.cos(7 * angle + 0.6)) * ramp(0, 0.5, down),
    hem: (angle, down) => down * (0.045 * Math.abs(Math.sin(angle)) ** 3 - 0.02 * Math.abs(Math.cos(angle))),
    paint: over(linen('62703a', { ...green, seed: 4, drape: hanging({ count: 14, deep: 0.01, seed: 4 }), mud: ({ v }) => 0.4 * ramp(0.72, 1, v) }), amber, trim),
  })
  tools.hang(flap.mesh, flap.free(0.85))
  flap.tuck(trousers)

  const girdle = join([tunic, flap.mesh])
  tools.drape(shop.band(girdle, { origin: [0, waist + 0.004, -0.02], axis: [0, 1, 0], side: [0, 0, 1], width: 0.052, gap: 0.008, thick: 0.007, count: 28 }, leather('4b2e1a', { stitch: 0.007, worn: 0.8 })), 6)
  tools.drape(shop.band(tunic, { origin: [0, waist + 0.05, -0.018], axis: [0.1, 1, 0.05], side: [0, 0, 1], width: 0.022, gap: 0.008, thick: 0.006, count: 28 }, rope('b28a4c', { twist: 0.016 })), 6)
  const front = 0.006 + tools.reach(girdle, [0, waist, -0.02], [0, 0, 1])
  tools.fix(set(shop.lathe([[0.022, -0.004], [0.032, -0.003], [0.034, 0.003], [0.026, 0.006], [0.02, 0.002]], metal('b9853a', { rust: 0.35 }), { sides: 16 }), [0, waist + 0.004, -0.01 + front], facing([0, 1, 0], [0, 0, 1])), 'pelvis')
  tools.fix(set(shop.box([0.008, 0.04, 0.006], metal('b9853a')), [0.004, waist + 0.004, -0.006 + front]), 'pelvis')

  const hide = leather('6d4727', { stitch: 0.007, worn: 0.7 })
  const button = metal('c08c3e')
  for (const [degrees, w] of [[-62, 0.075], [-100, 0.06], [170, 0.09], [68, 0.065]]) {
    const { at: place, out } = around(tools, flap.mesh, waist - 0.05, degrees, 0.016)
    tools.fix(pouch(tools, { at: place, out, size: [w, w * 1.1, 0.036], paint: hide, flap: leather('573619', { stitch: 0.006, seed: 3 }), button }), 'pelvis')
  }

  boots(tools, {
    trousers, top: 0.405, gap: 0.009, sole: leather('241912', { worn: 0.3 }),
    paint: over(muddy(leather('7a5230', { worn: 0.8, seed: 2, drape: creases([0.86, 0.5], { deep: 0.004 }) }), ({ v }) => 0.75 * ramp(0.45, 1, v)), rope('d0b27c', { twist: 0.012 }), ({ x, y, w, h }) => h < 0.3 ? 0 : Math.max(...[0.3, 0.5, 0.68].map(at => bump(h * at + 0.012 * Math.sin(2 * Math.PI * x / w), 0.007, y))) * 1.6),
    toe: muddy(leather('5f3f27', { worn: 0.9, seed: 5 }), () => 0.7),
    cuff: cuff(tools, { high: 0.07, out: 0.015, paint: over(leather('946a40', { stitch: 0.006, worn: 0.8 }), amber, ({ x, y, h }) => zigzag(x, y - h * 0.58, { step: 0.026, high: 0.008, thick: 0.0022 })) }),
  })

  const laced = over(leather('55351d', { worn: 0.8, stitch: 0.006 }), rope('c9a970', { twist: 0.01 }), ({ x, y, w, h }) => {
    const across = Math.abs(((x / w + 0.25) % 1) - 0.5) * w
    const step = (y / 0.026) % 1
    return ramp(0.02, 0.017, across) * ramp(0.004, 0.0025, Math.abs(Math.abs(step * 2 - 1) * 0.017 - across))
  })
  for (const side of ['l', 'r']) {
    bracer(tools, side, { from: 0.2, to: 0.9, gap: 0.006, flare: 0.007, paint: laced })
    armlet(tools, side, 0.66, { width: 0.018, gap: 0.002, paint: rope('b8823a', { twist: 0.014 }) })
  }

  const cape = linen('5a6936', { ...green, seed: 9, drape: hanging({ count: 17, deep: 0.007, seed: 9 }) })
  // Two halves, sewn together over the head.
  const cowl = over(linen('5a6936', { ...green, seed: 9, drape: hooded(tools, { seed: 2 }) }), linen('39441f', { ...green }), ({ p, v }) => v < 0.2 ? 0 : stripe(p[0], 0.0016))
  const shoulders = shroud(tools, tunic, {
    center: [0, 1.36, -0.03], high: angle => 62 - 12 * Math.cos(angle), rows: 5, count: 36, gap: 0.014, limit: 0.3, collar: 0.072,
    low: angle => lerp(lerp(8, -8, 0.5 - 0.5 * Math.cos(angle)), 27, Math.abs(Math.sin(angle)) ** 1.5),
    ruffle: (angle, down) => 0.012 * down * (0.5 + 0.5 * Math.cos(9 * angle)) + 0.006 * down,
    paint: over(cape, amber, ({ x, y, h }) => Math.max(zigzag(x, h - y - 0.02, { step: 0.034, high: 0.008, thick: 0.0026 }), stripe(h - y - 0.005, 0.0025))),
  })
  tools.drape(shoulders, 8)
  hood(tools, { paint: over(cowl, amber, ({ y, x, w }) => Math.max(stripe(y - 0.022, 0.0028), dots(x, y - 0.033, { step: 0.016, size: 0.0026 })) * ramp(0.05, 0.1, Math.min(x, w - x))) })
  tools.cover([({ p }) => p[1] - 1.6, ({ p, n }) => Math.max(-0.005 - p[2] - 0.2 * (p[1] - 1.7), p[1] - 1.735)])

  tools.fix(set(shop.lathe([[0.0001, 0.007], [0.019, 0.004], [0.022, 0], [0.018, -0.004]].toReversed(), over(metal('b9853a'), hex('e39a32') && (() => ({ c: [0.86, 0.5, 0.12], r: 0.15, h: 0.002, g: [0.16, 0.07, 0.01] })), ({ v }) => ramp(0.55, 0.6, v)), { sides: 12 }), [0, 1.392, 0.092], facing([0, 1, 0], [0, 0.35, 1])), 'spine_03')

  // Two braids. They begin as thin strands in the hair at the temples, below the hood, and end in a tuft.
  const scalp = join([tools.skin, ...tools.hair])
  for (const side of [1, -1]) {
    const beside = (y, z, lift) => [side * (tools.reach(scalp, [0, y, z], [side, 0, 0]) + lift), y, z]
    const lying = (x, y) => [side * x, y, tools.reach(join([tunic, shoulders]), [side * x, y, 0], [0, 0, 1]) + 0.013]
    const way = curve([beside(1.735, 0.012, -0.006), beside(1.7, 0.028, 0.005), beside(1.64, 0.036, 0.011), [side * 0.079, 1.545, 0.062], lying(0.07, 1.43), lying(0.076, 1.37), lying(0.078, 1.3)], 18)
    const size = t => 0.0128 * ramp(-0.03, 0.2, t) * (1 - 0.3 * t) * (t > 0.86 ? 1.15 * ramp(1.03, 0.9, t) : 1 + 0.14 * Math.cos(17 * Math.PI * t))
    const braid = shop.tube(way, size, plait('4a2b1a'), { sides: 7 })
    const beads = [0.78, 0.84].map((t, i) => set(shop.lathe([[0.011, -0.009], [0.0165, 0], [0.011, 0.009]], i ? metal('b9853a') : () => ({ c: [0.86, 0.5, 0.12], r: 0.2 }), { sides: 8 }), way[Math.round(18 * t)], facing([1, 0, 0], [0, -1, 0.3])))
    tools.hang(join([braid, ...beads]), ({ p }) => ({ Head: ramp(1.47, 1.62, p[1]), spine_03: 1 - ramp(1.47, 1.62, p[1]) }))
  }

  // Quiver over the right shoulder with a strap across the chest.
  strap(tools, tunic, { from: [-0.115, 1.5, 0], to: [0.16, 1.02, 0], depth: -0.02, width: 0.036, gap: 0.006, paint: leather('4b2e1a', { stitch: 0.006, worn: 0.8 }) })
  const tube = over(leather('6b4527', { worn: 0.8, stitch: 0 }), leather('3c2515', { stitch: 0.006 }), ({ y, h }) => Math.max(ramp(0.05, 0.047, y), ramp(h - 0.045, h - 0.042, y), bump(0.5 * h, 0.022, y) * 2))
  const quiver = [shop.lathe([[0.0001, 0], [0.036, 0.002], [0.043, 0.03], [0.047, 0.2], [0.053, 0.42], [0.056, 0.43], [0.05, 0.43], [0.045, 0.36], [0.0001, 0.35]], over(tube, amber, ({ x, y, h }) => zigzag(x, y - 0.3, { step: 0.033, high: 0.009, thick: 0.0028 })), { sides: 14 })]
  for (let i = 0; i < 7; i++) {
    const angle = 2.4 * i
    const r = i === 0 ? 0 : 0.028
    const place = [r * Math.cos(angle), 0, r * Math.sin(angle)]
    const high = 0.5 + 0.035 * noise(i * 3.7)
    const tip = add(place, [0.012 * Math.cos(angle), high, 0.012 * Math.sin(angle)])
    quiver.push(shop.tube([add(place, [0, 0.3, 0]), tip], 0.0038, wood('97764a'), { sides: 4, density: 0.6 }))
    for (const turn of [0, 1, 2]) {
      const out = [Math.cos(angle + turn * 2.09), 0, Math.sin(angle + turn * 2.09)]
      quiver.push(shop.plate((u, v) => add(add(tip, [0, -0.012 - 0.085 * (1 - v), 0]), mul(out, 0.003 + 0.018 * u * ramp(1.15, 0.6, v))), { across: 1, down: 2, thick: 0, paint: feather(i % 3 ? 'd08a34' : 'e6dcc6', i % 3 ? '7a3f18' : 'b0522a'), w: 0.018, h: 0.085 }))
    }
  }
  const tilt = facing([0.1, 0.06, -1], [-0.5, 1, 0.02])
  tools.fix(set(join(quiver), [0.075, 1.085, -0.203], tilt), 'spine_03')

  // Her hands hang beside the hips and swing past the waist, so the blades are tied to both sides of the quiver. The bow is further
  // out than both.
  tools.arm(0, WEAPONS.arco_di_ossidiana, [{ on: 'spine_03', at: [-0.006, 1.252, -0.32], out: [0.211, -0.077, 0.974], up: [0.668, 0.739, -0.087] }])
  tools.arm(1, WEAPONS.lame_gemelle, [
    { on: 'spine_03', at: [-0.051, 1.13, -0.227], out: [0.85, 0.225, -0.477], up: [-0.329, 0.933, -0.146] },
    { on: 'spine_03', at: [0.184, 1.084, -0.135], out: [-0.766, -0.498, -0.406], up: [-0.387, 0.862, -0.327] },
  ])
}
