import assert from 'node:assert/strict'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { compareRigs, describeGltf, loadGltf, readAccessor } from '../lib/gltf.mjs'
import { encodePng } from '../lib/image.mjs'
import { RIG, binaryPart, characterJson, packGlb, temporaryFolder } from './helpers.mjs'

const walk = {
  pelvis: { translation: [[0, 0, 0, 0.9], [1.25, 0, 0, 0.8]] },
  thigh: { rotation: [[0, 0, 0, 1, 0], [1, 0, 1, 0, 0]] },
}

function save(folder, name, { json, binary }) {
  const file = join(folder, name)
  if (name.endsWith('.glb')) {
    writeFileSync(file, packGlb(json, binary))
  } else {
    writeFileSync(join(folder, 'data.bin'), binary)
    writeFileSync(file, JSON.stringify({ ...json, buffers: [{ ...json.buffers[0], uri: json.buffers[0].uri ?? 'data.bin' }] }))
  }
  return file
}

test('describes skins, clips, geometry and pictures of a glTF with files beside it', t => {
  const folder = temporaryFolder(t)
  writeFileSync(join(folder, 'skin.png'), encodePng({ width: 4, height: 2, channels: 1, data: new Uint8Array(8) }))
  const meshes = [{ name: 'Body', picture: 'skin.png' }, { name: 'Eyes' }]
  const file = save(folder, 'a.gltf', characterJson({ meshes, clips: { Walk: walk } }))
  const report = describeGltf(loadGltf(file))
  assert.deepEqual(report.skins, [{ name: 'Armature', joints: 5, jointNames: RIG.map(joint => joint.name) }])
  assert.deepEqual(report.clips, [{ name: 'Walk', duration: 1.25, tracks: 2 }])
  assert.deepEqual(report.meshes.map(({ name, triangles, vertices }) => [name, triangles, vertices]), [['Body', 5, 15], ['Eyes', 5, 15]])
  assert.equal(report.triangles, 10)
  assert.equal(report.vertices, 30)
  assert.deepEqual(report.textures.map(({ name, format, width, height }) => [name, format, width, height]), [['skin.png', 'png', 4, 2]])
  assert.deepEqual(report.textures[0].uses, ['M_Body baseColor'])
  assert.deepEqual(report.extensionsRequired, [])
  assert.deepEqual(report.problems, [])
})

test('reads the same from a GLB', t => {
  const folder = temporaryFolder(t)
  const character = characterJson({ clips: { Walk: walk } })
  assert.deepEqual(describeGltf(loadGltf(save(folder, 'a.glb', character))), describeGltf(loadGltf(save(folder, 'a.gltf', character))))
})

test('takes the binary part of a GLB for its first buffer and for no other', t => {
  const folder = temporaryFolder(t)
  const { json, binary } = characterJson()
  const buffersOf = name => loadGltf(join(folder, name)).buffers.map(data => data && data.length)
  save(folder, 'a.glb', { json: { ...json, buffers: [...json.buffers, { byteLength: 8 }] }, binary })
  assert.deepEqual(buffersOf('a.glb'), [binary.length, null])
  // Without a binary part the first buffer can be the stand-in, too.
  writeFileSync(join(folder, 'packed.bin'), Buffer.alloc(16))
  const buffers = [...json.buffers, { byteLength: 16, uri: './packed.bin' }]
  writeFileSync(join(folder, 'b.gltf'), JSON.stringify({ ...json, buffers }))
  assert.deepEqual(buffersOf('b.gltf'), [null, 16])
})

test('does not follow addresses that leave the folder', t => {
  const root = temporaryFolder(t)
  const folder = join(root, 'inner')
  mkdirSync(folder)
  writeFileSync(join(root, 'secret.bin'), Buffer.alloc(4096))
  const outside = [
    '../secret.bin', '%2e%2e/secret.bin', './../secret.bin', '%2e/../secret.bin', join(root, 'secret.bin'), `./${root}/secret.bin`,
    'file:///etc/passwd', 'https://example.org/data.bin',
  ]
  for (const uri of outside) {
    const character = characterJson()
    character.json.buffers[0].uri = uri
    assert.throws(() => loadGltf(save(folder, 'a.gltf', character)), /outside its folder/, uri)
  }
})

test('names what the engine cannot load', t => {
  const folder = temporaryFolder(t)
  const missing = describeGltf(loadGltf(save(folder, 'a.gltf', characterJson({ meshes: [{ name: 'Body', picture: 'lost.png' }] }))))
  assert.match(missing.problems.join(), /lost\.png is missing/)
  // Not valid, but it happens: a WebP picture in the place of a PNG. Valid files with WebP are in unsupported.test.mjs.
  writeFileSync(join(folder, 'skin.png'), Buffer.concat([Buffer.from('RIFF\x10\0\0\0WEBPVP8 ', 'latin1'), Buffer.alloc(20)]))
  const character = characterJson({ meshes: [{ name: 'Body', picture: 'skin.png' }] })
  character.json.extensionsRequired = ['KHR_draco_mesh_compression', 'KHR_texture_transform']
  const joints = Array.from({ length: 257 }, (_, index) => index % 5)
  character.json.skins[0].joints = joints
  const { problems } = describeGltf(loadGltf(save(folder, 'b.gltf', character)))
  assert.equal(problems.length, 3)
  assert.match(problems.join(), /257 joints/)
  assert.match(problems.join(), /webp/)
  assert.match(problems.join(), /KHR_draco_mesh_compression/)
})

