// Movements for the program: the clips that it names, 30 poses a second, as whole numbers, so a file is small and read at once.
//
// Layout, little endian: "TSCLIPS1", the length of the head (u32), the head as JSON padded with spaces to a multiple of 4, then
// for every clip and pose the place of the hips (3 × i16, in units of `step` metres) and the turn of each joint (4 × i16,
// x y z w, in units of 1/32767).
import { readAccessor } from '../gltf.mjs'

const RATE = 30
const STEP = 1 / 8192
const HIPS = 'pelvis'

/** @param fitted clips for one body as `prepareClips` returns them, loaded again */
export function packClips(fitted, wanted) {
  const { nodes, animations } = fitted.json
  const joints = []
  const visit = ({ name, children = [] }) => {
    if (!name.includes('leaf')) joints.push(name)
    children.forEach(child => visit(nodes[child]))
  }
  visit(nodes.find(({ name }) => name === HIPS))
  const data = []
  const clips = wanted.map(name => {
    const animation = animations.find(clip => clip.name === name)
    if (!animation) throw new Error(`the library has no clip ${name}`)
    const track = (joint, path) => {
      const channel = animation.channels.find(({ target }) => nodes[target.node].name === joint && target.path === path)
      if (!channel) return undefined
      const { input, output } = animation.samplers[channel.sampler]
      return { times: readAccessor(fitted, input), values: readAccessor(fitted, output), size: path === 'rotation' ? 4 : 3 }
    }
    const tracks = joints.map(joint => track(joint, 'rotation') ?? still(nodes.find(node => node.name === joint).rotation ?? [0, 0, 0, 1]))
    const hips = track(HIPS, 'translation')
    const end = Math.max(...[hips, ...tracks].map(({ times }) => times.at(-1)))
    const poses = Math.max(2, Math.round(end * RATE) + 1)
    let before = null
    for (let pose = 0; pose < poses; pose++) {
      const seconds = pose / RATE
      data.push(...at(hips, seconds).map(metres => whole(metres / STEP)))
      const turns = tracks.map(turn => at(turn, seconds))
      // Neighbouring poses lie on the same side, so the program can blend them without looking.
      if (before) turns.forEach((turn, i) => { if (turn.reduce((sum, part, k) => sum + part * before[i][k], 0) < 0) turns[i] = turn.map(part => -part) })
      for (const turn of turns) data.push(...turn.map(part => whole(part * 32767)))
      before = turns
    }
    return { name, poses }
  })
  const head = JSON.stringify({ rate: RATE, step: STEP, joints, clips })
  const text = Buffer.from(head.padEnd(Math.ceil(head.length / 4) * 4))
  const size = Buffer.alloc(4)
  size.writeUInt32LE(text.length)
  const numbers = Buffer.alloc(2 * data.length)
  data.forEach((value, i) => numbers.writeInt16LE(value, 2 * i))
  return Buffer.concat([Buffer.from('TSCLIPS1'), size, text, numbers])
}

const still = turn => ({ times: [0], values: turn, size: 4 })
const whole = value => {
  const rounded = Math.round(value)
  if (rounded < -32768 || rounded > 32767) throw new Error(`${value} is out of range`)
  return rounded
}

function at({ times, values, size }, seconds) {
  let next = times.findIndex(time => time >= seconds - 1e-5)
  if (next < 0) next = times.length - 1
  const last = Math.max(0, next - 1)
  const share = next === last ? 0 : Math.min(1, Math.max(0, (seconds - times[last]) / (times[next] - times[last])))
  const [a, b] = [last, next].map(key => [...values.slice(key * size, (key + 1) * size)])
  const side = size === 4 && a.reduce((sum, part, i) => sum + part * b[i], 0) < 0 ? -1 : 1
  const mixed = a.map((part, i) => part + share * (side * b[i] - part))
  if (size === 3) return mixed
  const length = Math.sqrt(mixed.reduce((sum, part) => sum + part * part, 0))
  return mixed.map(part => part / length)
}
