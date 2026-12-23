// Two small rigs that differ like the body and the animation library do: other lengths, another rest pose, another root.
import { readAccessor } from '../lib/gltf.mjs'
import { RIG } from './helpers.mjs'

const HALF = Math.SQRT1_2
const DOWN = [0, 0, 1, 0]
export const multiply = ([x, y, z, w], [a, b, c, d]) =>
  [w * a + x * d + y * c - z * b, w * b - x * c + y * d + z * a, w * c + x * b - y * a + z * d, w * d - x * a - y * b - z * c]
export const invert = ([x, y, z, w]) => [-x, -y, -z, w]

/** Two legs of one piece: the hip joints sit `width` from the middle and `above` the hips, the ankles `length` below. */
const legs = (width, above, length) => ['l', 'r'].flatMap((side, index) => [
  { name: `thigh_${side}`, parent: 'pelvis', translation: [index ? -width : width, above, 0], rotation: DOWN },
  { name: `foot_${side}`, parent: `thigh_${side}`, translation: [0, length, 0], rotation: DOWN },
])

// The body stands on ankles at 0.9 + 0.02 - 0.8 = 0.12, the library's rig on 0.8 + 0.05 - 0.7 = 0.15.
export const BODY = [...RIG.filter(({ name }) => name !== 'thigh'), ...legs(0.11, 0.02, 0.8)]

// The library's rig: the same joints with other lengths, another rest pose of the back and a root that lies on its side.
const SIDEWAYS = [0, 0, HALF, HALF]
const seenFromRoot = ([x, y, z]) => [y, -x, z]
const turnedFromRoot = turn => multiply(invert(SIDEWAYS), turn)
export const LIBRARY = [...RIG.filter(({ name }) => name !== 'thigh').map(joint => ({ ...joint, ...{
  root: { rotation: SIDEWAYS }, pelvis: { translation: seenFromRoot([0, 0.8, 0]), rotation: turnedFromRoot([0, 0, 0, 1]) },
  spine: { rotation: [0.1, 0, 0, Math.sqrt(0.99)] },
}[joint.name] })), ...legs(0.08, 0.05, 0.7)]
const twice = value => [[0, ...value], [1, ...value]]
const still = Object.fromEntries(LIBRARY.map(({ name, rotation, translation }) =>
  [name, { rotation: twice(rotation), translation: twice(translation), scale: twice([1, 1, 1]) }]))
/** A quarter of a turn times `share` around the axis from left to right. */
const lean = share => [Math.sin(share * Math.PI / 4), 0, 0, Math.cos(share * Math.PI / 4)]
// Lunge: the hips tilt by 30 degrees, one leg swings 60 degrees to the front and the other 60 to the back. Then the hip
// joints are half a leg above the ankles, and the hips sit where the tilt leaves them.
const LUNGE = [0, 0.15 + 0.35 - 0.05 * Math.cos(Math.PI / 6), -0.05 * Math.sin(Math.PI / 6)]
export const CLIPS = {
  Rest_Pose: still,
  Lunge: {
    ...still,
    pelvis: {
      ...still.pelvis,
      translation: [[0, 0, 0.8, 0], [0.5, ...LUNGE], [1, 0.2, 1.4, 0]].map(([time, ...place]) => [time, ...seenFromRoot(place)]),
      rotation: [[0, 0, 0, 0, 1], [0.5, ...lean(1 / 3)], [1, 0, 0, 0, 1]].map(([time, ...turn]) => [time, ...turnedFromRoot(turn)]),
    },
    spine: { ...still.spine, rotation: [[0, 0.1, 0, 0, Math.sqrt(0.99)], [0.5, HALF, 0, 0, HALF], [1, 0, 0, HALF, HALF]] },
    head: { ...still.head, rotation: [[0, 0, 0, 0, 1], [1, 0, HALF, 0, HALF]] },
    thigh_l: { ...still.thigh_l, rotation: [[0, ...DOWN], [0.5, ...multiply(lean(-1), DOWN)], [1, ...DOWN]] },
    thigh_r: { ...still.thigh_r, rotation: [[0, ...DOWN], [0.5, ...multiply(lean(1 / 3), DOWN)], [1, ...DOWN]] },
  },
}

/** Turn and place of all joints seen from outside the rig, at the last key at or before `time`. */
export function pose(gltf, clipName, time) {
  const { nodes, scenes, animations } = gltf.json
  const clip = animations?.find(({ name }) => name === clipName)
  const joints = {}
  const value = (index, path, size, rest) => {
    const channel = clip?.channels.find(({ target }) => target.node === index && target.path === path)
    if (!channel) return nodes[index][path] ?? rest
    const { input, output } = clip.samplers[channel.sampler]
    const key = readAccessor(gltf, input).findLastIndex(at => at <= time + 1e-6)
    return [...readAccessor(gltf, output).subarray(key * size, (key + 1) * size)]
  }
  const visit = (index, above) => {
    const turn = multiply(above.turn, value(index, 'rotation', 4, [0, 0, 0, 1]))
    const moved = multiply(multiply(above.turn, [...value(index, 'translation', 3, [0, 0, 0]), 0]), invert(above.turn))
    joints[nodes[index].name] = { turn, place: above.place.map((part, axis) => part + moved[axis]) }
    for (const child of nodes[index].children ?? []) visit(child, joints[nodes[index].name])
  }
  for (const node of scenes[0].nodes) visit(node, { turn: [0, 0, 0, 1], place: [0, 0, 0] })
  return joints
}
