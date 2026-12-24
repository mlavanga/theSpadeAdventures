import assert from 'node:assert/strict'
import test from 'node:test'
import { creases, hanging, hooded, sleeveFolds, slung, trousersFolds, trunk } from '../lib/heroes/folds.mjs'
import { linen } from '../lib/heroes/stuff.mjs'

// Joints about as far apart as those of the heroes, in metres.
const JOINTS = {
  thigh_l: [0.1, 0.94, 0], calf_l: [0.13, 0.51, 0.01], foot_l: [0.15, 0.1, -0.04], spine_02: [0, 1.17, -0.02], upperarm_l: [0.17, 1.44, -0.05], Head: [0, 1.6, -0.03],
}
const tools = { at: name => JOINTS[name] }
const mean = values => values.reduce((sum, value) => sum + value, 0) / values.length
const rows = (low, high, count) => Array.from({ length: count }, (_, i) => low + (high - low) * i / (count - 1))

/** The middle of the left leg at a height, as [x, z]. */
const legAt = y => {
  const [from, to] = y > 0.51 ? [JOINTS.thigh_l, JOINTS.calf_l] : [JOINTS.calf_l, JOINTS.foot_l]
  const share = (from[1] - y) / (from[1] - to[1])
  return [0, 2].map(axis => from[axis] + (to[axis] - from[axis]) * share)
}

/**
 * The largest step on the closed line `at(turn)`, 0 to 1. A slope gets small when its two ends come together, a cut stays: so every
 * difference that is large between two neighbours is followed down to a millionth of the turn.
 */
function cutOn(values, at, count = 720) {
  const apart = (a, b) => Math.max(...a.map((value, i) => Math.abs(value - b[i])))
  const all = Array.from({ length: count + 1 }, (_, i) => values(at(i === count ? 0 : i / count)))
  let worst = { step: 0 }
  for (let i = 0; i < count; i++) {
    let [from, to, low, high] = [i / count, (i + 1) / count, all[i], all[i + 1]]
    if (apart(low, high) <= Math.max(0.0003, worst.step)) continue
    while (to - from > 1e-6 && apart(low, high) > 0.0003) {
      const half = (from + to) / 2
      const middle = values(at(half))
      if (apart(low, middle) > apart(middle, high)) [to, high] = [half, middle]
      else [from, low] = [half, middle]
    }
    if (apart(low, high) > worst.step) worst = { step: apart(low, high), turn: from }
  }
  return worst
}

/** Height in metres, and a hundredth of the dark: 1 cm of height counts as much as the way from light to dark. */
const look = drape => place => {
  const { h, o } = drape(place)
  return [h, 0.01 * o]
}
const circle = (turn, [x, z], [wide, deep]) => ({ x: x + wide * Math.sin(2 * Math.PI * turn), z: z + deep * Math.cos(2 * Math.PI * turn) })

/** Closed lines around the limbs, where a garment cut from the body lies. */
const LIMBS = {
  trousers: [trousersFolds(tools, { bottom: 0.33, loose: 1.25 }), [1, -1].flatMap(side => rows(0.34, 0.84, 60).map(y => turn => {
    const [x, z] = legAt(y)
    return { ...circle(turn, [side * x, z], [0.07 + 0.03 * Math.max(0, y - 0.6), 0.075]), y }
  }))],
  'seat of the trousers': [trousersFolds(tools, { bottom: 0.33, loose: 1.25 }), rows(0.865, 1.05, 20).map(y => turn => ({ ...circle(turn, [0, -0.01], [0.18, 0.12]), y }))],
  trunk: [trunk(tools, { waist: 1.04, loose: 1.3 }), rows(1.0, 1.42, 60).map(y => turn => ({ ...circle(turn, [0, -0.02], [0.15 + 0.03 * Math.sin(9 * y), 0.11]), y }))],
  sleeves: [sleeveFolds(tools, { from: 0.2, to: 0.4 }), [1, -1].flatMap(side => rows(0.2, 0.4, 40).map(x => turn => {
    const { x: up, z } = circle(turn, [JOINTS.upperarm_l[1], JOINTS.upperarm_l[2]], [0.055, 0.055])
    return { x: side * x, y: up, z }
  }))],
}
// The hood is open towards the face, so only what lies behind it is cloth.
const hoodLines = rows(1.53, 1.8, 40).map(y => turn => {
  const back = Math.PI * (0.25 + 0.5 * Math.min(2 * turn, 2 - 2 * turn))
  return { p: [0.11 * Math.cos(back), y, -0.03 - 0.12 * Math.sin(back)] }
})

test('folds go around legs, trunk, arms and neck without a cut', () => {
  for (const [name, [drape, lines]] of Object.entries(LIMBS)) {
    for (const line of lines) {
      const { step, turn } = cutOn(look(drape), line)
      const { x, y, z } = line(turn ?? 0)
      assert.ok(step < 0.0003, `${name}: a step of ${(1000 * step).toFixed(2)} mm at ${[x, y, z].map(value => value.toFixed(3))}`)
    }
  }
  for (const line of hoodLines) assert.ok(cutOn(look(hooded(tools)), line).step < 0.0003, 'hood')
})

test('the two ends of a painted piece that is sewn to a ring fit together', () => {
  const [w, h] = [0.62, 0.2]
  const place = v => turn => ({ u: turn, v, x: turn * w, y: v * h, w, h, isRound: true })
  const pieces = { scarf: slung({ row: 0.021, deep: 0.008, seed: 3 }), boot: creases([0.86, 0.5], { deep: 0.005 }), skirt: hanging({ count: 14, deep: 0.01, seed: 4 }), cape: hanging({ count: 17, seed: 9 }) }
  for (const [name, drape] of Object.entries(pieces)) {
    for (const v of rows(0.02, 0.98, 30)) {
      const { step, turn } = cutOn(look(drape), place(v))
      assert.ok(step < 0.0003, `${name}: a step of ${(1000 * step).toFixed(2)} mm at ${turn} of its turn, ${v} of its height`)
    }
  }
  // Its colour fits together as well. The threads are finer than a pixel, so they are left out.
  const paint = linen('9c3a28', { weave: 0, drape: pieces.scarf, seed: 3 })
  const ends = rows(0.02, 0.98, 60).map(v => [place(v)(0), place(v)(1 - 1e-7)].map(spot => paint(spot).c[0]))
  assert.ok(Math.max(...ends.map(([a, b]) => Math.abs(a - b))) < 0.01, 'the colour of the scarf jumps where its ends meet')
})

test('folds of trousers go around the leg without a cut behind it, where the camera of the game stands', () => {
  const [drape] = LIMBS.trousers
  const heights = Array.from({ length: 300 }, (_, i) => 0.33 + 0.4 * i / 299)
  for (const side of [1, -1]) {
    // Two places 0.2 mm apart, `across` metres beside the line that runs down the back of the leg.
    const step = across => mean(heights.map(y => {
      const [x, z] = legAt(y)
      const [one, other] = [-0.0001, 0.0001].map(more => drape({ x: side * (x + across + more), y, z: z - 0.07 }))
      return Math.abs(one.h - other.h) + 0.01 * Math.abs(one.o - other.o)
    }))
    const [cut, beside] = [step(0), Math.max(step(-0.02), step(0.02))]
    assert.ok(cut < 5 * beside, `${side > 0 ? 'left' : 'right'} leg: a step of ${(1000 * cut).toFixed(2)} mm behind the leg, ${(1000 * beside).toFixed(3)} mm beside it`)
  }
})
