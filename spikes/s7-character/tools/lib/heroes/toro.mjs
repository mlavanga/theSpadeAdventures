// Toro, the guardian: broad, fur on the shoulders, plates of iron bark, a heavy belt and a kilt of leather over rough trousers.
import { creases, trousersFolds, trunk } from './folds.mjs'
import { add, bump, lerp, mix, noise, ramp, unit } from './maths.mjs'
import { curve, facing, set } from './gear.mjs'
import { join } from './mesh.mjs'
import { armlet, around, boots, bracer, cuff, guard, shroud, SIDES, skirt, strap } from './wardrobe.mjs'
import { bark, diamonds, fur, leather, linen, metal, muddy, over, stripe, zigzag } from './stuff.mjs'
import { WEAPONS } from './weapons.mjs'

export const look = {
  shape: {
    moves: { clavicle_l: [0.012, 0, 0], clavicle_r: [-0.012, 0, 0], upperarm_l: [0.03, 0.004, 0], upperarm_r: [-0.03, 0.004, 0], lowerarm_l: [0.012, 0, 0], lowerarm_r: [-0.012, 0, 0] },
    bulk: ({ p }, share) => 0.02 * share('upperarm') + 0.013 * share('lowerarm') + 0.016 * share('clavicle') + 0.012 * share('spine_03') + 0.016 * share('spine_02')
      + 0.02 * share('spine_01') + 0.012 * share('pelvis') + 0.014 * share('neck') + 0.012 * share('thigh') + 0.01 * share('calf') + 0.004 * share('hand'),
  },
  tint: [0.7, 0.58, 0.52], hairColor: [0.12, 0.095, 0.085], iris: [1, 0.9, 0.8],
  /** Rings and spikes in dark green around the upper arms, and one stroke over an eye. */
  paint({ p: [x, y, z] }, color) {
    const side = Math.abs(x)
    let ink = 0
    if (side > 0.24 && side < 0.5) {
      const turn = Math.atan2(z + 0.065, y - 1.459) * 0.075
      ink = Math.max(stripe(side - 0.43, 0.005), stripe(side - 0.415, 0.0022), diamonds(turn, side - 0.385, { step: 0.045, high: 0.02 }), zigzag(turn, side - 0.345, { step: 0.045, high: 0.012, thick: 0.004 }))
    }
    if (z > 0.03 && y > 1.6) ink = Math.max(ink, ramp(0.005, 0.0035, Math.abs(x + 0.034)) * ramp(1.64, 1.65, y) * ramp(1.76, 1.75, y))
    return mix(color, [0.07, 0.13, 0.1], 0.78 * ink * (0.75 + 0.25 * noise(220 * x, 220 * y, 220 * z)))
  },
}

