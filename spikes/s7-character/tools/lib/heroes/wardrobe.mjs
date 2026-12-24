// Pieces that several heroes wear, each cut to the body of its hero.
import { add, bump, clamp, cross, lerp, mix, mul, noise, ramp, sub, unit } from './maths.mjs'
import { facet, join, only, outline } from './mesh.mjs'
import { facing, set } from './gear.mjs'

export const SIDES = [['l', 1], ['r', -1]]

/** Boots: a shaft around the calf up to `top` and a foot with a sole. The ends of the `trousers` are drawn in below it. */
export function boots(tools, { top, gap = 0.009, cuff, paint, sole, toe, trousers }) {
  const { shop, at, skin } = tools
  const meshes = []
  trousers.v.forEach(corner => { corner.p = add(corner.p, mul(corner.n, -0.022 * ramp(top + 0.012, top - 0.012, corner.p[1]))) })
  for (const [side, sign] of SIDES) {
    const [knee, ankle, ball] = ['calf', 'foot', 'ball'].map(name => at(`${name}_${side}`))
    const wants = p => p[0] * sign > 0
    const heights = [top, top - 0.012, lerp(top, ankle[1], 0.25), lerp(top, ankle[1], 0.5), lerp(top, ankle[1], 0.75), ankle[1] + 0.045, ankle[1] + 0.008]
    const shaft = shop.sleeve(skin, heights.map((y, i) => ({
      origin: mix(knee, ankle, clamp((knee[1] - y) / (knee[1] - ankle[1]))).with(1, y), axis: [0, -1, 0], side: [0, 0, -1],
      gap: angle => gap + (i === 0 ? -0.004 : 0) + 0.004 * noise(5 * angle / 3.14, 30 * y, sign) + (i > 3 && i < 7 ? 0.004 * noise(4 * angle, 60 * y) : 0),
    })), { count: 16, wants: p => wants(p) && p[2] < ankle[2] + 0.075 }, paint)
    const heel = skin.v.filter(({ p }) => wants(p) && p[1] < 0.09).reduce((low, { p }) => Math.min(low, p[2]), 0)
    const tip = skin.v.filter(({ p }) => wants(p) && p[1] < 0.09).reduce((high, { p }) => Math.max(high, p[2]), 0)
    const lengths = [0.03, 0.1, 0.25, 0.42, 0.58, 0.72, 0.84, 0.93, 0.98]
    const rings = lengths.map(share => {
      const z = lerp(heel, tip, share)
      const origin = [ankle[0] + (ball[0] - ankle[0]) * share, 0.032, z]
      const ring = outline(skin, { origin, axis: [0, 0, 1], side: [0, -1, 0], count: 14, gap: gap * 0.9, isTight: true, wants: p => wants(p) && p[1] < 0.13 })
      return ring.map(([x, y, depth]) => [x, Math.max(y, -0.004), depth])
    })
    const close = (ring, z) => ring.map(p => add(mix(ring.reduce((sum, q) => add(sum, mul(q, 1 / ring.length)), [0, 0, 0]), p, 0.35), [0, 0, z]))
    const point = (ring, z) => close(ring, z).map((_, i, all) => mul(all.reduce(add, [0, 0, 0]), 1 / all.length))
    const [first, last] = [rings[0], rings.at(-1)]
    const foot = shop.hull([point(first, -0.014), close(first, -0.012), ...rings, close(last, 0.012), point(last, 0.015)], toe ?? paint)
    const soleRing = (lift, more) => lengths.map(share => {
      const z = lerp(heel - 0.008, tip + 0.012, share)
      const ring = rings[lengths.indexOf(share)]
      const [left, right] = [Math.min(...ring.map(p => p[0])), Math.max(...ring.map(p => p[0]))]
      const narrow = share < 0.05 || share > 0.95 ? 0.6 : 1
      const middle = (left + right) / 2
      const half = (right - left) / 2 * narrow + more
      return [[middle - half, z], [middle + half, z]].map(([x, depth]) => [x, lift, depth])
    })
    const rim = lift => {
      const pairs = soleRing(lift, 0.004)
      return [...pairs.map(([a]) => a), ...pairs.toReversed().map(([, b]) => b)]
    }
    const [low, high] = [rim(-0.016), rim(0.008)]
    const middle = low.map(() => [ankle[0], -0.016, (heel + tip) / 2])
    const bottom = facet(shop.hull([middle, low, high, high.map(p => [lerp(p[0], ankle[0], 0.2), 0.012, p[2]])], sole))
    meshes.push(shaft, foot, bottom)
    if (cuff) meshes.push(cuff({ knee, ankle, wants, sign, top }))
    tools.cover([({ p }) => top - 0.004 - p[1], ({ p }) => p[0] * sign])
  }
  const all = join(meshes)
  return tools.drape(all, 4)
}

