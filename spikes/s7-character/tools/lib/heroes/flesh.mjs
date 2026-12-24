// One picture for skin, hair and eyes. Legs and belly are always dressed, so hair and eyes take their room in the picture. The soles
// lie just left of the hair: a runner shows them to the player.
//
// WHERE WHAT LIES in the three pictures of `flesh` (colour, relief, gloss), as shares of the width u and the height v, for every hero.
// Whoever draws the heroes tells hair from skin by this area, and tests/surfaces.test.mjs keeps it true in the files:
//
//   hair, beard, brows, lashes   u 0.3477 to 0.7129   v 0.5586 to 0.9238   (pixels 356 to 730 and 572 to 946 of 1024)
//   eyes                         u 0.0117 to 0.1367   v 0.8594 to 0.9844   (pixels 12 to 140 and 880 to 1008 of 1024)
//   skin                         all the rest
//
// No cloth and no metal lies in this picture. Cloth that is cut from the body has the mesh and the pictures `cloth`, whatever is built
// (skirts, hoods, belts, boots, armour, weapons, and the braids of Ambra) has `kit`. There is no fixed area for metal in `kit`: the
// blue channel of `kit_gloss` is 1 where it is metal and 0 elsewhere. In all three gloss pictures green is the roughness and red how
// open the place is: 1 in the open, near 0 under a belt. The same dark is already in the colours.
import { decodePng } from '../image.mjs'
import { blend, canvas, trace } from './canvas.mjs'
import { groom, lay } from './hair.mjs'
import { add, clamp, clouds, lerp, noise, ramp } from './maths.mjs'
import { inShade } from './sky.mjs'

const SIZE = 1024
export const HAIR = { left: 356, top: 572, size: 374 }
const EYES = { left: 12, top: 880, size: 128 }
export const AREAS = { hair: HAIR, eyes: EYES }

/** What lies at a place of the picture: `hair`, `eyes` or `skin`. */
export const areaOf = spot => Object.keys(AREAS).find(name => {
  const { left, top, size } = AREAS[name]
  return [left, top].every((from, axis) => spot[axis] * SIZE >= from && spot[axis] * SIZE <= from + size)
}) ?? 'skin'

/** Light goes through skin, so its dark is red. */
const RED = [0.42, 0.2, 0.16]

const known = new WeakMap()
/** Pictures of the pack are used for several heroes. */
export function decoded(bytes) {
  if (!known.has(bytes)) known.set(bytes, decodePng(bytes))
  return known.get(bytes)
}

/** Averages the part of a picture that lies under one pixel of the smaller copy. */
function sampler({ width, height, channels, data }, size) {
  const step = width / size
  const count = Math.max(1, Math.round(step))
  return (x, y) => {
    const sum = [0, 0, 0]
    for (let j = 0; j < count; j++) {
      for (let i = 0; i < count; i++) {
        const [a, b] = [Math.floor((x + (i + 0.5) / count) * step), Math.floor((y + (j + 0.5) / count) * step)]
        const at = ((b % height) * width + (a % width)) * channels
        for (let c = 0; c < 3; c++) sum[c] += data[at + (channels < 3 ? 0 : c)]
      }
    }
    return sum.map(value => value / (255 * count * count))
  }
}

const far = (p, q) => Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2])

/**
 * Skin of one even colour looks like plastic: it is spotted a little, redder where the blood is near, and shines where it is oily.
 * `marks` are places of the body: the left eye, and the knuckles and elbows of both sides.
 * @returns the colour, how rough it is compared with the skin of the pack, and its height in metres
 */
