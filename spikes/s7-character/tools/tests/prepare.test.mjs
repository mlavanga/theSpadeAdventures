import assert from 'node:assert/strict'
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { compareRigs, describeGltf, loadGltf, nodePaths, readAccessor, readPicture } from '../lib/gltf.mjs'
import { decodePng, encodePng } from '../lib/image.mjs'
import { prepareBody, prepareClips } from '../lib/prepare.mjs'
import { characterJson, packGlb, temporaryFolder } from './helpers.mjs'
import { BODY, CLIPS, LIBRARY, invert, multiply, pose } from './rigs.mjs'

const HAIR_COLOUR = [2773, 1048, 805, 65535]

function load(t, character) {
  const file = join(temporaryFolder(t), 'x.glb')
  writeFileSync(file, Buffer.isBuffer(character) ? character : packGlb(character.json, character.binary))
  return loadGltf(file)
}

/** A body with a wide skin picture, a normal map and brows whose colour hides in the second colour set. */
function body(t, rig = BODY) {
  const folder = temporaryFolder(t)
  const picture = (name, width, ...pixels) => {
    const data = Uint8Array.from(Array.from({ length: width * 4 }, (_, i) => pixels[i % pixels.length]).flat())
    writeFileSync(join(folder, name), encodePng({ width, height: 4, channels: pixels[0].length, data }))
  }
  picture('skin.png', 2048, [200, 150, 100])
  // Slopes to both sides, which together make a flat surface.
  picture('normal.png', 2048, [218, 128, 218, 255], [37, 128, 218, 255])
  picture('hair.png', 16, [180, 180, 180])
  const { json, binary } = characterJson({
    rig,
    meshes: [
      { name: 'Skin', picture: 'skin.png', colours: { COLOR_0: [65535, 65535, 65535, 65535], COLOR_1: [65535, 65535, 65535, 65535] } },
      { name: 'Brows', material: 'M_Hair', picture: 'hair.png', colours: { COLOR_1: HAIR_COLOUR } },
    ],
    inverseBind: joints => joints.map((_, i) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, -i, 0, 1]),
  })
  json.images.push({ name: 'normal', uri: 'normal.png' })
  json.textures.push({ source: 2 })
  json.materials[0].normalTexture = { index: 2 }
  writeFileSync(join(folder, 'body.glb'), packGlb(json, binary))
  return loadGltf(join(folder, 'body.glb'))
}

const hair = t => load(t, characterJson({ rig: BODY, meshes: [{ name: 'Hair', material: 'M_Hair', influence: () => 3 }] }))

test('the body keeps joints, skin and shape and loses what the engine does not read', t => {
  const source = body(t)
  const result = load(t, prepareBody(source, []))
  const [before, after] = [source, result].map(describeGltf)
  assert.deepEqual(after.problems, [])
  assert.deepEqual(after.skins, before.skins)
  assert.equal(after.triangles, before.triangles)
  assert.deepEqual([...nodePaths(result.json).values()], [...nodePaths(source.json).values()])
  assert.deepEqual(result.json.nodes.map(node => node.rotation), source.json.nodes.map(node => node.rotation))
  for (const mesh of after.meshes) {
    assert.deepEqual(mesh.attributes.toSorted(), ['JOINTS_0', 'NORMAL', 'POSITION', 'TEXCOORD_0', 'WEIGHTS_0'])
  }
  const numbers = (gltf, attribute) => [...readAccessor(gltf, gltf.json.meshes[1].primitives[0].attributes[attribute])]
  for (const attribute of after.meshes[1].attributes) assert.deepEqual(numbers(result, attribute), numbers(source, attribute), attribute)
  const binds = gltf => [...readAccessor(gltf, gltf.json.skins[0].inverseBindMatrices)]
  assert.deepEqual(binds(result), binds(source))
  assert.match(result.json.asset.copyright, /CC0.*Quaternius/)
})

test('the pictures of the body lie in the file, reduced by the rule of their use', t => {
  const result = load(t, prepareBody(body(t), []))
  const sizes = describeGltf(result).textures.map(({ format, width, height, uses }) => [uses.join(), format, width, height])
  assert.deepEqual(sizes, [['M_Skin baseColor', 'png', 1024, 2], ['M_Hair baseColor', 'png', 16, 4], ['M_Skin normal', 'png', 1024, 2]])
  assert.deepEqual([...decodePng(readPicture(result, 0)).data.subarray(0, 3)], [200, 150, 100])
  assert.deepEqual([...decodePng(readPicture(result, 2)).data.subarray(0, 3)], [128, 128, 255])
  assert.ok(result.json.images.every(({ uri, mimeType }) => uri === undefined && mimeType === 'image/png'))
})

test('hair and brows get the colour that the author stored beside the shape', t => {
  const { json } = load(t, prepareBody(body(t), []))
  assert.equal(json.materials[0].pbrMetallicRoughness.baseColorFactor, undefined)
  const factor = json.materials[1].pbrMetallicRoughness.baseColorFactor
  assert.deepEqual(factor.map(value => Math.round(value * 65535)), HAIR_COLOUR)
})

