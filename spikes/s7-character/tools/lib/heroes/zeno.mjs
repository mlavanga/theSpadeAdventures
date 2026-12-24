// Zeno, the inventor: mustard coat over a rolled-up shirt, goggles, tool belt and an engine of copper and glass on his back.
import { creases, hanging, sleeveFolds, slung, together, trousersFolds, trunk } from './folds.mjs'
import { add, bump, clouds, lerp, mix, noise, ramp, unit } from './maths.mjs'
import { curve, facing, set } from './gear.mjs'
import { join } from './mesh.mjs'
import { around, boots, bracer, guard, pouch, shroud, SIDES, skirt, strap } from './wardrobe.mjs'
import { leather, light, linen, metal, muddy, over, stripe, wood } from './stuff.mjs'
import { WEAPONS } from './weapons.mjs'

export const look = {
  shape: {
    moves: { clavicle_l: [-0.006, 0, 0], clavicle_r: [0.006, 0, 0], upperarm_l: [-0.01, 0, 0], upperarm_r: [0.01, 0, 0] },
    bulk: (_, share) => -0.006 * share('upperarm') - 0.003 * share('lowerarm') - 0.006 * share('spine_03') - 0.004 * share('thigh') - 0.003 * share('neck'),
  },
  tint: [1.14, 1.14, 1.17], hairColor: [0.3, 0.15, 0.075], iris: [0.65, 1.25, 1.2],
  /** Soot on cheek and brow. */
  paint({ p: [x, y, z] }, color) {
    if (z < 0.03 || y < 1.6) return color
    const smear = Math.max(ramp(0.02, 0.006, Math.hypot(x - 0.047, (y - 1.655) * 1.5)), ramp(0.017, 0.005, Math.hypot(x + 0.03, (y - 1.745) * 2)))
    return mix(color, [0.12, 0.1, 0.09], 0.5 * smear * ramp(0.3, 0.65, clouds(70 * x, 70 * y, 1)))
  },
}