function alive([x, y, z], color, { eye, knuckles, elbows }) {
  const side = Math.abs(x)
  const [across, up] = [side - eye[0], y - eye[1]]
  const front = ramp(eye[2] - 0.05, eye[2] - 0.015, z)
  const cheek = front * ramp(0.03, 0.006, Math.hypot(across - 0.012, 1.15 * (up + 0.034)))
  const nose = front * ramp(0.02, 0.007, Math.hypot(side, 0.8 * (up + 0.034)))
  const ear = ramp(eye[0] + 0.034, eye[0] + 0.044, side) * ramp(0.05, 0.035, Math.abs(up + 0.012)) * ramp(eye[2] - 0.03, eye[2] - 0.045, z)
  const joints = side > 0.3 ? Math.max(...knuckles.map(at => ramp(0.017, 0.005, far([side, y, z], at))), ...elbows.map(at => 0.8 * ramp(0.06, 0.025, far([side, y, z], at)))) : 0
  const patches = 0.45 * ramp(0.52, 0.75, clouds(9 * x + 4, 9 * y, 9 * z, 3))
  const blood = clamp(Math.max(0.75 * cheek, 0.5 * nose, 0.65 * ear, 0.8 * joints, 0.3 * ramp(0.66, 0.74, side)) + patches)
  const spots = 0.92 + 0.16 * clouds(26 * x, 26 * y, 26 * z, 4)
  const pores = noise(430 * x, 430 * y, 430 * z)
  const brow = front * ramp(0.05, 0.015, Math.hypot(0.7 * side, up - 0.045))
  const bridge = front * ramp(0.011, 0.004, side) * ramp(0.045, 0.02, Math.abs(up + 0.015))
  return {
    c: color.map((value, i) => value * spots * (0.965 + 0.07 * pores) * lerp(1, [1.07, 0.89, 0.87][i], blood)),
    oil: Math.max(0.75 * brow, bridge, 0.5 * cheek), h: 0.00016 * pores,
  }
}

/** Where eyes, knuckles and elbows of this body are, seen on its left side. `at` gives the place of a joint. */
export function marksOf(eyes, at) {
  const left = eyes.v.filter(({ p }) => p[0] > 0)
  const eye = left.reduce((sum, { p }) => add(sum, p.map(value => value / left.length)), [0, 0, 0])
  const fingers = ['index', 'middle', 'ring', 'pinky'].flatMap(name => [1, 2, 3].map(i => `${name}_0${i}_l`))
  // Knuckles are red on the back of the hand: the joint lies a little below it.
  return { eye, knuckles: fingers.map(name => add(at(name), [0, 0.008, 0])), elbows: [add(at('lowerarm_l'), [0, 0, -0.035])] }
}

/**
 * @param parts the meshes `skin`, `eyes`, `brows` and `hair` (both as `comb` laid them out) and `open(mesh)`, which gives the openness of
 *   a place on one of them as `netOver` does
 * @param look { tint, hairColor, iris, thin, short, grow, paint(corner, colour) } `tint` multiplies the skin; `thin`, `short` and
 *   `grow` go to `groom` of hair.mjs
 * @returns the painted sheet, its relief, and the mesh with all its parts, each at its own place in the picture
 */
