import assert from 'node:assert/strict'
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { encodePng } from '../lib/image.mjs'
import { WEBP, characterJson, ktx2, packGlb, runTool, temporaryFolder } from './helpers.mjs'

// Valid files that leave out something which most files have, above all because an extension takes its place, as with the
// compression that the engine lacks. The core of glTF allows only PNG and JPEG as the source of a texture, so WebP and Basis
// pictures hang on an extension and the texture has no `source` of its own.
const WALK = { Walk: { pelvis: { translation: [[0, 0, 0, 0.9], [1.25, 0, 0, 0.8]] } } }

/** What inspect.mjs prints about a file. It has to be the same for a GLB and for a glTF with its data beside it. */
function inspect(t, { json, binary }, files = {}) {
  const folder = temporaryFolder(t)
  const [first, ...others] = json.buffers
  const contents = {
    ...files, 'x.glb': packGlb(json, binary), 'data.bin': binary,
    'x.gltf': JSON.stringify({ ...json, buffers: [{ ...first, uri: 'data.bin' }, ...others] }),
  }
  for (const [name, content] of Object.entries(contents)) writeFileSync(join(folder, name), content)
  const [glb, gltf] = ['x.glb', 'x.gltf'].map(name => {
    const { status, stdout, stderr } = runTool('inspect.mjs', [join(folder, name)])
    assert.equal(status, 0, `${name}: ${stderr}`)
    const { file, bytes, sha256, ...report } = JSON.parse(stdout)
    return report
  })
  assert.deepEqual(gltf, glb)
  return glb
}

const namesProblem = ({ extensionsRequired, problems }, extension) => {
  assert.deepEqual(extensionsRequired, [extension])
  assert.ok(problems.some(problem => problem.includes(extension)), problems.join())
}

/** A character whose skin lies in the file itself and hangs on an extension. */
function withPicture(extension, mimeType, picture) {
  const { json, binary } = characterJson({ meshes: [{ name: 'Body', picture: 'skin' }] })
  json.images = [{ name: 'skin', mimeType, bufferView: json.bufferViews.length }]
  json.bufferViews.push({ buffer: 0, byteOffset: binary.length, byteLength: picture.length })
  json.textures = [{ extensions: { [extension]: { source: 0 } } }]
  json.extensionsUsed = json.extensionsRequired = [extension]
  const whole = Buffer.concat([binary, picture, Buffer.alloc(-picture.length & 3)])
  json.buffers[0].byteLength = whole.length
  return { json, binary: whole }
}

for (const [extension, mimeType, picture, format, width, height] of [
  ['EXT_texture_webp', 'image/webp', WEBP.lossy, 'webp', 300, 5],
  ['KHR_texture_basisu', 'image/ktx2', ktx2(0, 1), 'ktx2-basis', 1024, 512],
]) {
  test(`describes a file whose pictures need ${extension}`, t => {
    const report = inspect(t, withPicture(extension, mimeType, picture))
    namesProblem(report, extension)
    const uses = ['M_Body baseColor']
    assert.deepEqual(report.textures, [{ name: 'skin', format, width, height, bytes: picture.length, uses }])
  })
}

/**
 * Clips whose numbers are packed as the meshopt extensions prescribe. The views belong to a second buffer without content,
 * which exists only once a loader has unpacked the first one; `gap` moves them behind the end of the packed bytes.
 */
function withPackedClips(extension = 'EXT_meshopt_compression', gap = 0) {
  const { json, binary } = characterJson({ meshes: [], clips: WALK })
  json.bufferViews = json.bufferViews.map(({ byteOffset, byteLength }, index) => ({
    buffer: 1, byteOffset: byteOffset + gap, byteLength,
    extensions: {
      [extension]: { buffer: 0, byteOffset: 16 * index, byteLength: 16, byteStride: byteLength / 2, count: 2, mode: 'ATTRIBUTES' },
    },
  }))
  const packed = Buffer.alloc(16 * json.bufferViews.length, 0xa0)
  json.buffers = [
    { byteLength: packed.length }, { byteLength: binary.length + gap, extensions: { [extension]: { fallback: true } } },
  ]
  json.extensionsUsed = json.extensionsRequired = [extension]
  return { json, binary: packed }
}

for (const extension of ['EXT_meshopt_compression', 'KHR_meshopt_compression']) {
  test(`describes a file packed with ${extension}`, t => {
    for (const gap of [0, 64]) {
      const report = inspect(t, withPackedClips(extension, gap))
      namesProblem(report, extension)
      // glTF demands the time of the last key beside the packed numbers, in the `max` of the accessor.
      assert.deepEqual(report.clips, [{ name: 'Walk', duration: 1.25, tracks: 1 }])
    }
  })
}