export function dress(tools) {
  const { shop, at, skin } = tools
  const waist = 1.06
  const cream = 'd9c39a'

  const trousers = tools.wear([({ p }) => waist + 0.02 - p[1], ({ p }) => p[1] - 0.33], {
    gap: ({ p }) => 0.01 + 0.012 * bump(0.72, 0.3, p[1]) + 0.012 * bump(0.42, 0.08, p[1]), rounds: 14,
    fold: ({ p }) => 0.01 * (noise(13 * p[0], 30 * p[1], 13 * p[2]) - 0.5) * ramp(0.66, 0.5, p[1]),
    paint: linen('6b563f', { worn: 0.7, drape: trousersFolds(tools, { bottom: 0.36, loose: 1.35 }), mud: ({ y }) => 0.4 * ramp(0.62, 0.36, y) }),
  })

  const neck = ({ p: [x, y, z] }) => Math.max((1.5 - 0.5 * (z + 0.03) - y) / 1.12, Math.abs(x) - 0.12)
  const red = linen('953d26', { worn: 0.6, drape: trunk(tools, { waist, loose: 1.3 }) })
  const tunic = tools.wear([({ p }) => p[1] - (waist - 0.05), neck, ({ p }) => 0.232 - Math.abs(p[0])], {
    gap: ({ p }) => 0.012 + 0.01 * bump(1.12, 0.14, p[1]), rounds: 50,
    fold: ({ p }) => 0.007 * (noise(16 * p[0], 8 * p[1], 16 * p[2]) - 0.5),
    paint: over(red, cream, ({ x, y, z, e }) => Math.abs(x) < 0.2 && y > 1.2 ? 0 : stripe(e - 0.012, 0.003)),
  })

  // Sixteen strips of leather side by side: each has a round back and a shade of its own, and it is dark between them.
  const hides = ['5e3a21', '6e4528', '7c5232'].map((color, seed) => leather(color, {
    worn: 0.5, grain: 0.5, seed: 7 + seed, drape: ({ x, w, v }) => {
      const crest = Math.sin(Math.PI * (16 * x / w % 1)) ** 0.5
      return { h: 0.007 * crest * ramp(0, 0.15, v), o: 1 - 0.85 * (1 - crest) ** 1.2 }
    },
  }))
  const strips = place => hides[Math.floor(2.999 * noise(7.7 * Math.floor(16 * place.x / place.w) + 0.5, 3))](place)
  const lappets = over(muddy(strips, ({ v }) => 0.25 * ramp(0.75, 1, v)), '1f140d', ({ x, y, w, h }) => {
    const wide = w / 16
    const across = Math.abs(((x / wide) % 1) - 0.5) * wide
    return ramp(wide / 2 - 0.004, wide / 2 - 0.001, across) * ramp(0.02, 0.05, y)
  })
  const studs = over(lappets, metal('8d8a86', { rust: 0.5 }), ({ x, y, w, h }) => {
    const wide = w / 16
    const across = (((x / wide) % 1) - 0.5) * wide
    return ramp(0.0085, 0.0068, Math.hypot(across, ((y + 0.02) % 0.075) - 0.0375)) * ramp(0.05, 0.07, y)
  })
  const kilt = skirt(tools, tunic, {
    top: waist, bottom: 0.665, rows: 5, count: 32, gap: 0.016,
    flare: (angle, down) => 0.05 * down + 0.012 * down * Math.cos(16 * angle),
    hem: (angle, down) => -0.012 * down * Math.cos(16 * angle), paint: studs,
  })
  tools.hang(kilt.mesh, kilt.free(0.8))
  kilt.tuck(trousers)

  const belt = shop.band(join([tunic, kilt.mesh]), { origin: [0, waist + 0.012, -0.015], axis: [0, 1, 0], side: [0, 0, 1], width: 0.115, gap: 0.004, thick: 0.01, count: 30 }, over(leather('3a2417', { stitch: 0.01, worn: 0.8, thread: 'a88a58' }), metal('8d8a86', { rust: 0.5 }), ({ x, y, h }) => ramp(0.0085, 0.007, Math.hypot(((x / 0.05) % 1 - 0.5) * 0.05, y - h / 2))))
  tools.drape(belt, 6)
  const { at: front } = around(tools, belt, waist + 0.012, 0, 0.003)
  const plate = shop.lathe([[0.0001, 0.02], [0.022, 0.017], [0.034, 0.009], [0.052, 0.009], [0.06, 0.004], [0.062, 0]].toReversed(), over(metal('9a7440', { rust: 0.45 }), metal('5c5a58', { rust: 0.6 }), ({ v }) => ramp(0.42, 0.46, v) * ramp(0.72, 0.68, v)), { sides: 18 })
  const horns = [1, -1].map(side => shop.tube(curve([[side * 0.02, 0.0, 0.014], [side * 0.06, 0.012, 0.018], [side * 0.082, 0.04, 0.016], [side * 0.074, 0.07, 0.012]], 7), t => 0.0105 * (1 - 0.85 * t), linen('d8c8a4', { wrinkle: 0, weave: 0 }), { sides: 6 }))
  tools.fix(set(join([set(plate, [0, 0, 0], facing([0, 1, 0], [0, 0, 1])), ...horns]), front), 'pelvis')

  // Plates of iron bark on hips and shoulders.
  const iron = metal('6a6763', { rust: 0.65 })
  const plank = seed => over(bark('5b4632', { seed, green: 0.45 }), iron, ({ x, y, w, h }) => ramp(0.011, 0.009, Math.min(x, y, w - x, h - y)))
  for (const [side, sign] of SIDES) {
    const hip = at(`thigh_${side}`)
    for (const [degrees, long] of [[86, 0.24], [44, 0.2]]) {
      const { at: place, out } = around(tools, kilt.mesh, waist - 0.075, sign * degrees, -0.086)
      tools.hang(guard(tools, { at: place, axis: [0.12 * sign * Math.sin(degrees / 57), -1, 0.12 * Math.cos(degrees / 57)], out, long, spread: 34, radius: () => 0.122, paint: plank(degrees + sign), across: 5, down: 4, thick: 0.009 }), ({ p }) => {
        const swing = 0.75 * ramp(waist - 0.05, waist - 0.24, p[1])
        return { pelvis: 1 - swing, [`thigh_${side}`]: swing }
      })
    }
    const shoulder = at(`upperarm_${side}`)
    const isLarge = side === 'l'
    const lames = isLarge ? [[-0.07, 0.15, 0.118, 86, 0], [0.03, 0.12, 0.112, 78, 1], [0.105, 0.1, 0.104, 70, 2]] : [[-0.05, 0.13, 0.108, 74, 3]]
    for (const [start, long, r, spread, seed] of lames) {
      const piece = guard(tools, {
        at: add(shoulder, [sign * start, -0.004, 0.0]), axis: [sign, 0, 0], out: [0, 1, 0.06], long, spread, radius: v => r + 0.012 * v ** 2 - (start < 0 ? 0.03 * (1 - v) ** 2 : 0), paint: plank(seed + 11), across: 8, down: 4, thick: 0.01, edge: 0.008,
      })
      tools.hang(piece, () => start < 0 ? { [`clavicle_${side}`]: 0.35, [`upperarm_${side}`]: 0.65 } : { [`upperarm_${side}`]: 1 })
    }
    if (isLarge) {
      for (const [x, z, long] of [[0.02, 0.04, 0.085], [0.05, -0.03, 0.1], [-0.02, -0.01, 0.075]]) {
        const thorn = shop.lathe([[0.018, 0], [0.012, 0.03], [0.0001, long]], bark('6e5a42', { green: 0.1 }), { sides: 6 })
        tools.hang(set(thorn, add(shoulder, [sign * x, 0.108, z]), facing([0, 0, 1], unit([sign * 0.25, 1, z * 4]))), () => ({ [`clavicle_${side}`]: 0.35, [`upperarm_${side}`]: 0.65 }))
      }
    }
    bracer(tools, side, { from: 0.12, to: 0.94, gap: 0.007, flare: 0.008, count: 16, steps: 5, paint: over(over(leather('41281a', { worn: 0.8, stitch: 0.007 }), iron, ({ y, h }) => Math.max(...[0.13, 0.5, 0.87].map(place => ramp(0.017, 0.015, Math.abs(y - place * h))))), metal('a39f99', { rust: 0.2 }), ({ x, y, h }) => Math.max(...[0.13, 0.5, 0.87].map(place => ramp(0.0052, 0.004, Math.hypot(((x / 0.042) % 1 - 0.5) * 0.042, y - place * h))))) })
    armlet(tools, side, 0.78, { width: 0.022, thick: 0.006, paint: metal('8d6a38', { rust: 0.5 }) })
  }

  boots(tools, {
    trousers, top: 0.35, gap: 0.013, paint: over(muddy(leather('57402c', { worn: 0.8, drape: creases([0.86], { deep: 0.005 }) }), ({ v }) => 0.8 * ramp(0.4, 1, v)), leather('7a5333', { stitch: 0.004, worn: 0.8 }), ({ y, h }) => h < 0.2 ? 0 : Math.max(...[0.42, 0.68].map(place => ramp(0.017, 0.015, Math.abs(y - place * h))))),
    toe: over(muddy(leather('4a3425', { worn: 0.8, seed: 3 }), () => 0.75), iron, ({ y, h }) => ramp(h * 0.7, h * 0.72, y)), sole: leather('1c1511', { worn: 0.3 }),
    cuff: cuff(tools, { high: 0.115, out: 0.026, above: 0.018, paint: fur('5b4530', { tip: 'c2ab84', length: 0.06, wide: 0.026 }) }),
  })

  // Fur over the shoulders, held by straps with a ring.
  const pelt = shroud(tools, tunic, {
    center: [0, 1.36, -0.035], high: angle => 60 - 14 * Math.cos(angle), rows: 6, count: 40, gap: 0.03, limit: 0.33, collar: 0.092,
    low: angle => lerp(lerp(20, -16, 0.5 - 0.5 * Math.cos(angle)), 27, Math.abs(Math.sin(angle)) ** 1.6),
    ruffle: (angle, down) => 0.02 * noise(9 * angle, 6 * down) * down + 0.016 * bump(0.55, 0.5, down) - 0.02 * ramp(0.85, 1, down),
    // Combed away from the neck to all sides.
    paint: fur('5b4530', {
      tip: 'c9b088', length: 0.075, wide: 0.036,
      on: ({ p: [x, y, z] }) => ({ down: Math.hypot(Math.hypot(x, z + 0.035) - 0.075, 1.53 - y), turn: Math.atan2(x, z + 0.035) / (2 * Math.PI) + 0.5, round: down => 2 * Math.PI * (0.085 + 0.75 * down) }),
    }),
  })
  tools.drape(pelt, 8)
  const hide = leather('4a2e1b', { stitch: 0.007, worn: 0.9 })
  strap(tools, tunic, { from: [-0.14, 1.5, 0], to: [0.17, 1.1, 0], depth: -0.01, width: 0.052, gap: 0.006, paint: hide })
  strap(tools, tunic, { from: [0.14, 1.5, 0], to: [-0.17, 1.1, 0], depth: -0.01, width: 0.052, gap: 0.009, paint: hide })
  const chest = add([0, 1.292, 0], [0, 0, tools.reach(tunic, [0, 1.292, 0], [0, 0, 1]) + 0.012])
  tools.fix(set(shop.lathe([[0.024, -0.004], [0.036, -0.004], [0.04, 0.004], [0.034, 0.01], [0.026, 0.008]], metal('a57f42', { rust: 0.35 }), { sides: 16 }), chest, facing([0, 1, 0], [0, 0.1, 1])), 'spine_03')

  // Tusks on a cord.
  for (const [i, x] of [-0.075, -0.045, -0.015, 0.015, 0.045, 0.075].entries()) {
    const y = 1.432 - 0.03 * (1 - (x / 0.09) ** 2)
    const z = tools.reach(join([tunic, skin]), [x, y, 0], [0, 0, 1]) + 0.016
    const tusk = shop.tube([[0, 0, 0], [0, -0.022, 0.006], [0.004 * Math.sign(x), -0.05, 0.002]], t => 0.0075 * (1 - 0.8 * t), linen('dccfae', { wrinkle: 0, weave: 0, seed: i }), { sides: 5 })
    tools.fix(set(tusk, [x, y, z]), 'spine_03')
  }

  // The two shafts cross on his back. The axe is next to it, with its head at the right shoulder. The hammer is further out, with
  // its head at the left one, away from the arm that swings the axe.
  tools.arm(0, WEAPONS.martello_sismico, [{ on: 'spine_03', at: [-0.237, 0.944, -0.346], out: [0.805, -0.587, -0.084], up: [0.577, 0.809, -0.113] }])
  tools.arm(1, WEAPONS.ascia_bipenne, [{ on: 'spine_03', at: [0.234, 0.858, -0.222], out: [0.81, 0.584, 0.051], up: [-0.569, 0.804, -0.175] }])
}
