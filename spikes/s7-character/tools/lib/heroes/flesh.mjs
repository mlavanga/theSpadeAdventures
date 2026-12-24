// One picture for skin, hair and eyes. Legs and belly are always dressed, so hair and eyes take their room in the picture. The soles
// lie just left of the hair: a runner shows them to the player.
import { decodePng } from '../image.mjs'
import { canvas } from './canvas.mjs'
import { clamp, clouds, lerp, ramp } from './maths.mjs'
import { blend, trace } from './canvas.mjs'

const SIZE = 1024
export const HAIR = { left: 356, top: 572, size: 374 }
const EYES = { left: 12, top: 880, size: 128 }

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

/** Skin of one even colour looks like plastic: it is spotted a little, and redder where the blood is near. */
function alive([x, y, z], color) {
  const spots = 0.93 + 0.14 * clouds(26 * x, 26 * y, 26 * z, 4)
  const side = Math.abs(x)
  const face = ramp(0.03, 0.07, z) * ramp(0.02, 0.011, Math.abs(y - 1.645)) * Math.max(ramp(0.028, 0.012, Math.abs(side - 0.045)), ramp(0.014, 0.004, side))
  const hands = 0.7 * ramp(0.66, 0.74, side)
  const blood = clamp(0.8 * face + hands + 0.5 * ramp(0.55, 0.75, clouds(9 * x + 4, 9 * y, 9 * z, 3)))
  return color.map((value, i) => value * spots * lerp(1, [1.07, 0.93, 0.92][i], blood))
}

/**
 * @param look { tint, hair, paint(corner, colour) } `tint` multiplies the skin, `hair` is the colour of the hair
 * @returns the pictures and `place(kind, t)`, which moves a place in the pictures of the pack to this one
 */
export function paintFlesh({ skin, skinRelief, skinGloss, hair, hairRelief, eyes }, mesh, { tint, hairColor, iris = [1, 1, 1], paint }) {
  const sheet = canvas(SIZE)
  const relief = new Float32Array(3 * SIZE * SIZE)
  const fill = ({ left, top, size }, color, normal, rough) => {
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        const at = (top + y) * SIZE + left + x
        const [c, n] = [color(x, y), normal(x, y)]
        for (let i = 0; i < 3; i++) {
          sheet.color[3 * at + i] = c[i]
          relief[3 * at + i] = 2 * n[i] - 1
        }
        sheet.rough[at] = rough(x, y)
      }
    }
  }
  const [color, normal, gloss] = [skin, skinRelief, skinGloss].map(bytes => sampler(decoded(bytes), SIZE))
  fill({ left: 0, top: 0, size: SIZE }, (x, y) => {
    const c = color(x, y)
    const grey = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
    return c.map((value, i) => clamp((grey + (value - grey) * 0.9) * tint[i]))
  }, normal, (x, y) => 0.56 + 0.3 * gloss(x, y)[1])
  // Pixels at the edge of two triangles are painted twice, always on the same ground.
  const ground = Float32Array.from(sheet.color)
  trace(mesh, SIZE, (at, corners, shares) => {
    const place = { p: blend(corners, shares, 'o'), n: blend(corners, shares, 'n'), t: blend(corners, shares, 't') }
    const bare = alive(place.p, [...ground.subarray(3 * at, 3 * at + 3)])
    const after = paint ? paint(place, bare) : bare
    for (let i = 0; i < 3; i++) sheet.color[3 * at + i] = after[i]
  })
  const [strand, bend] = [hair, hairRelief].map(bytes => sampler(decoded(bytes), HAIR.size))
  fill(HAIR, (x, y) => {
    const c = strand(x, y)
    const light = clamp((0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2] - 0.28) * 2.1)
    return hairColor.map(value => clamp(value * (0.45 + 0.95 * light) + 0.05 * light * light))
  }, bend, () => 0.74)
  const eye = sampler(decoded(eyes), EYES.size)
  fill(EYES, (x, y) => {
    const c = eye(x, y)
    const isIris = Math.hypot(x / EYES.size - 0.5, y / EYES.size - 0.5) < 0.115
    return isIris ? c.map((value, i) => clamp(value * iris[i])) : c
  }, () => [0.5, 0.5, 1], () => 0.16)
  const into = ({ left, top, size }, [u, v]) => [(left + 0.5 + clamp(u) * (size - 1)) / SIZE, (top + 0.5 + clamp(v) * (size - 1)) / SIZE]
  return {
    sheet,
    relief: at => [relief[3 * at], relief[3 * at + 1], relief[3 * at + 2]],
    place: (kind, t) => kind === 'hair' ? into(HAIR, t) : kind === 'eyes' ? into(EYES, t) : t,
  }
}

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
