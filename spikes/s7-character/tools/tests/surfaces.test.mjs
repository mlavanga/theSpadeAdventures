import assert from 'node:assert/strict'
import { readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { loadGltf, readAccessor } from '../lib/gltf.mjs'
import { sheetOfPatches, trace } from '../lib/heroes/canvas.mjs'
import { AREAS, areaOf } from '../lib/heroes/flesh.mjs'
import { FLAT, folds, hanging, together } from '../lib/heroes/folds.mjs'
import { set, workshop } from '../lib/heroes/gear.mjs'
import { comb, drawn, strand } from '../lib/heroes/hair.mjs'
import { join as joined, tidy } from '../lib/heroes/mesh.mjs'
import { netOver, surroundings } from '../lib/heroes/sky.mjs'
import { linen } from '../lib/heroes/stuff.mjs'
import { shadeGear } from '../lib/heroes/tailor.mjs'

const FOLDER = join(import.meta.dirname, '../../../../assets/characters')
const { prepared: { heroes } } = JSON.parse(readFileSync(join(import.meta.dirname, '../characters.json')))
const grey = c => 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
const mean = values => values.reduce((sum, value) => sum + value, 0) / values.length
const run = (count, make) => Array.from({ length: count }, (_, i) => make(i / (count - 1)))

/** A square of 1 m that looks up, at height `y`, from `from` to `to` in both directions. */
const square = (y, from, to) => ({
  v: [[from, from], [to, from], [to, to], [from, to]].map(([x, z]) => ({ p: [x, y, z], n: [0, 1, 0], t: [x, z], w: [] })),
  f: [[0, 2, 1], [0, 3, 2]],
})

test('it is dark below a thing that lies close, and light beside it', () => {
  const [ground, belt] = [square(0, -0.5, 0.5), square(0.01, -0.03, 0.03)]
  const open = surroundings([ground, belt])
  assert.ok(open([0, 0, 0], [0, 1, 0]) < 0.25)
  assert.ok(open([0.3, 0, 0.3], [0, 1, 0]) > 0.97)
  // The dark fades within a few centimetres beside its edge, which lies at 3 cm.
  const beside = [0.03, 0.035, 0.04, 0.05, 0.08].map(x => open([x, 0, 0], [0, 1, 0]))
  assert.ok(beside.every((value, i) => i === 0 || value > beside[i - 1]), `${beside}`)
  assert.ok(beside[0] < 0.6 && beside[1] < 0.85 && beside[4] > 0.97, `${beside}`)
  // Nothing takes light from itself.
  assert.ok(surroundings([ground])([0.1, 0, 0.1], [0, 1, 0]) === 1)
})

test('between two legs it is dark without a light spot, below a boot it does not look like a hole', () => {
  const shop = workshop(sheetOfPatches(64))
  // Both legs of the trousers, 3 mm apart, and 3 mm inside each other, as the thighs of a broad hero are in the rest pose.
  for (const gap of [0.003, -0.003]) {
    const trousers = joined([1, -1].map(side => set(shop.box([0.16, 0.6, 0.16], () => ({ c: [1, 1, 1] })), [side * (0.08 + gap / 2), 0, 0])))
    const open = surroundings([trousers], [trousers])
    const dark = run(41, share => open([gap / 2, 0, 0.06 * (2 * share - 1)], [-1, 0, 0], trousers))
    assert.ok(Math.max(...dark) < 0.2, `${1000 * gap} mm apart: ${dark.map(value => value.toFixed(2))}`)
    // A boot is another piece, and it lies around the leg.
    const boot = shop.lathe([[0.1, -0.3], [0.1, 0.3]], () => ({ c: [1, 1, 1] }), { sides: 48 })
    const leg = shop.lathe([[0.097, -0.3], [0.097, 0.3]], () => ({ c: [1, 1, 1] }), { sides: 48 })
    const covered = surroundings([leg, boot], [leg])([0.097, 0, 0], [1, 0, 0], leg)
    assert.ok(covered > 0.6, `below a boot ${covered}`)
  }
})

test('the dark is found between the corners of a large triangle, and is the same on both sides of an edge', () => {
  const [ground, belt] = [square(0, -0.5, 0.5), square(0.01, -0.03, 0.03)]
  const at = netOver(ground, surroundings([ground, belt]), 0.02)
  // The middle of the square lies on the edge that both triangles share.
  const [one, other] = [at(0, [0.5, 0.5, 0]), at(1, [0.5, 0, 0.5])]
  assert.ok(one < 0.3, `${one}`)
  assert.ok(Math.abs(one - other) < 1e-6)
  assert.ok(at(0, [1, 0, 0]) > 0.97)
})

test('a feather on an arm keeps its colours, whichever way it faces, and a pouch keeps the dark at its foot', () => {
  const patches = sheetOfPatches(256)
  const shop = workshop(patches)
  const white = () => ({ c: [1, 1, 1] })
  // The arm is a wall that ends at z = 1 cm. Both feathers lie 5 mm before it, one with its back to it. The pouch stands on it.
  const arm = shop.box([0.5, 0.3, 0.02], white)
  const feathers = [1, -1].map((out, i) => shop.feather({ at: [-0.15 + 0.1 * i, 0.06, 0.015], way: [0, -1, 0], out: [0, 0, out], long: 0.12, wide: 0.026, bend: 0 }, white))
  const pouch = set(shop.box([0.07, 0.07, 0.04], white, { round: 0.05 }), [0.12, 0, 0.03])
  const { sheet, place } = patches.finish()
  const parts = [arm, ...feathers, pouch].map(({ v, f }) => ({ f, v: v.map(corner => ({ ...corner, t: place(corner.k, corner.t) })) }))
  const gear = tidy(joined(parts))
  shadeGear(sheet, gear, surroundings([gear]))
  const opennessOf = (mesh, wants = () => true) => {
    const values = []
    trace(mesh, sheet.width, (at, corners) => { if (wants(corners)) values.push(sheet.open[at]) })
    return values.toSorted((a, b) => a - b)
  }
  const facing = feathers.map(({ v }) => Math.sign(v[0].n[2]))
  assert.deepEqual(facing.toSorted(), [-1, 1])
  for (const [i, feather] of parts.slice(1, 3).entries()) {
    const values = opennessOf(feather)
    // Its bent edges come close to the arm.
    assert.ok(values[0] > 0.5 && mean(values) > 0.9, `a feather that faces ${facing[i] < 0 ? 'the arm' : 'outside'} is open by ${mean(values)}, at least ${values[0]}`)
  }
  const sides = opennessOf(parts[3], corners => corners.every(({ n }) => Math.abs(n[2]) < 0.1))
  assert.ok(sides[0] < 0.4, `it is not dark where a pouch meets the body: ${sides[0]}`)
  assert.ok(opennessOf(parts[3], corners => corners.every(({ n }) => n[2] > 0.9))[0] > 0.9)
})

test('folds have round backs and dark, narrow valleys', () => {
  const row = folds(({ x }) => x / 0.04, () => 1, { deep: 0.006 })
  const places = run(2001, share => row({ x: 0.8 * share, y: 0 }))
  const heights = places.map(({ h }) => h)
  const [low, high] = [Math.min(...heights), Math.max(...heights)]
  assert.ok(high - low > 0.003 && high - low <= 0.0061, `${high - low}`)
  // Valleys are dark, backs are not, and no step anywhere: a step would be a scratch in the picture.
  assert.ok(mean(places.filter(({ h }) => h < low + 0.0008).map(({ o }) => o)) < 0.6)
  assert.ok(mean(places.filter(({ h }) => h > high - 0.0015).map(({ o }) => o)) > 0.9)
  for (let i = 1; i < places.length; i++) {
    assert.ok(Math.abs(places[i].h - places[i - 1].h) < 0.0012, `a step of ${places[i].h - places[i - 1].h} at ${i}`)
    assert.ok(Math.abs(places[i].o - places[i - 1].o) < 0.25)
  }
  // Slopes of cloth: steep enough to be seen, never like a wall.
  const slopes = heights.slice(1).map((h, i) => Math.abs(h - heights[i]) / 0.0004).toSorted((a, b) => a - b)
  assert.ok(slopes[Math.floor(0.5 * slopes.length)] > 0.12, 'too flat to be seen')
  assert.ok(slopes[Math.floor(0.95 * slopes.length)] < 1.6, 'too steep')
})

test('where nothing pulls, cloth has no folds, and folds of two causes add up', () => {
  assert.equal(folds(({ x }) => 30 * x, () => 0, {})({ x: 0.3, y: 1 }), FLAT)
  const [one, two] = [folds(({ x }) => 25 * x, () => 1, {}), folds(({ y }) => 25 * y, () => 1, { seed: 3 })]
  const place = { x: 0.313, y: 0.127 }
  const sum = together(one, two)(place)
  assert.ok(Math.abs(sum.h - one(place).h - two(place).h) < 1e-12)
  assert.ok(Math.abs(sum.o - one(place).o * two(place).o) < 1e-12)
})

test('a skirt hangs in folds that open towards its hem', () => {
  const drape = hanging({ count: 12, deep: 0.009 })
  const spread = v => {
    const heights = run(400, u => drape({ u, v, x: 1.2 * u, y: 0.3 * v, w: 1.2, h: 0.3 }).h)
    return Math.max(...heights) - Math.min(...heights)
  }
  assert.ok(spread(0.95) > 1.5 * spread(0.3), `${spread(0.95)} at the hem, ${spread(0.3)} above`)
})

test('linen is darker in the valley of a fold and shows its threads', () => {
  const drape = folds(({ x }) => x / 0.05, () => 1, { deep: 0.007 })
  const paint = linen('66743a', { drape })
  const spots = run(1200, share => ({ x: 0.6 * share, y: 0.31, z: 0 }))
  const [valleys, backs] = [spots.filter(spot => drape(spot).o < 0.55), spots.filter(spot => drape(spot).o > 0.97)]
  const tone = list => mean(list.map(spot => { const { c, a } = paint(spot); return grey(c) * (0.35 + 0.65 * a) }))
  assert.ok(valleys.length > 20 && backs.length > 200)
  assert.ok(tone(valleys) < 0.72 * tone(backs), `${tone(valleys)} and ${tone(backs)}`)
  const smooth = linen('66743a', {})
  const threads = run(200, share => grey(smooth({ x: 0.2 + 0.05 * share, y: 0.3, z: 0 }).c))
  assert.ok(Math.max(...threads) - Math.min(...threads) > 0.03)
})

test('single hairs: light changes across them, hardly along them, and it is dark at the root', () => {
  const size = 96
  const [upright, slanting] = [[0, 1], [Math.SQRT1_2, Math.SQRT1_2]].map(way => drawn(size, size, () => way, { thick: 1.2, reach: 14 }))
  const change = (picture, dx, dy) => mean(run(4000, share => {
    const at = 20 + Math.floor(56 * ((share * 61.7) % 1)) + size * (20 + Math.floor(56 * share))
    return Math.abs(picture[at] - picture[at + dx + size * dy])
  }))
  assert.ok(change(upright, 2, 0) > 3 * change(upright, 0, 2), `${change(upright, 2, 0)} across, ${change(upright, 0, 2)} along`)
  // A slanting step of two pixels is 2.8 pixels long, so there is more change along the hair as well.
  assert.ok(change(slanting, 2, -2) > 2 * change(slanting, 2, 2), `${change(slanting, 2, -2)} across, ${change(slanting, 2, 2)} along`)
  const tone = along => grey(strand([0.3, 0.2, 0.1], { fine: 0.5, coarse: 0.5, along }).c)
  assert.ok(tone(0.02) < 0.7 * tone(0.6), `${tone(0.02)} at the root, ${tone(0.6)} outside`)
})

test('hair is laid out so that no lock covers another and none leaves the square', () => {
  // Two bent locks and a cap, as the pack has them: small, and far from each other.
  const lock = (left, top, high, x) => {
    const rows = 8
    const v = Array.from({ length: 2 * rows }, (_, i) => {
      const down = Math.floor(i / 2) / (rows - 1)
      const bend = 0.02 * Math.sin(3 * down)
      return { p: [x + 0.02 * (i % 2), 1.7 - 0.2 * down, 0.1], n: [0, 0, 1], t: [left + bend + 0.03 * (i % 2), top + high * down], w: [] }
    })
    return { v, f: Array.from({ length: 2 * (rows - 1) }, (_, i) => i % 2 ? [i, i + 1, i + 2] : [i, i + 2, i + 1]) }
  }
  const { meshes, scale } = comb([lock(0.1, 0.1, 0.2, 0), lock(0.7, 0.5, 0.25, 0.1)], 374)
  assert.ok(scale > 0)
  const boxes = meshes.map(({ v }) => [0, 1].map(axis => [Math.min(...v.map(({ t }) => t[axis])), Math.max(...v.map(({ t }) => t[axis]))]))
  for (const box of boxes) for (const [low, high] of box) assert.ok(low >= 0 && high <= 1)
  const isApart = boxes[0].some(([low, high], axis) => high < boxes[1][axis][0] || boxes[1][axis][1] < low)
  assert.ok(isApart)
  // Straight now, with its root on top and larger than before.
  for (const { v } of meshes) {
    const [upper, lower] = [v.slice(0, 2), v.slice(-2)]
    assert.ok(upper[0].t[1] < lower[0].t[1])
    assert.ok(Math.abs(upper[0].t[0] - lower[0].t[0]) < 1e-9)
    assert.ok(lower[0].t[1] - upper[0].t[1] > 0.5)
  }
})

const flesh = file => {
  const hero = loadGltf(join(FOLDER, file))
  const { attributes, indices } = hero.json.meshes.find(({ name }) => name === 'flesh').primitives[0]
  const [places, spots] = [attributes.POSITION, attributes.TEXCOORD_0].map(accessor => readAccessor(hero, accessor))
  const index = readAccessor(hero, indices)
  return Array.from({ length: index.length / 3 }, (_, i) => [...index.subarray(3 * i, 3 * i + 3)]
    .map(corner => ({ y: places[3 * corner + 1], t: [spots[2 * corner], spots[2 * corner + 1]] })))
}

test('a painter learns where on the piece it paints, although the patch is a rectangle and the piece is not', () => {
  // A cone: 10 cm wide at the top, 40 cm at the bottom, 30 cm high. One line down the patch is one line down the cone.
  const seen = []
  const sheet = sheetOfPatches(128)
  workshop(sheet).lathe([[0.05, 0.3], [0.1, 0.2], [0.2, 0]], ({ u, v, p }) => {
    seen.push({ u, v, p })
    return { c: [1, 1, 1] }
  }, { sides: 48 })
  sheet.finish()
  assert.ok(seen.length > 1000)
  for (const { u, v, p: [x, y, z] } of seen) {
    const wide = y > 0.2 ? 0.05 + 0.5 * (0.3 - y) : 0.1 + 0.5 * (0.2 - y)
    assert.ok(y > -1e-9 && y < 0.3 + 1e-9 && Math.abs(Math.hypot(x, z) - wide) < 0.002, `${x} ${y} ${z}`)
    const turn = -Math.atan2(z, x) / (2 * Math.PI)
    assert.ok(Math.abs((turn - u + 1.5) % 1 - 0.5) < 0.002, `${turn} instead of ${u}`)
    if (v < 0.01) assert.ok(y > 0.29)
  }
})

test('hair, eyes and skin each keep to their own area in the picture of the flesh', () => {
  // Whoever draws the heroes tells them apart by this area (AREAS in flesh.mjs), so no triangle may reach from one into another.
  for (const { file } of heroes) {
    const counts = { skin: 0, hair: 0, eyes: 0 }
    for (const corners of flesh(file)) {
      const areas = new Set(corners.map(({ t }) => areaOf(t)))
      assert.equal(areas.size, 1, `${file}: a triangle lies in ${[...areas].join(' and ')}`)
      const [area] = areas
      counts[area]++
      if (area !== 'skin') assert.ok(corners.every(({ y }) => y > 1.45), `${file}: ${area} at a height of ${corners[0].y} m`)
    }
    for (const [area, count] of Object.entries(counts)) assert.ok(count > 100, `${file}: ${count} triangles of ${area}`)
  }
  assert.deepEqual(Object.keys(AREAS), ['hair', 'eyes'])
})

test('no model is larger than 1.6 MB', () => {
  for (const { file } of heroes) {
    const { size } = statSync(join(FOLDER, file))
    assert.ok(size <= 1.6e6, `${file} has ${(size / 1e6).toFixed(2)} MB`)
  }
})