export function paintFlesh({ skin, skinRelief, skinGloss, hair: _, hairRelief, eyes }, parts, { tint, hairColor, iris = [1, 1, 1], paint, thin, short, grow = away }, marks) {
  const sheet = canvas(SIZE)
  const relief = new Float32Array(3 * SIZE * SIZE)
  const [color, normal, gloss] = [skin, skinRelief, skinGloss].map(bytes => sampler(decoded(bytes), SIZE))
  for (let at = 0; at < SIZE * SIZE; at++) {
    const [x, y] = [at % SIZE, Math.floor(at / SIZE)]
    const [c, n] = [color(x, y), normal(x, y)]
    const grey = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
    for (let i = 0; i < 3; i++) {
      sheet.color[3 * at + i] = clamp((grey + (c[i] - grey) * 0.9) * tint[i])
      relief[3 * at + i] = 2 * n[i] - 1
    }
    sheet.rough[at] = 0.56 + 0.3 * gloss(x, y)[1]
  }
  // Pixels at the edge of two triangles are painted twice, always on the same ground.
  const [ground, gloss0] = [Float32Array.from(sheet.color), Float32Array.from(sheet.rough)]
  const plain = Float32Array.from(sheet.color)
  const openSkin = parts.open(parts.skin)
  trace(parts.skin, SIZE, (at, corners, shares, metres, index) => {
    const place = { p: blend(corners, shares, 'o'), n: blend(corners, shares, 'n'), t: blend(corners, shares, 't') }
    const { c, oil, h } = alive(place.p, [...ground.subarray(3 * at, 3 * at + 3)], marks)
    const after = paint ? paint(place, c) : c
    const open = openSkin(index, shares)
    const shaded = inShade(after, open, RED)
    for (let i = 0; i < 3; i++) {
      plain[3 * at + i] = after[i]
      sheet.color[3 * at + i] = shaded[i]
    }
    sheet.lift[at] = h
    sheet.metres[at] = metres
    sheet.covered[at] = 1
    sheet.open[at] = open
    sheet.rough[at] = gloss0[at] - 0.24 * oil
  })

  // Hair that ends on the skin has the colour of that skin at its rim.
  const scalp = parts.skin.v.filter(({ p }) => p[1] > marks.eye[1] - 0.25)
  const bare = p => {
    let [nearest, least] = [scalp[0], Infinity]
    for (const corner of scalp) {
      const distance = far(corner.p, p)
      if (distance < least) [nearest, least] = [corner, distance]
    }
    const [x, y] = nearest.t.map(share => Math.min(SIZE - 1, Math.max(0, Math.round(share * SIZE - 0.5))))
    return [...plain.subarray(3 * (y * SIZE + x), 3 * (y * SIZE + x) + 3)]
  }
  const { width, height, channels, data } = decoded(hairRelief)
  const old = ([u, v]) => {
    const at = channels * ((Math.floor(v * height) % height) * width + Math.floor(u * width) % width)
    return [0, 1, 2].map(i => data[at + i] / 127.5 - 1)
  }
  const [brows, hair] = [parts.brows, parts.hair].map(mesh => ({ f: mesh.f, v: mesh.v.map(corner => ({ ...corner, t: into(HAIR, corner.t) })) }))
  lay(sheet, relief, HAIR, hairColor)
  groom(sheet, relief, HAIR, brows, { color: hairColor, bare, old, thin: 0.0018, grow: ([x]) => [Math.sign(x), 0.3, -0.4] })
  groom(sheet, relief, HAIR, hair, { color: hairColor, bare, old, thin, short, grow })

  const eye = sampler(decoded(eyes), EYES.size)
  for (let y = 0; y < EYES.size; y++) {
    for (let x = 0; x < EYES.size; x++) {
      const at = (EYES.top + y) * SIZE + EYES.left + x
      const isIris = Math.hypot(x / EYES.size - 0.5, y / EYES.size - 0.5) < 0.115
      const c = eye(x, y)
      for (let i = 0; i < 3; i++) {
        sheet.color[3 * at + i] = isIris ? clamp(c[i] * iris[i]) : c[i]
        relief[3 * at + i] = i === 2 ? 1 : 0
      }
      sheet.rough[at] = 0.16
      sheet.covered[at] = 0
    }
  }
  const balls = { f: parts.eyes.f, v: parts.eyes.v.map(corner => ({ ...corner, t: into(EYES, corner.t) })) }
  // Both eyes share one picture, and so do locks that are copies of each other: the lighter one counts.
  for (const mesh of [balls, brows, hair]) {
    const open = parts.open(mesh)
    const lightest = new Map()
    trace(mesh, SIZE, (at, corners, shares, _, index) => lightest.set(at, Math.max(lightest.get(at) ?? 0, open(index, shares))))
    for (const [at, value] of lightest) {
      const shaded = inShade([...sheet.color.subarray(3 * at, 3 * at + 3)], value)
      for (let i = 0; i < 3; i++) sheet.color[3 * at + i] = shaded[i]
      sheet.open[at] = value
    }
  }
  return { sheet, relief: at => [relief[3 * at], relief[3 * at + 1], relief[3 * at + 2]], meshes: [parts.skin, balls, brows, hair] }
}

/** Hair of one piece grows away from the crown of the head. */
const away = ([x, y, z]) => [x, y - 1.86, z + 0.05]
const into = ({ left, top, size }, [u, v]) => [(left + 0.5 + clamp(u) * (size - 1)) / SIZE, (top + 0.5 + clamp(v) * (size - 1)) / SIZE]

/** The packs let a second eye use the picture next to the first one: brings every eye back into the picture. */
export function eyesInPicture(mesh) {
  const v = mesh.v.map(corner => ({ ...corner }))
  for (const side of [1, -1]) {
    const own = v.filter(({ p }) => p[0] * side > 0)
    const shift = Math.floor(own.reduce((sum, { t }) => sum + t[0], 0) / own.length)
    for (const corner of own) corner.t = [corner.t[0] - shift, corner.t[1]]
  }
  return { v, f: mesh.f.filter(face => face.some(i => mesh.v[i].n[2] > -0.1)) }
}