export function dress(tools) {
  const { shop, at, skin } = tools
  const waist = 1.055
  const brass = metal('b98f45', { rough: 0.32, rust: 0.4, patina: '3d3a22' })
  const copper = metal('b8683a', { rough: 0.3, rust: 0.35, patina: '2f5a4c' })
  const steel = metal('8d9095', { rough: 0.32, rust: 0.3 })

  const trousers = tools.wear([({ p }) => waist + 0.02 - p[1], ({ p }) => p[1] - 0.26], {
    gap: ({ p }) => 0.009 + 0.009 * bump(0.75, 0.3, p[1]) + 0.014 * bump(0.36, 0.09, p[1]), rounds: 12,
    fold: ({ p }) => 0.009 * (noise(13 * p[0], 32 * p[1], 13 * p[2]) - 0.5) * ramp(0.72, 0.5, p[1]),
    paint: over(linen('6a6050', { worn: 0.8, seed: 3, drape: trousersFolds(tools, { bottom: 0.3, loose: 1.25 }), mud: ({ y }) => 0.4 * ramp(0.55, 0.3, y) }), linen('2f2a24', {}), ({ x, z }) => stripe(Math.hypot(Math.max(0, Math.abs(z + 0.045)) , 0) - 0.0, 0.0018) * ramp(0.1, 0.13, Math.abs(x))),
  })

  // Shirt: seen at the breast and on the arms up to the elbow, where it is rolled up.
  const collarLine = ({ p: [x, y, z] }) => Math.max((1.51 - 0.55 * (z + 0.03) - y) / 1.14, Math.abs(x) - 0.12)
  const shirt = tools.wear([({ p }) => p[1] - 1.0, collarLine, ({ p }) => 0.41 - Math.abs(p[0])], {
    gap: ({ p }) => 0.008 + 0.012 * ramp(0.24, 0.32, Math.abs(p[0])), rounds: 24,
    fold: ({ p }) => 0.01 * (noise(26 * p[0], 14 * p[1], 14 * p[2]) - 0.5) * ramp(0.2, 0.28, Math.abs(p[0])),
    paint: over(linen('cfc2a4', { worn: 0.4, seed: 6, drape: together(trunk(tools, { waist, seed: 6 }), sleeveFolds(tools, { from: 0.2, to: 0.4, loose: 1.1 })) }), '8f7d5c', ({ x, y, z }) => z < 0 || Math.abs(x) > 0.1 ? 0 : Math.max(stripe(x, 0.0016), ramp(0.0046, 0.0034, Math.hypot(x - 0.006, ((y / 0.055) % 1 - 0.5) * 0.055)))),
  })

  // Coat without sleeves, open in front.
  const mustard = { worn: 0.75 }
  const canvas = linen('ad7a2d', { ...mustard, seed: 1, drape: trunk(tools, { waist, loose: 1.05, seed: 1 }) })
  const edge = over(canvas, leather('5a3a20', { worn: 0.7 }), ({ e }) => ramp(0.017, 0.0155, e))
  const opening = ({ p: [x, y, z] }) => Math.max(Math.abs(x) - 0.052 - 0.045 * ramp(1.2, 1.45, y), 0.01 - z)
  const lapels = ({ p: [x, y, z] }) => Math.max((1.535 - 0.35 * (z + 0.03) - y) / 1.06, Math.abs(x) - 0.105)
  const coat = tools.wear([({ p }) => p[1] - (waist - 0.045), lapels, ({ p }) => 0.205 - Math.abs(p[0]), opening], {
    gap: ({ p }) => 0.02 + 0.005 * bump(1.12, 0.12, p[1]), rounds: 40,
    fold: ({ p }) => 0.007 * (noise(15 * p[0], 8 * p[1], 15 * p[2]) - 0.5), paint: edge,
  })
  const tails = skirt(tools, coat, {
    top: waist, bottom: 0.56, rows: 7, count: 30, gap: 0.014, from: 0.075, to: 0.925,
    flare: (angle, down) => 0.075 * down + 0.014 * down * Math.cos(6 * angle + 0.4),
    hem: (angle, down) => 0.09 * down * Math.max(0, Math.cos(angle)) ** 2,
    paint: over(over(linen('a87428', { ...mustard, seed: 8, drape: hanging({ count: 10, deep: 0.012, seed: 8 }), mud: ({ v }) => 0.5 * ramp(0.7, 1, v) }), leather('5a3a20', { worn: 0.7 }), ({ x, y, w, h }) => ramp(0.02, 0.0185, Math.min(x, w - x, h - y))), '4a2f18', ({ x, y, w, h }) => Math.max(stripe(Math.min(x, w - x, h - y) - 0.026, 0.0012), stripe(Math.abs(x - w / 2), 0.0016) * ramp(0.12, 0.14, y), bump(0.05, 0.002, y) * bump(0.18, 0.05, Math.min(x, w - x)))),
  })
  tools.hang(tails.mesh, tails.free(0.9))
  tails.tuck(trousers)
  for (const sign of [1, -1]) {
    for (const y of [1.14, 1.2, 1.26, 1.32]) {
      const x = sign * (0.078 + 0.045 * ramp(1.2, 1.45, y))
      const z = tools.reach(coat, [x, y, 0], [0, 0, 1]) + 0.002
      tools.drape(set(shop.lathe([[0.0085, 0], [0.0075, 0.004], [0.0001, 0.005]], brass, { sides: 8 }), [x, y, z], facing([0, 1, 0], [x * 2, 0, 1])), 4)
    }
  }

  // Rolled sleeves and leather bracers, a dial on the left one.
  for (const [side, sign] of SIDES) {
    const elbow = at(`lowerarm_${side}`)
    tools.drape(shop.band(join([skin, shirt]), { origin: [sign * 0.402, elbow[1], elbow[2] + 0.004], axis: [sign, 0, 0], side: [0, sign, 0], width: 0.05, gap: 0.006, thick: 0.011, count: 14, wants: p => p[0] * sign > 0.1 }, linen('c8ba9b', { seed: 7, drape: slung({ row: 0.016, deep: 0.005, seed: 7 }) })), 4)
    bracer(tools, side, { from: 0.3, to: 0.93, gap: 0.006, flare: 0.005, paint: over(leather('5b3a21', { worn: 0.8, stitch: 0.007 }), leather('2f1f14', { worn: 0.6 }), ({ y, h }) => Math.max(...[0.25, 0.75].map(place => ramp(0.0085, 0.007, Math.abs(y - place * h))))) })
  }
  const wrist = mix(at('lowerarm_l'), at('hand_l'), 0.62)
  const dial = join([
    shop.lathe([[0.0001, -0.002], [0.03, -0.002], [0.031, 0.008], [0.026, 0.011]], brass, { sides: 14 }),
    set(shop.lathe([[0.026, 0], [0.0001, 0.001]], ({ u, v }) => {
      const needle = ramp(0.05, 0.03, Math.abs(((u + 0.13) % 1) - 0.5) * v * 0.4)
      return { c: mix([0.9, 0.87, 0.78], [0.08, 0.07, 0.06], Math.max(ramp(0.7, 0.8, Math.abs(Math.sin(12 * Math.PI * u))) * ramp(0.3, 0.25, v), needle * 0)), r: 0.2, g: [0.05, 0.12, 0.13] }
    }, { sides: 14 }), [0, 0.009, 0]),
  ])
  tools.drape(set(dial, add(wrist, [0, 0.046, 0.0])), 4)

  // Belts and tools.
  const middle = join([coat, shirt, tails.mesh])
  const hide = leather('4d311c', { stitch: 0.007, worn: 0.8 })
  tools.drape(shop.band(middle, { origin: [0, waist + 0.012, -0.012], axis: [0, 1, 0], side: [0, 0, 1], width: 0.05, gap: 0.004, thick: 0.007, count: 28 }, hide), 6)
  tools.drape(shop.band(middle, { origin: [0.0, waist - 0.035, -0.012], axis: [-0.2, 1, 0], side: [0, 0, 1], width: 0.034, gap: 0.021, thick: 0.006, count: 28 }, leather('5b3a21', { stitch: 0.006, worn: 0.8, seed: 5 })), 6)
  const { at: front } = around(tools, middle, waist + 0.012, 0, 0.013)
  tools.fix(set(join([shop.box([0.062, 0.056, 0.008], brass, { round: 0.4 }), set(shop.box([0.036, 0.03, 0.01], hide), [0, 0, 0.001]), set(shop.box([0.008, 0.036, 0.013], brass), [0.004, 0, 0.001])]), front), 'pelvis')
  for (const [degrees, y, size] of [[52, -0.075, [0.08, 0.085, 0.042]], [84, -0.085, [0.06, 0.08, 0.04]], [-44, -0.05, [0.07, 0.07, 0.038]]]) {
    const { at: place, out } = around(tools, tails.mesh, waist + y, degrees, 0.018)
    tools.fix(pouch(tools, { at: place, out, size, paint: leather('6d4a2a', { stitch: 0.007, worn: 0.8, seed: degrees }), flap: leather('573619', { stitch: 0.006 }), button: brass }), 'pelvis')
  }
  const { at: right, out: aside } = around(tools, tails.mesh, waist - 0.09, -80, 0.022)
  const wrench = join([
    shop.box([0.014, 0.15, 0.007], steel, { round: 0.4 }),
    set(shop.lathe([[0.013, -0.004], [0.022, -0.004], [0.022, 0.004], [0.013, 0.004]], steel, { sides: 9 }), [0, 0.085, 0], facing([0, 1, 0], [0, 0, 1])),
  ])
  const driver = join([shop.lathe([[0.0001, -0.02], [0.011, -0.016], [0.012, 0.02], [0.006, 0.035]], wood('8a3f22'), { sides: 7 }), shop.tube([[0, 0, 0], [0, -0.09, 0]], 0.004, steel, { sides: 5 })])
  tools.fix(set(join([set(wrench, [0.012, 0.02, 0.012], facing([0, 0, 1], [0.12, 1, 0])), set(driver, [-0.022, 0.055, 0.006]), shop.box([0.07, 0.09, 0.02], leather('4d311c', { stitch: 0.006 }), { round: 0.4 })]), right, facing(aside)), 'pelvis')

  // Neckerchief.
  const scarf = shroud(tools, join([coat, shirt]), {
    center: [0, 1.4, -0.035], high: angle => 58 - 10 * Math.cos(angle), rows: 4, count: 28, gap: 0.016, limit: 0.2, collar: 0.07,
    low: angle => lerp(lerp(24, 34, 0.5 - 0.5 * Math.cos(angle)), 46, Math.abs(Math.sin(angle)) ** 1.2),
    ruffle: (angle, down) => 0.013 * bump(0.45, 0.45, down) * (0.6 + 0.6 * noise(3 * angle, 2)), paint: linen('9c3a28', { worn: 0.4, seed: 3, drape: slung({ row: 0.021, deep: 0.008, seed: 3 }) }),
  })
  tools.drape(scarf, 8)

  boots(tools, {
    trousers, top: 0.3, gap: 0.011, sole: leather('1c1511', { worn: 0.3 }), toe: over(muddy(leather('4d3524', { worn: 0.9, seed: 5 }), () => 0.7), leather('5b3a21', { worn: 0.8 }), ({ y, h }) => ramp(h * 0.62, h * 0.63, y)),
    paint: over(over(muddy(leather('5c402b', { worn: 0.8, seed: 2, drape: creases([0.88], { deep: 0.005 }) }), ({ v }) => 0.75 * ramp(0.4, 1, v)), leather('7f5833', { stitch: 0.004 }), ({ y, h }) => h < 0.15 ? 0 : Math.max(...[0.2, 0.46, 0.72].map(place => ramp(0.0105, 0.009, Math.abs(y - place * h))))), brass, ({ x, y, w, h }) => h < 0.15 ? 0 : Math.max(...[0.2, 0.46, 0.72].map(place => ramp(0.0085, 0.007, Math.max(Math.abs(y - place * h) * 0.8, Math.abs(x - w * 0.36)))))),
  })
  for (const [side] of SIDES) {
    const knee = at(`calf_${side}`)
    const cap = guard(tools, { at: add(knee, [0, 0.055, -0.012]), axis: [0, -1, 0.05], out: [0, 0, 1], long: 0.125, spread: 62, radius: v => 0.082 - 0.012 * Math.abs(2 * v - 1) ** 2, paint: over(leather('5b3a21', { stitch: 0.007, worn: 0.9 }), brass, ({ x, y, w, h }) => ramp(0.03, 0.028, Math.hypot(x - w / 2, y - h / 2))), across: 6, down: 4, thick: 0.008 })
    tools.hang(cap, () => ({ [`calf_${side}`]: 0.6, [`thigh_${side}`]: 0.4 }))
  }

  // Goggles, pushed up into the hair.
  const head = join([skin, ...tools.hair])
  const high = at('Head')[1] + 0.158
  const tilt = [0, 1, 0.12]
  tools.fix(shop.band(head, { origin: [0, high, -0.01], axis: tilt, side: [0, 0, 1], width: 0.024, gap: 0.002, thick: 0.004, count: 28 }, leather('4d311c', { stitch: 0.004, worn: 0.8 })), 'Head')
  for (const sign of [1, -1]) {
    const from = [sign * 0.033, high - 0.002, 0]
    const place = add(from, [0, 0, tools.reach(head, from, unit([sign * 0.12, 0.02, 1])) - 0.002])
    const eye = join([
      shop.lathe([[0.026, -0.012], [0.03, 0.0], [0.031, 0.014], [0.027, 0.018], [0.0235, 0.016]], brass, { sides: 14 }),
      set(shop.lathe([[0.024, 0], [0.013, 0.004], [0.0001, 0.005]], ({ x, y, v }) => ({ c: mix([0.12, 0.3, 0.34], [0.55, 0.8, 0.8], ramp(0.5, 0.9, noise(40 * x, 60 * y))), r: 0.08, g: [0.02, 0.07, 0.08] }), { sides: 12 }), [0, 0.012, 0]),
    ])
    tools.fix(set(eye, place, facing([0, 1, 0], unit([sign * 0.2, 0.12, 1]))), 'Head')
  }
  tools.fix(set(shop.box([0.02, 0.01, 0.008], brass), [0, high, tools.reach(head, [0, high, 0], [0, 0, 1]) + 0.008]), 'Head')

  // The engine on his back: a frame, a boiler, coils and three glowing valves.
  const [bx, by, bz] = [0, 1.285, -0.225]
  const pack = [
    set(shop.box([0.25, 0.3, 0.075], over(leather('553720', { stitch: 0.009, worn: 0.8 }), brass, ({ x, y, w, h }) => ramp(0.016, 0.014, Math.min(Math.hypot(x - 0.02, y - 0.02), Math.hypot(w - x - 0.02, y - 0.02), Math.hypot(x - 0.02, h - y - 0.02), Math.hypot(w - x - 0.02, h - y - 0.02)))), { round: 0.35 }), [bx, by, bz + 0.02]),
    set(shop.lathe([[0.0001, -0.155], [0.045, -0.148], [0.06, -0.125], [0.06, 0.1], [0.045, 0.13], [0.018, 0.142], [0.018, 0.165], [0.0001, 0.167]], over(copper, brass, ({ y }) => Math.max(...[0.055, 0.15, 0.25].map(place => ramp(0.011, 0.0095, Math.abs(y - place))))), { sides: 14 }), [bx - 0.052, by, bz - 0.07]),
    set(shop.box([0.085, 0.17, 0.06], brass, { round: 0.2 }), [bx + 0.068, by - 0.045, bz - 0.045]),
  ]
  for (const [i, y] of [0.075, 0.115, 0.155].entries()) {
    pack.push(set(shop.lathe([[0.016, 0], [0.016, 0.008], [0.012, 0.012], [0.0125, 0.04], [0.007, 0.05], [0.0001, 0.052]], over(brass, light('7fdcff', 0.95), ({ v }) => ramp(0.36, 0.4, v)), { sides: 8 }), [bx + 0.03 + 0.036 * i, by + 0.035, bz - 0.04 - 0.004 * y]))
  }
  const spiral = Array.from({ length: 49 }, (_, i) => [bx + 0.068 + 0.026 * Math.cos(i * 0.785), by - 0.12 + 0.0032 * i, bz - 0.095 + 0.02 * Math.sin(i * 0.785)])
  pack.push(shop.tube(spiral, 0.0042, metal('c4703a', { rough: 0.24, rust: 0.05 }), { sides: 4 }))
  pack.push(shop.tube(curve([[bx - 0.052, by + 0.16, bz - 0.07], [bx - 0.03, by + 0.21, bz - 0.06], [bx + 0.05, by + 0.2, bz - 0.05], [bx + 0.1, by + 0.09, bz - 0.05], [bx + 0.1, by + 0.03, bz - 0.05]], 14), 0.0095, copper, { sides: 6 }))
  pack.push(set(shop.lathe([[0.0001, 0], [0.024, 0], [0.025, 0.008], [0.02, 0.01], [0.0001, 0.0105]], over(brass, ({ u, v }) => ({ c: mix([0.88, 0.85, 0.75], [0.6, 0.12, 0.08], u > 0.72 && v > 0.62 && v < 0.75 ? 1 : 0), r: 0.25 }), ({ v }) => ramp(0.6, 0.62, v)), { sides: 12 }), [bx + 0.068, by + 0.012, bz - 0.076], facing([0, 1, 0], [0, 0, -1])))
  tools.fix(join(pack), 'spine_03')
  for (const sign of [1, -1]) {
    strap(tools, coat, { from: [sign * 0.115, 1.52, 0], to: [sign * 0.15, 1.12, 0], depth: 0, width: 0.032, gap: 0.004, count: 26, paint: hide })
  }

  // The gauntlet hangs on the engine with the claws down, where neither hand comes by.
  tools.arm(0, WEAPONS.guanto_voltaico, [{ on: 'spine_03', at: [-0.148, 1.066, -0.251], out: [0.141, -0.969, 0.205], up: [-0.941, -0.195, -0.277] }])
  tools.arm(1, WEAPONS.balestra_a_rampino, [{ on: 'spine_03', at: [0.09, 1.2, -0.4], out: [-0.45, 1, 0], up: [0, 0.05, -1] }])
}
