import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { checkFiles, fetchCharacters } from '../lib/characters.mjs'
import { loadGltf } from '../lib/gltf.mjs'
import { encodePng } from '../lib/image.mjs'
import { prepareBody, prepareClips } from '../lib/prepare.mjs'
import { buildZip, characterJson, packGlb, startDownloadSite, temporaryFolder } from './helpers.mjs'
import { BODY, CLIPS, LIBRARY } from './rigs.mjs'

const sha256 = bytes => createHash('sha256').update(bytes).digest('hex')
const glb = options => {
  const inverseBind = rig => rig.map(() => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1])
  const { json, binary } = characterJson({ inverseBind, ...options })
  return packGlb(json, binary)
}

/** Two small packs in a folder, as a person would download them, and their pins. */
function makePacks(t, { page = 'http://127.0.0.1:9/none', extra = [] } = {}) {
  const skin = encodePng({ width: 2, height: 2, channels: 3, data: Uint8Array.from({ length: 12 }, (_, i) => i * 20) })
  const contents = {
    'Bodies[Standard].zip': {
      'Bodies[Standard]/License.txt': Buffer.from('License: CC0 1.0 Universal'),
      'Bodies[Standard]/body.glb': glb({ rig: BODY, meshes: [{ name: 'Skin', picture: 'skin.png' }] }),
      'Bodies[Standard]/hair.glb': glb({ rig: BODY, meshes: [{ name: 'Hair', material: 'M_Skin' }] }),
      'Bodies[Standard]/Textures/Skin.png': skin,
      'Bodies[Standard]/setup.sh': Buffer.from('rm -rf /'),
    },
    'Clips[Standard].zip': { 'Clips[Standard]/clips.glb': glb({ rig: LIBRARY, clips: CLIPS }) },
  }
  const places = {
    'Bodies[Standard]/License.txt': 'source/bodies/License.txt', 'Bodies[Standard]/body.glb': 'source/bodies/body.glb',
    'Bodies[Standard]/hair.glb': 'source/bodies/hair.glb', 'Bodies[Standard]/Textures/Skin.png': 'source/bodies/skin.png',
    'Clips[Standard]/clips.glb': 'source/clips/clips.glb',
  }
  const from = temporaryFolder(t)
  const archives = Object.entries(contents).map(([name, entries], index) => {
    const bytes = buildZip([...Object.entries(entries).map(([entry, data]) => ({ name: entry, data, method: 8 })), ...index ? [] : extra])
    writeFileSync(join(from, name), bytes)
    const files = Object.entries(entries).filter(([entry]) => places[entry])
      .map(([entry, data]) => ({ file: places[entry], entry, sha256: sha256(data) }))
    return { name, page, licence: 'Creative Commons Zero v1.0 Universal', sha256: sha256(bytes), files }
  })
  const pieces = temporaryFolder(t)
  for (const [entry, file] of [['body.glb', 'body.glb'], ['hair.glb', 'hair.glb'], ['Textures/Skin.png', 'skin.png']]) {
    writeFileSync(join(pieces, file), contents['Bodies[Standard].zip'][`Bodies[Standard]/${entry}`])
  }
  writeFileSync(join(pieces, 'clips.glb'), contents['Clips[Standard].zip']['Clips[Standard]/clips.glb'])
  const [body, hair, clips] = ['body.glb', 'hair.glb', 'clips.glb'].map(file => loadGltf(join(pieces, file)))
  const prepared = {
    body: {
      file: 'body.glb', sha256: sha256(prepareBody(body, [hair])), source: 'source/bodies/body.glb', pieces: ['source/bodies/hair.glb'],
    },
    clips: { file: 'clips.glb', sha256: sha256(prepareClips(clips, body)), source: 'source/clips/clips.glb' },
  }
  return { from, pins: { archives, prepared } }
}

const states = (pins, folder) => Object.fromEntries(checkFiles(pins, folder).map(({ file, state }) => [file, state]))
const listing = folder => readdirSync(folder, { recursive: true }).filter(name => statSync(join(folder, name)).isFile()).sort()
const ALL = [
  'body.glb', 'clips.glb', 'source/bodies/License.txt', 'source/bodies/body.glb', 'source/bodies/hair.glb', 'source/bodies/skin.png',
  'source/clips/clips.glb',
]

