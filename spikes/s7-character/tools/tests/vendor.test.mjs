import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { existsSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { productsOf } from '../lib/characters.mjs'
import { compareRigs, describeGltf, loadGltf, readAccessor } from '../lib/gltf.mjs'
import { prepareBody, prepareClips } from '../lib/prepare.mjs'
import { pose } from './rigs.mjs'

// The real files. Everything here is skipped until fetch.mjs has run.
const FOLDER = join(import.meta.dirname, '../../../../assets/vendor/characters')
const { prepared } = JSON.parse(readFileSync(join(import.meta.dirname, '../characters.json')))
const skip = !existsSync(join(FOLDER, prepared.clips.file)) && 'the characters are not here: run fetch.mjs first'
const load = file => loadGltf(join(FOLDER, file))
const sha256 = bytes => createHash('sha256').update(bytes).digest('hex')

test('the body suits the engine and WebGL2', { skip }, () => {
  const { skins, triangles, textures, problems } = describeGltf(load(prepared.body.file))
  assert.deepEqual(problems, [])
  assert.equal(skins.length, 1)
  assert.ok(skins[0].joints <= 256)
  assert.ok(triangles > 10_000 && triangles < 20_000, `${triangles}`)
  assert.equal(textures.length, 7)
  for (const { name, format, width, height } of textures) {
    assert.ok(['png', 'jpeg', 'ktx2'].includes(format), `${name} ${format}`)
    assert.ok(Math.max(width, height) <= 1024, `${name} ${width} x ${height}`)
  }
})

test('the clips cover what a hero does and fit the joints of the body', { skip }, () => {
  const [body, clips] = [load(prepared.body.file), load(prepared.clips.file)]
  const lengths = new Map(describeGltf(clips).clips.map(({ name, duration }) => [name, duration]))
  const needed = [
    'Idle_Loop', 'Walk_Loop', 'Jog_Fwd_Loop', 'Sprint_Loop', 'Jump_Start', 'Jump_Loop', 'Jump_Land', 'Sword_Attack', 'Hit_Chest', 'Death01',
  ]
  for (const name of needed) assert.ok(lengths.get(name) > 0.1, name)
  const { missing, otherPath, animatedJoints } = compareRigs(body, clips)
  assert.deepEqual([missing, otherPath], [[], []])
  assert.ok(animatedJoints > 40)
})

test('the originals and the code still give the pinned files', { skip }, () => {
  const body = load(prepared.body.source)
  assert.equal(sha256(prepareBody(body, prepared.body.pieces.map(load))), prepared.body.sha256)
  assert.equal(sha256(prepareClips(load(prepared.clips.source), body)), prepared.clips.sha256)
})

test('the heroes suit the engine, WebGL2 and the budgets of the plan', () => {
  const folder = join(FOLDER, '../../characters')
  for (const { file } of prepared.heroes) {
    const hero = loadGltf(join(folder, file))
    const { skins, triangles, textures, problems } = describeGltf(hero)
    assert.deepEqual(problems, [], file)
    assert.ok(skins.length === 1 && skins[0].joints <= 256, file)
    assert.ok(triangles <= 20_000, `${file}: ${triangles} triangles`)
    assert.ok(hero.json.materials.length <= 3, `${file}: ${hero.json.materials.length} materials`)
    for (const { name, width, height } of textures) assert.ok(Math.max(width, height) <= 1024, `${file}: ${name} ${width} x ${height}`)
  }
  const bytes = productsOf(prepared).reduce((sum, { file }) => sum + statSync(join(folder, file)).size, 0)
  assert.ok(bytes <= 12e6, `${bytes}`)
})

test('both files together are small enough', { skip }, () => {
  const bytes = [prepared.body, prepared.clips].reduce((sum, { file }) => sum + statSync(join(FOLDER, file)).size, 0)
  assert.ok(bytes < 20e6, `${bytes}`)
})

test('nothing that moves in the library is lost', { skip }, () => {
  const library = load(prepared.clips.source)
  const moving = new Set()
  for (const { samplers, channels } of library.json.animations) {
    for (const { sampler, target: { node, path } } of channels) {
      if (path === 'rotation') continue
      const values = readAccessor(library, samplers[sampler].output)
      if (values.some((value, i) => Math.abs(value - values[i % 3]) > 1e-4)) moving.add(`${library.json.nodes[node].name} ${path}`)
    }
  }
  assert.deepEqual([...moving], ['pelvis translation'])
})

test('hair is bound to the same place of the head as the body', { skip }, () => {
  const heads = [prepared.body.source, ...prepared.body.pieces].map(file => {
    const gltf = load(file)
    const { joints, inverseBindMatrices } = gltf.json.skins[0]
    const head = joints.findIndex(node => gltf.json.nodes[node].name === 'Head')
    return [...readAccessor(gltf, inverseBindMatrices).subarray(head * 16, head * 16 + 16)]
  })
  for (const piece of heads.slice(1)) {
    piece.forEach((value, i) => assert.ok(Math.abs(value - heads[0][i]) < 1e-3, `${piece} is not ${heads[0]}`))
  }
})

test('the feet stay on the ground in calm clips', { skip }, () => {
  const [body, clips] = [load(prepared.body.file), load(prepared.clips.file)]
  const heights = joints => ['foot_l', 'foot_r', 'ball_l', 'ball_r'].map(name => joints[name].place[1])
  const rest = heights(pose(body))
  // The clips file holds the body's skeleton, so its poses are poses of the body.
  for (const [clip, tolerance] of [['Idle_Loop', 0.002], ['Hit_Chest', 0.003], ['Sword_Idle', 0.008], ['Crouch_Idle_Loop', 0.005]]) {
    const { samplers } = clips.json.animations.find(({ name }) => name === clip)
    const times = samplers.map(({ input }) => [...readAccessor(clips, input)]).reduce((a, b) => b.length > a.length ? b : a)
    for (const time of times) {
      const lowest = Math.min(...heights(pose(clips, clip, time)).map((height, i) => height - rest[i]))
      assert.ok(Math.abs(lowest) < tolerance, `${clip} at ${time.toFixed(2)} s: ${(lowest * 100).toFixed(2)} cm`)
    }
  }
})