test('a hair piece hangs on the skin of the body and shares its material', t => {
  const source = body(t)
  const result = load(t, prepareBody(source, [hair(t)]))
  const report = describeGltf(result)
  assert.equal(report.triangles, describeGltf(source).triangles + BODY.length)
  assert.equal(report.skins.length, 1)
  assert.equal(report.textures.length, 3)
  const node = result.json.nodes.findIndex(({ name }) => name === 'Hair')
  assert.equal(result.json.nodes[node].skin, 0)
  assert.equal(nodePaths(result.json).get(node), 'Armature/Hair')
  const [{ material, attributes }] = result.json.meshes[result.json.nodes[node].mesh].primitives
  assert.equal(result.json.materials[material].name, 'M_Hair')
  assert.deepEqual(new Set(readAccessor(result, attributes.JOINTS_0)), new Set([3, 0]))
})

test('the body holds one still clip, so that the engine sets it up for animation', t => {
  const result = load(t, prepareBody(body(t), []))
  const { clips } = describeGltf(result)
  assert.deepEqual(clips, [{ name: 'Rest', duration: 0, tracks: 1 }])
  const [{ channels: [{ target }], samplers: [{ output }] }] = result.json.animations
  assert.deepEqual([...readAccessor(result, output)].map(Math.fround), result.json.nodes[target.node].translation.map(Math.fround))
})

const near = (a, b, message) => a.forEach((value, i) => assert.ok(Math.abs(value - b[i]) < 1e-5, `${message}: ${a} is not ${b}`))

function clipsFor(t) {
  const library = load(t, characterJson({ rig: LIBRARY, clips: CLIPS }))
  const target = body(t)
  return { library, target, result: load(t, prepareClips(library, target)) }
}

test('every joint turns away from the rest pose as in the library', t => {
  const { library, target, result } = clipsFor(t)
  const [before, after] = [pose(library), pose(target)]
  for (const [clip, time] of [['Rest_Pose', 0], ['Rest_Pose', 1], ['Lunge', 0], ['Lunge', 0.5], ['Lunge', 1]]) {
    const [wanted, got] = [pose(library, clip, time), pose(result, clip, time)]
    for (const { name } of BODY) {
      const [a, b] = [[wanted, before], [got, after]].map(([now, rest]) => multiply(now[name].turn, invert(rest[name].turn)))
      near(a[3] * b[3] < 0 ? a.map(value => -value) : a, b, `${clip} ${time} ${name}`)
    }
  }
})

test('the feet stand on the ground when those of the library do', t => {
  const { library, target, result } = clipsFor(t)
  const ankles = joints => [joints.foot_l.place[1], joints.foot_r.place[1]]
  near(ankles(pose(library, 'Lunge', 0.5)), [0.15, 0.15], 'the library stands')
  near(ankles(pose(result, 'Lunge', 0.5)), [0.12, 0.12], 'the body stands')
  near(pose(result, 'Rest_Pose', 1).pelvis.place, pose(target).pelvis.place, 'rest')
  // In a jump the body rises in proportion to the length of its legs.
  near(pose(result, 'Lunge', 1).pelvis.place, [0.2 * 0.8 / 0.7, 0.9 + 0.6 * 0.8 / 0.7, 0], 'jump')
})

test('the body keeps its own bone lengths', t => {
  const { result } = clipsFor(t)
  for (const { channels } of result.json.animations) {
    const moving = channels.filter(({ target }) => target.path !== 'rotation')
    assert.deepEqual(moving.map(({ target }) => [result.json.nodes[target.node].name, target.path]), [['pelvis', 'translation']])
  }
})

test('the clips keep names and lengths and hold no more keys than they need', t => {
  const { library, target, result } = clipsFor(t)
  const report = describeGltf(result)
  assert.deepEqual(report.clips.map(({ name, duration }) => [name, duration]), [['Rest_Pose', 1], ['Lunge', 1]])
  assert.deepEqual([report.problems, report.triangles, report.textures, report.skins], [[], 0, [], []])
  const { animations, accessors, nodes } = result.json
  const keys = Object.fromEntries(animations.map(({ name, channels, samplers }) => [name, Object.fromEntries(channels.map(
    ({ target, sampler }) => [`${nodes[target.node].name} ${target.path}`, accessors[samplers[sampler].output].count]))]))
  // Joints that rest in every clip have no track. The others have one in every clip, because the engine leaves a joint
  // without a track where the clip before it put it.
  assert.deepEqual(keys, {
    Rest_Pose: {
      'pelvis rotation': 1, 'pelvis translation': 2, 'spine rotation': 1, 'head rotation': 1, 'thigh_l rotation': 1, 'thigh_r rotation': 1,
    },
    Lunge: {
      'pelvis rotation': 3, 'pelvis translation': 3, 'spine rotation': 3, 'head rotation': 2, 'thigh_l rotation': 3, 'thigh_r rotation': 3,
    },
  })
  assert.deepEqual(compareRigs(target, result), { animatedJoints: 5, missing: [], otherPath: [] })
  assert.ok(describeGltf(library).clips.every(clip => clip.tracks === 3 * BODY.length))
})

test('refuses a library whose joints the body lacks', t => {
  const library = load(t, characterJson({ rig: LIBRARY, clips: CLIPS }))
  const target = body(t, BODY.filter(({ name }) => name !== 'head'))
  assert.throws(() => prepareClips(library, target), /head/)
})

test('equal input gives equal bytes', t => {
  const run = () => {
    const source = body(t)
    return [prepareBody(source, [hair(t)]), prepareClips(load(t, characterJson({ rig: LIBRARY, clips: CLIPS })), source)]
  }
  const [first, second] = [run(), run()]
  assert.ok(first.every((bytes, index) => bytes.equals(second[index])))
})