/** A cuff around the calf that falls over the shaft of the boot. */
export const cuff = (tools, { high = 0.075, out = 0.016, paint, above = 0.012 }) => ({ knee, ankle, wants, sign, top }) => {
  const stations = [[above - 0.006, 0.004], [above, out * 0.75], [above - high * 0.5, out], [above - high, out * 1.15], [above - high + 0.004, out * 0.5]]
  return tools.shop.sleeve(tools.skin, stations.map(([y, gap]) => ({
    origin: mix(knee, ankle, clamp((knee[1] - top - y) / (knee[1] - ankle[1]))).with(1, top + y), axis: [0, -1, 0], side: [0, 0, -1],
    gap: angle => gap + 0.003 * noise(8 * angle, 40 * y, sign),
  })), { count: 18, wants }, paint)
}

/** Something around the forearm, from `from` to `to` in shares of the way from elbow to wrist. */
export function bracer(tools, side, { from, to, gap = 0.006, flare = 0, paint, count = 14, steps = 4, puff = 0 }) {
  const { shop, at, skin } = tools
  const sign = side === 'l' ? 1 : -1
  const [elbow, wrist] = [at(`lowerarm_${side}`), at(`hand_${side}`)]
  const axis = [sign, 0, 0]
  const shares = Array.from({ length: steps + 1 }, (_, i) => i / steps)
  const station = (share, more) => ({ origin: mix(elbow, wrist, lerp(from, to, share)), axis, side: [0, sign, 0], gap: gap + more + flare * (1 - share) ** 2 + puff * bump(0.5, 0.5, share) })
  const mesh = shop.sleeve(skin, [station(0, -gap - flare * 0.7), ...shares.map(share => station(share, 0)), station(1, -gap * 0.9)],
    { count, wants: p => p[0] * sign > 0.1 }, paint)
  tools.cover([({ p }) => (p[0] - mix(elbow, wrist, from)[0]) * sign, ({ p }) => (mix(elbow, wrist, to)[0] - p[0]) * sign])
  return tools.drape(mesh, 4)
}

/** A ring around the upper arm at `share` of the way from shoulder to elbow. */
export function armlet(tools, side, share, { width = 0.03, thick = 0.005, gap = 0.003, paint, bulge = 0 }) {
  const sign = side === 'l' ? 1 : -1
  const origin = mix(tools.at(`upperarm_${side}`), tools.at(`lowerarm_${side}`), share)
  return tools.drape(tools.shop.band(tools.skin, { origin, axis: [sign, 0, 0], side: [0, sign, 0], width, thick, gap, count: 14, bulge, wants: p => p[0] * sign > 0.1 }, paint), 4)
}

/** A strap in a slanting plane around the chest, from one shoulder to the other hip. */
export function strap(tools, mesh, { from, to, width = 0.045, thick = 0.005, gap = 0.004, paint, count = 30, depth = 0 }) {
  const way = unit(sub(to, from))
  const axis = unit(cross(way, [0, 0, 1]))
  const origin = add(mix(from, to, 0.5), [0, 0, depth])
  return tools.drape(tools.shop.band(mesh, { origin, axis, side: way, width, thick, gap, count }, paint), 5)
}

/**
 * Cloth that falls from the waist: rings from `top` to `bottom`, `flare(angle, share)` metres wider than the hips. Angle 0 is the
 * front, a quarter turn the left side. `from` and `to` in turns leave it open.
 */