test('fills the folder from archives that were downloaded by hand', async t => {
  const { pins, from } = makePacks(t)
  const folder = join(temporaryFolder(t), 'vendor', 'characters')
  assert.deepEqual(new Set(Object.values(states(pins, folder))), new Set(['missing']))
  await fetchCharacters(pins, folder, { from })
  assert.deepEqual(listing(folder), ALL)
  assert.deepEqual(states(pins, folder), Object.fromEntries(ALL.map(file => [file, 'ok'])))
})

test('fills the folder from the download pages, one download per archive', async t => {
  const uploads = {}
  const { page, calls } = await startDownloadSite(t, { uploads })
  const { pins, from } = makePacks(t, { page })
  for (const { name } of pins.archives) uploads[name] = readFileSync(join(from, name))
  const folder = temporaryFolder(t)
  await fetchCharacters(pins, folder)
  assert.deepEqual(listing(folder), ALL)
  assert.equal(calls.filter(call => call.startsWith('GET /cdn/')).length, 2)
})

test('notices changed and missing files and repairs only those', async t => {
  const { pins, from } = makePacks(t)
  const folder = temporaryFolder(t)
  await fetchCharacters(pins, folder, { from })
  const flip = file => {
    const bytes = readFileSync(join(folder, file))
    bytes[bytes.length >> 1] ^= 1
    writeFileSync(join(folder, file), bytes)
  }
  for (const file of ALL) {
    flip(file)
    assert.deepEqual(Object.entries(states(pins, folder)).filter(([, state]) => state !== 'ok'), [[file, 'changed']])
    flip(file)
  }
  // The archives are not needed for the prepared files, and nothing is needed when all is well.
  const nowhere = { from: join(folder, 'no such folder') }
  flip('body.glb')
  rmSync(join(folder, 'clips.glb'))
  await fetchCharacters(pins, folder, nowhere)
  assert.deepEqual(new Set(Object.values(states(pins, folder))), new Set(['ok']))
  const before = statSync(join(folder, 'body.glb')).mtimeMs
  await fetchCharacters(pins, folder, nowhere)
  assert.equal(statSync(join(folder, 'body.glb')).mtimeMs, before)
  flip('source/bodies/skin.png')
  await assert.rejects(fetchCharacters(pins, folder, nowhere), /Bodies\[Standard\]\.zip/)
  await fetchCharacters(pins, folder, { from })
  assert.deepEqual(new Set(Object.values(states(pins, folder))), new Set(['ok']))
})

test('takes nothing from an archive with another checksum', async t => {
  const { pins, from } = makePacks(t)
  const folder = temporaryFolder(t)
  const archive = join(from, 'Bodies[Standard].zip')
  writeFileSync(archive, Buffer.concat([readFileSync(archive), Buffer.from('x')]))
  await assert.rejects(fetchCharacters(pins, folder, { from }), /Bodies\[Standard\]\.zip has the SHA-256 [0-9a-f]{64}, not the pinned/)
  assert.deepEqual(listing(folder), [])
  assert.deepEqual(readdirSync(folder), [])
})

test('takes nothing from a hostile archive, even if its checksum is pinned', async t => {
  const link = { name: 'link', data: '/etc', mode: 0o120777 }
  for (const hostile of [{ name: '../escaped.txt', data: 'x' }, { name: '/tmp/escaped.txt', data: 'x' }, link]) {
    const { pins, from } = makePacks(t, { extra: [hostile] })
    const root = temporaryFolder(t)
    const folder = join(root, 'characters')
    mkdirSync(folder)
    await assert.rejects(fetchCharacters(pins, folder, { from }), /unsafe path|link/)
    assert.deepEqual(readdirSync(root, { recursive: true }), ['characters'])
    assert.ok(!existsSync('/tmp/escaped.txt'))
  }
})

test('refuses files that differ from their own pin', async t => {
  const { pins, from } = makePacks(t)
  const folder = temporaryFolder(t)
  const wrong = structuredClone(pins)
  wrong.archives[0].files[3].sha256 = '0'.repeat(64)
  await assert.rejects(fetchCharacters(wrong, folder, { from }), /source\/bodies\/skin\.png has the SHA-256/)
  assert.deepEqual(listing(folder), [])
  const recipe = structuredClone(pins)
  recipe.prepared.clips.sha256 = '0'.repeat(64)
  await assert.rejects(fetchCharacters(recipe, folder, { from }), /clips\.glb has the SHA-256/)
  assert.ok(!existsSync(join(folder, 'clips.glb')))
})