test('refuses files that are cut short or no glTF', t => {
  const folder = temporaryFolder(t)
  const { json, binary } = characterJson()
  writeFileSync(join(folder, 'short.glb'), packGlb(json, binary).subarray(0, 900))
  assert.throws(() => loadGltf(join(folder, 'short.glb')), /cut short/)
  const whole = packGlb(json, binary)
  writeFileSync(join(folder, 'head.glb'), whole.subarray(0, 20 + whole.readUInt32LE(12)))
  assert.throws(() => loadGltf(join(folder, 'head.glb')), /head\.glb has no binary part/)
  writeFileSync(join(folder, 'text.gltf'), 'hello')
  assert.throws(() => loadGltf(join(folder, 'text.gltf')), /text\.gltf/)
  const animations = [{ samplers: [{ input: 5, output: 5 }], channels: [] }]
  const small = save(folder, 'small.gltf', { json: { ...json, animations }, binary: binary.subarray(0, 100) })
  assert.throws(() => describeGltf(loadGltf(small)), /beyond the end/)
})

test('takes the length of a clip from its keys, not from what the file claims', t => {
  const { json, binary } = characterJson({ clips: { Walk: walk } })
  for (const { input } of json.animations[0].samplers) json.accessors[input].max = [9]
  assert.equal(describeGltf(loadGltf(save(temporaryFolder(t), 'a.glb', { json, binary }))).clips[0].duration, 1.25)
})

test('refuses to read numbers that are packed, left out or sparse', () => {
  const read = (buffers, { accessor, extensionsRequired } = {}) => readAccessor({
    json: {
      accessors: [{ bufferView: 0, componentType: 5126, count: 1, type: 'SCALAR', ...accessor }], extensionsRequired,
      bufferViews: [{ buffer: 1, byteLength: 4, extensions: { EXT_meshopt_compression: { buffer: 0, byteLength: 4 } } }],
    },
    buffers,
  }, 0)
  const [garbage, plain] = [Buffer.alloc(4, 0xa0), Buffer.from(Float32Array.of(3).buffer)]
  assert.deepEqual([...read([garbage, plain])], [3])
  assert.throws(() => read([garbage, null]), /accessor 0 has no plain data/)
  // A file that requires the extension may put anything in the place of the numbers.
  assert.throws(() => read([garbage, plain], { extensionsRequired: ['EXT_meshopt_compression'] }), /accessor 0 has no plain data/)
  assert.throws(() => read([garbage, plain], { accessor: { bufferView: undefined } }), /accessor 0 has no plain data/)
  assert.throws(() => read([garbage, plain], { accessor: { sparse: { count: 1 } } }), /accessor 0 has no plain data/)
})

test('reads interleaved, offset and normalised numbers', () => {
  const data = binaryPart()
  const view = data.view(Buffer.from(Float32Array.of(9, 1, 2, 9, 3, 4, 9, 5, 6).buffer))
  data.bufferViews[view].byteStride = 12
  data.accessors.push({ bufferView: view, byteOffset: 4, componentType: 5126, count: 3, type: 'VEC2' })
  data.add([32767, -32767, 0, 16384], 4, 5122, { normalized: true })
  data.add([255, 0, 51, 255], 4, 5121, { normalized: true })
  data.add([7, 8], 1, 5123)
  const gltf = { json: { accessors: data.accessors, bufferViews: data.bufferViews }, buffers: [data.bytes()] }
  assert.deepEqual([...readAccessor(gltf, 0)], [1, 2, 3, 4, 5, 6])
  assert.deepEqual([...readAccessor(gltf, 1)].map(value => +value.toFixed(4)), [1, -1, 0, 0.5])
  assert.deepEqual([...readAccessor(gltf, 2)].map(value => +value.toFixed(4)), [1, 0, 0.2, 1])
  assert.deepEqual([...readAccessor(gltf, 3)], [7, 8])
})

test('finds animated joints that the body lacks', t => {
  const folder = temporaryFolder(t)
  const animations = loadGltf(save(folder, 'clips.glb', characterJson({ meshes: [], clips: { Walk: walk } })))
  const body = rig => loadGltf(save(folder, 'body.glb', characterJson({ rig })))
  assert.deepEqual(compareRigs(body(RIG), animations), { animatedJoints: 2, missing: [], otherPath: [] })
  // Bodies are matched by the names of all nodes from the top, as the engine does.
  const without = RIG.filter(joint => joint.name !== 'thigh')
  assert.deepEqual(compareRigs(body(without), animations).missing, ['thigh'])
  const moved = RIG.map(joint => joint.name === 'thigh' ? { ...joint, parent: 'spine' } : joint)
  const { missing, otherPath } = compareRigs(body(moved), animations)
  assert.deepEqual(missing, [])
  assert.deepEqual(otherPath, [
    { joint: 'thigh', animations: 'Armature/root/pelvis/thigh', body: 'Armature/root/pelvis/spine/thigh' },
  ])
  // An extension lets clips move other things than nodes, such as the colour of a material. No body can lack those.
  animations.json.animations[0].channels.push({ sampler: 0, target: { path: 'pointer' } })
  assert.deepEqual(compareRigs(body(RIG), animations), { animatedJoints: 2, missing: [], otherPath: [] })
})