test('describes a file that leaves out numbers because all are zero', t => {
  // glTF-Transform does so with the only key of a joint that stands still, at the time 0. The engine refuses such files.
  const { json, binary } = characterJson({ meshes: [], clips: { Rest: { spine: { rotation: [[0, 0, 0, 0, 1]] } } } })
  delete json.accessors[json.animations[0].samplers[0].input].bufferView
  const { clips, problems } = inspect(t, { json, binary })
  assert.deepEqual(clips, [{ name: 'Rest', duration: 0, tracks: 1 }])
  assert.deepEqual(problems, ['accessors whose data the engine cannot read: 1'])
})

test('describes a clip with sparse times, which the engine skips', t => {
  const { json, binary } = characterJson({ meshes: [], clips: WALK })
  const views = json.bufferViews.length
  json.bufferViews.push(
    { buffer: 0, byteOffset: binary.length, byteLength: 1 }, { buffer: 0, byteOffset: binary.length + 4, byteLength: 4 })
  // The key with the number 1 moves to 3 s.
  const change = Buffer.alloc(8)
  change.writeUInt8(1)
  change.writeFloatLE(3, 4)
  Object.assign(json.accessors[json.animations[0].samplers[0].input], {
    max: [3], sparse: { count: 1, indices: { bufferView: views, componentType: 5121 }, values: { bufferView: views + 1 } },
  })
  json.buffers[0].byteLength += change.length
  const { clips, problems } = inspect(t, { json, binary: Buffer.concat([binary, change]) })
  assert.deepEqual(clips, [{ name: 'Walk', duration: 3, tracks: 1 }])
  assert.deepEqual(problems, ['clip Walk has sparse times, which the engine skips'])
})

test('gives no length where the file does not tell it', t => {
  // The only case here that is not valid: glTF demands the `max`, but a wrong length would be worse than none.
  const { json, binary } = withPackedClips()
  delete json.accessors[json.animations[0].samplers[0].input].max
  assert.deepEqual(inspect(t, { json, binary }).clips, [{ name: 'Walk', duration: null, tracks: 1 }])
})

test('describes the picture that the engine reads where a file also has one for others', t => {
  const { json, binary } = characterJson({ meshes: [{ name: 'Body', picture: 'skin.png' }] })
  json.images.push({ uri: 'skin.webp', mimeType: 'image/webp' })
  json.textures[0].extensions = { EXT_texture_webp: { source: 1 } }
  json.extensionsUsed = ['EXT_texture_webp']
  const png = encodePng({ width: 4, height: 2, channels: 3, data: new Uint8Array(24) })
  const { textures, problems } = inspect(t, { json, binary }, { 'skin.png': png, 'skin.webp': WEBP.lossy })
  assert.deepEqual(textures.map(({ name, format, width, height }) => [name, format, width, height]), [['skin.png', 'png', 4, 2]])
  assert.deepEqual(problems, [])
})

test('reads plain numbers that a file keeps beside the packed ones', t => {
  const { json, binary } = withPackedClips()
  delete json.extensionsRequired
  json.buffers[1].uri = 'plain.bin'
  const { clips, problems } = inspect(t, { json, binary }, { 'plain.bin': characterJson({ meshes: [], clips: WALK }).binary })
  assert.deepEqual(clips, [{ name: 'Walk', duration: 1.25, tracks: 1 }])
  assert.deepEqual(problems, [])
})

test('finds a problem in every such file, even if it does not say that it requires an extension', t => {
  const change = (character, edit) => {
    delete character.json.extensionsRequired
    edit?.(character.json)
    return character
  }
  const cases = [
    [/^skin has the unsupported format webp$/, change(withPicture('EXT_texture_webp', 'image/webp', WEBP.lossless))],
    [/^skin hangs on an extension/, change(withPicture('KHR_texture_basisu', 'image/ktx2', ktx2(43, 2)))],
    [/^texture 0 has no picture$/, change(withPicture('EXT_texture_webp', 'image/webp', WEBP.lossy), json => {
      json.textures = [{}]
    })],
    [/^accessors whose data the engine cannot read: 2$/, change(withPackedClips())],
    [/^mesh Body has a shape without positions$/, change(characterJson(), json => {
      delete json.meshes[0].primitives[0].attributes.POSITION
    })],
    [/^clip Walk moves something that is no node$/, change(characterJson({ clips: WALK }), json => {
      const pointer = '/materials/0/pbrMetallicRoughness/metallicFactor'
      json.animations[0].channels[0].target = { path: 'pointer', extensions: { KHR_animation_pointer: { pointer } } }
      json.extensionsUsed = ['KHR_animation_pointer']
    })],
  ]
  for (const [problem, character] of cases) {
    const { problems } = inspect(t, character)
    assert.equal(problems.length, 1, problems.join())
    assert.match(problems[0], problem)
  }
})
