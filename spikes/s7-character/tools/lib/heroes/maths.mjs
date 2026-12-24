// Vectors, turns and noise for the tailoring of the heroes. Turns are [x, y, z, w].

export const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
export const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
export const mul = (a, s) => [a[0] * s, a[1] * s, a[2] * s]
export const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
export const length = a => Math.sqrt(dot(a, a))
export const distance = (a, b) => length(sub(a, b))
export const unit = a => mul(a, 1 / (length(a) || 1))
export const mix = (a, b, t) => a.map((x, i) => x + (b[i] - x) * t)
export const lerp = (a, b, t) => a + (b - a) * t
export const clamp = (x, low = 0, high = 1) => Math.min(high, Math.max(low, x))
/** Goes softly from 0 at `a` to 1 at `b`; `a` may be the larger one. */
export const ramp = (a, b, x) => {
  const t = clamp((x - a) / (b - a))
  return t * t * (3 - 2 * t)
}
/** 1 at `at`, 0 from `width` away. */
export const bump = (at, width, x) => ramp(at - width, at, x) * ramp(at + width, at, x)

export const turnTimes = ([x, y, z, w], [a, b, c, d]) => [
  w * a + x * d + y * c - z * b, w * b - x * c + y * d + z * a, w * c + x * b - y * a + z * d, w * d - x * a - y * b - z * c,
]
export const inverse = ([x, y, z, w]) => [-x, -y, -z, w]
export const rotate = (turn, p) => turnTimes(turnTimes(turn, [...p, 0]), inverse(turn)).slice(0, 3)
export const turnUnit = turn => {
  const size = Math.sqrt(turn.reduce((sum, part) => sum + part * part, 0))
  return turn.map(part => part / size)
}
/** Turn by degrees around an axis. */
export const around = (axis, degrees) => {
  const half = degrees * Math.PI / 360
  return [...mul(unit(axis), Math.sin(half)), Math.cos(half)]
}
/** The shortest turn from one direction to another. */
export const between = (from, to) => {
  const [a, b] = [unit(from), unit(to)]
  const d = dot(a, b)
  if (d < -0.999999) return around(Math.abs(a[0]) < 0.9 ? cross(a, [1, 0, 0]) : cross(a, [0, 1, 0]), 180)
  return turnUnit([...cross(a, b), 1 + d])
}

const hash = (x, y, z) => {
  let h = Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(z, 1274126177) | 0
  h = Math.imul(h ^ (h >>> 13), 1103515245)
  h = Math.imul(h ^ (h >>> 16), 1540483477)
  return ((h ^ (h >>> 15)) >>> 0) / 4294967296
}
/** Smooth noise from 0 to 1 with one bump per unit. */
export function noise(x, y = 0, z = 0) {
  const [i, j, k] = [Math.floor(x), Math.floor(y), Math.floor(z)]
  const soft = t => t * t * (3 - 2 * t)
  const [u, v, w] = [soft(x - i), soft(y - j), soft(z - k)]
  const row = (b, c) => lerp(hash(i, j + b, k + c), hash(i + 1, j + b, k + c), u)
  return lerp(lerp(row(0, 0), row(1, 0), v), lerp(row(0, 1), row(1, 1), v), w)
}
/** Several layers of noise, each twice as fine and half as strong. */
export function clouds(x, y = 0, z = 0, layers = 4) {
  let [sum, share, total] = [0, 1, 0]
  for (let i = 0; i < layers; i++) {
    sum += share * noise(x + 17 * i, y + 31 * i, z + 7 * i)
    total += share
    share /= 2
    x *= 2
    y *= 2
    z *= 2
  }
  return sum / total
}