export function skirt(tools, mesh, { top, bottom, rows = 6, count = 30, gap = 0.012, flare, paint, from = 0, to = 1, hem = () => 0, waist = 0 }) {
  const { shop, at } = tools
  const hip = at('thigh_l')
  const isOpen = to - from < 0.999
  mesh = join([mesh, tools.skin])
  const widest = outline(mesh, { origin: [0, hip[1] - 0.02, at('pelvis')[2]], axis: [0, 1, 0], side: [0, 0, 1], count: 72, isTight: true })
  const radius = (ring, turn, center) => {
    const place = ((turn % 1) + 1) % 1 * 72
    const i = Math.floor(place)
    const p = mix(ring[i % 72], ring[(i + 1) % 72], place - i)
    return Math.hypot(p[0] - center[0], p[2] - center[2])
  }
  const rings = Array.from({ length: rows + 1 }, (_, row) => {
    const down = row / rows
    const y = lerp(top, bottom, down)
    const center = [0, y, at('pelvis')[2]]
    const here = y > hip[1] - 0.02 ? outline(mesh, { origin: center, axis: [0, 1, 0], side: [0, 0, 1], count: 72, isTight: true }) : widest
    return Array.from({ length: isOpen ? count + 1 : count }, (_, i) => {
      const turn = lerp(from, to, i / count)
      const angle = 2 * Math.PI * turn
      const r = Math.max(radius(here, turn, center), y < hip[1] + 0.05 ? radius(widest, turn, center) * ramp(hip[1] + 0.05, hip[1] - 0.02, y) : 0)
        + gap + waist * (1 - down) + flare(angle, down)
      return [center[0] + r * Math.sin(angle), y + hem(angle, down), center[2] + r * Math.cos(angle)]
    }).toReversed()
  })
  const mesh_ = shop.hull(rings, paint, { isOpen })
  const legs = ({ p }) => {
    const down = clamp((top - p[1]) / (top - bottom))
    const swing = ramp(hip[1] + 0.04, hip[1] - 0.16, p[1]) * 0.96
    const left = ramp(-0.07, 0.07, p[0])
    return { pelvis: 1 - swing - 0.35 * (1 - ramp(0, 0.12, down)) * (1 - swing), spine_01: 0.35 * (1 - ramp(0, 0.12, down)) * (1 - swing), thigh_l: swing * left, thigh_r: swing * (1 - left) }
  }
  // Behind, the cloth can hang on joints of its own that the program lets swing. The sides go with the legs as before.
  const free = share => {
    const z = at('pelvis')[2]
    const tail = tools.tail('back', 'pelvis', [0, 1, 2, 3].map(i => [0, lerp(top - 0.03, bottom, i / 3), z - 0.115]))
    return corner => {
      const [x, , depth] = corner.p
      const behind = share * ramp(1.35, 0.5, Math.atan2(Math.abs(x), z - depth))
      const { pelvis: held, ...loose } = tail(corner)
      const scaled = (weights, by) => Object.entries(weights).map(([name, weight]) => [name, weight * by])
      return Object.fromEntries([...scaled(legs(corner), 1 - behind * (1 - held)), ...scaled(loose, behind)])
    }
  }
  // What is worn below is drawn in a little, so that no movement pushes it through.
  const tuck = below => below.v.forEach(corner => {
    const { p: [x, y, z], n } = corner
    const turn = (Math.atan2(x, z - at('pelvis')[2]) / (2 * Math.PI) + 1) % 1
    const covered = isOpen ? ramp(from + 0.01, from + 0.06, turn) * ramp(to - 0.01, to - 0.06, turn) : 1
    corner.p = add(corner.p, mul(n, -0.03 * covered * ramp(bottom + 0.02, bottom + 0.1, y) * ramp(top + 0.02, top - 0.03, y)))
  })
  return { mesh: mesh_, legs, free, tuck }
}

/** A place on the outside of a mesh at height `y`, `degrees` to the left of the front, and the direction out of it. */
export function around(tools, mesh, y, degrees, depth = 0) {
  const angle = degrees * Math.PI / 180
  const out = [Math.sin(angle), 0, Math.cos(angle)]
  const center = [0, y, tools.at('spine_01')[2]]
  return { at: add(center, mul(out, tools.reach(mesh, center, out) + depth)), out }
}

/** A stiff plate over a limb: `axis` along it, `out` where its middle points. Angles in degrees, `radius(share)` around the limb. */
export function guard(tools, { at, axis, out, long, spread, radius, thick = 0.006, paint, across = 7, down = 4, edge = 0 }) {
  const z = unit(out)
  const y = unit(axis)
  const x = cross(z, y)
  const wide = 2 * radius(0.5) * spread * Math.PI / 180
  return tools.shop.plate((u, v) => {
    const angle = lerp(-spread, spread, u) * Math.PI / 180
    const r = radius(v) + edge * Math.abs(2 * u - 1) ** 3
    return add(at, add(mul(y, long * (v + 0.12 * bump(0.5, 0.5, u) * (v - 0.5))), add(mul(z, r * Math.cos(angle)), mul(x, r * Math.sin(angle)))))
  }, { across, down, thick, paint, w: wide, h: long })
}

/** A small bag on the belt. `out` points away from the body. */
export function pouch(tools, { at, out, size = [0.075, 0.085, 0.04], paint, flap, button }) {
  const { shop } = tools
  const [w, h, d] = size
  const body = shop.box(size, paint, { round: 0.45 })
  const lid = set(shop.box([w * 1.06, h * 0.5, d * 1.12], flap ?? paint, { round: 0.4 }), [0, h * 0.27, 0.002])
  const knob = set(shop.lathe([[0.0001, 0.006], [0.007, 0.004], [0.008, 0]].toReversed(), button, { sides: 7 }), [0, h * 0.08, d * 0.56], facing([0, 1, 0], [0, 0, 1]))
  return set(join([body, lid, knob]), at, facing(out))
}

/** A hood that is drawn up: arches from the brow to the nape, open towards the face. */
export function hood(tools, { paint, inside, color = 0 }) {
  const { shop, at } = tools
  const head = at('Head')
  const top = head[1] + 0.232
  // depth, half width, crown, forward lean of the crown, how far the sides reach down
  const arches = [
    [0.052, 0.088, top - 0.004, 0.034, 0.0], [0.066, 0.1, top + 0.01, 0.038, 0.0], [0.06, 0.106, top + 0.016, 0.034, 0.0], [0.03, 0.112, top + 0.024, 0.016, 0.0],
    [-0.02, 0.116, top + 0.028, 0.0, 0.0], [-0.07, 0.114, top + 0.018, -0.008, 0.0], [-0.115, 0.1, top - 0.012, -0.016, 0.005], [-0.148, 0.072, top - 0.05, -0.022, 0.012],
    [-0.17, 0.038, top - 0.088, -0.03, 0.02], [-0.18, 0, top - 0.112, -0.034, 0.03],
  ]
  const base = head[1] - 0.075
  const count = 18
  const rings = arches.map(([z, half, crown, lean, lift], row) => Array.from({ length: count + 1 }, (_, i) => {
    const u = i / count
    const angle = lerp(-1, 1, u)
    const bow = clamp(Math.abs(angle) / 0.62)
    const isSide = Math.abs(angle) > 0.62
    const drop = isSide ? (Math.abs(angle) - 0.62) / 0.38 : 0
    const shoulder = crown - 0.105 + (row > 6 ? (row - 6) * 0.012 : 0)
    const x = Math.sign(angle) * half * (isSide ? lerp(1, row < 4 ? 0.86 : 0.8, drop) : Math.sin(bow * Math.PI / 2) ** 0.85)
    const y = isSide ? lerp(shoulder, base + lift, drop) : shoulder + (crown - shoulder) * Math.cos(bow * Math.PI / 2) ** 0.8
    const face = lean * ramp(base, crown, y) - (row < 4 ? 0.028 * bump(base + 0.1, 0.12, y) : 0)
    const fold = row > 2 ? 0.004 * (noise(9 * x + 3, 26 * y, 14 * z) - 0.5) * 2 : 0
    return [x * (1 + fold * 6), y, head[2] + z + face + 0.02 * drop * (row < 5 ? -1 : 0.2)]
  }))
  return tools.hang(shop.hull(rings, paint, { isOpen: true }), ({ p }) => {
    const up = ramp(base + 0.0, base + 0.115, p[1])
    return { Head: up, neck_01: (1 - up) * 0.55, spine_03: (1 - up) * 0.45 }
  })
}

/** Cloth or fur that lies around the neck on the shoulders. `low(angle)` is how far down it hangs, as an elevation in degrees. */
export function shroud(tools, mesh, { center, high = () => 72, low, rows = 5, count = 32, gap = 0.012, paint, ruffle = () => 0, limit = 0.34, collar = 0.075 }) {
  const { shop, reach } = tools
  const throat = tools.at('neck_01')[1] + 0.03
  mesh = join([mesh, only(tools.skin, corners => corners.every(({ p }) => p[1] < throat))])
  const rings = Array.from({ length: rows + 2 }, (_, row) => Array.from({ length: count }, (_, i) => {
    const angle = 2 * Math.PI * i / count
    const share = clamp((row - 1) / rows)
    const elevation = lerp(high(angle), low(angle), share) * Math.PI / 180
    const way = [Math.sin(angle) * Math.cos(elevation), Math.sin(elevation), Math.cos(angle) * Math.cos(elevation)]
    const far = Math.min(limit, reach(mesh, center, way))
    if (row === 0) return add(center, [Math.sin(angle) * collar, far * way[1] + 0.014, Math.cos(angle) * collar])
    return add(center, mul(way, far + gap * (0.6 + 0.4 * share) + ruffle(angle, share)))
  }).toReversed())
  return shop.hull(rings, paint)
}
