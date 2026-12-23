// Builders for test data: archives (also broken and hostile ones), pictures and glTF files.
import { spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { crc32, deflateRawSync } from 'node:zlib'

/** A new empty folder that disappears when the test ends. */
export function temporaryFolder(t) {
  const folder = mkdtempSync(join(tmpdir(), 's7-tools-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  return folder
}

/**
 * Writes an archive byte by byte. Every field of an entry can be forged:
 * `name`, `data`, `method` (0 or 8), `mode` (Unix), `madeBy`, `external`, `flags`, `extra`, `crc`, `size`, `packedSize`,
 * `localName`, `offset`. `end` overrides fields of the closing record.
 */
export function buildZip(entries, end = {}) {
  const parts = []
  const directory = []
  let position = 0
  for (const entry of entries) {
    const name = Buffer.from(entry.name)
    const localName = Buffer.from(entry.localName ?? entry.name)
    const data = Buffer.from(entry.data ?? '')
    const method = entry.method ?? 0
    const packed = method === 8 ? deflateRawSync(data) : data
    const extra = entry.extra ?? Buffer.alloc(0)
    const common = Buffer.alloc(22)
    common.writeUInt16LE(entry.flags ?? 0, 0)
    common.writeUInt16LE(method, 2)
    common.writeUInt32LE(entry.crc ?? crc32(data), 8)
    common.writeUInt32LE(entry.packedSize ?? packed.length, 12)
    common.writeUInt32LE(entry.size ?? data.length, 16)
    const local = Buffer.alloc(30)
    local.writeUInt32LE(0x04034b50, 0)
    local.writeUInt16LE(20, 4)
    common.copy(local, 6, 0, 20)
    local.writeUInt16LE(localName.length, 26)
    const central = Buffer.alloc(46)
    central.writeUInt32LE(0x02014b50, 0)
    central.writeUInt16LE(entry.madeBy ?? (3 << 8) | 30, 4)
    central.writeUInt16LE(20, 6)
    common.copy(central, 8, 0, 20)
    central.writeUInt16LE(name.length, 28)
    central.writeUInt16LE(extra.length, 30)
    central.writeUInt32LE(entry.external ?? ((entry.mode ?? 0o100644) << 16) >>> 0, 38)
    central.writeUInt32LE(entry.offset ?? position, 42)
    parts.push(local, localName, packed)
    directory.push(central, name, extra)
    position += local.length + localName.length + packed.length
  }
  const directorySize = directory.reduce((sum, part) => sum + part.length, 0)
  const closing = Buffer.alloc(22)
  closing.writeUInt32LE(0x06054b50, 0)
  closing.writeUInt16LE(end.disk ?? 0, 4)
  closing.writeUInt16LE(end.disk ?? 0, 6)
  closing.writeUInt16LE(end.count ?? entries.length, 8)
  closing.writeUInt16LE(end.count ?? entries.length, 10)
  closing.writeUInt32LE(end.directorySize ?? directorySize, 12)
  closing.writeUInt32LE(end.directoryOffset ?? position, 16)
  closing.writeUInt16LE((end.comment ?? '').length, 20)
  return Buffer.concat([...parts, ...directory, closing, Buffer.from(end.comment ?? '')])
}

/**
 * A stand-in for a download page: the same steps, markup, cookie and token as the real site (looked up on 2026-12-23).
 * `calls` records what was asked; every option breaks one step.
 */
export async function startDownloadSite(t, {
  licence = 'Creative Commons Zero v1.0 Universal', uploads = {}, status = 200, fileErrors, fileUrl,
} = {}) {
  const calls = []
  const token = 'WyJ0b2tlbiJd.a+b/c='
  const cookie = 'itchio_token=c2Vzc2lvbg%3D%3D'
  const meta = `<meta name="csrf_token" value="${token.replace('+', '&#43;')}" />`
  const names = () => Object.keys(uploads)
  const server = createServer(async (request, response) => {
    const { pathname, search } = new URL(request.url, 'http://x')
    let body = ''
    for await (const chunk of request) body += chunk
    calls.push(`${request.method} ${pathname}${search}`)
    const origin = `http://${request.headers.host}`
    const send = (content, type = 'text/html') => response.writeHead(status, { 'content-type': type }).end(content)
    const json = value => send(JSON.stringify(value), 'application/json')
    const allowed = request.headers.cookie === cookie && new URLSearchParams(body).get('csrf_token') === token
    if (pathname === '/pack') {
      send(`<table><tr><td>Asset license</td><td><a href="/assets-cc0">${licence}</a></td></tr></table>`)
    } else if (pathname === '/pack/purchase') {
      response.setHeader('set-cookie', `${cookie}; Path=/; HttpOnly`)
      send(`<head>${meta}</head><a class="direct_download_btn">No thanks, just take me to the downloads</a>`)
    } else if (pathname === '/pack/download_url') {
      json(allowed ? { url: `${origin}/pack/download/temporary-key` } : { errors: ['invalid csrf token'] })
    } else if (pathname === '/pack/download/temporary-key') {
      send(`<head>${meta}</head>` + names().map((name, index) => `<div class="upload">
        <a data-upload_id="${100 + index}" class="button download_btn" href="javascript:void(0);">Download</a>
        <div class="info_column"><div class="upload_name"><strong class="name"
        title="${name.replace('&', '&amp;')}">${name}</strong></div>
        <div class="upload_date"><abbr title="16 June 2026 @ 23:03 UTC">Jun 16</abbr></div></div></div>`).join(''))
    } else if (/^\/pack\/file\/\d+$/.test(pathname)) {
      const index = Number(pathname.split('/').at(-1)) - 100
      if (fileErrors) json({ errors: fileErrors })
      else json(allowed ? { url: fileUrl ?? `${origin}/cdn/${index}?signature=temporary` } : { errors: ['invalid csrf token'] })
    } else if (pathname.startsWith('/cdn/')) {
      send(uploads[names()[Number(pathname.split('/').at(-1))]], 'application/zip')
    } else {
      response.writeHead(404).end()
    }
  })
  await new Promise(done => server.listen(0, '127.0.0.1', done))
  t.after(() => server.close())
  return { page: `http://127.0.0.1:${server.address().port}/pack`, calls }
}

/** 300 x 5 pixels in each of the three kinds of WebP, by libwebp 1.6.0. The last two are transparent. */
export const WEBP = Object.fromEntries(Object.entries({
  lossy: 'UklGRkIAAABXRUJQVlA4IDYAAACwAwCdASosAQUAP83m8HI/t7MsIagD8DmJaQAADHThw4cOHDhugAD+Ex9B8TVeTPcdAgAAAAA=',
  lossless: 'UklGRh4AAABXRUJQVlA4TBEAAAAvKwEBEAdQxmqVp4CBiOh/AAA=',
  extended: 'UklGRmYAAABXRUJQVlA4WAoAAAAQAAAAKwEABAAAQUxQSAoAAAABB1DAiAhERP8DVlA4IDYAAACwAwCdASosAQUAP83m8HI/t7MsIagD8DmJ' +
    'aQAADHThw4cOHDhugAD+Ex9B8TVeTPcdAgAAAAA=',
}).map(([kind, file]) => [kind, Buffer.from(file, 'base64')]))

/** The head of a KTX2 picture with 1024 x 512 pixels. Basis Universal has the `vkFormat` 0 or the supercompression 1. */
export function ktx2(vkFormat, supercompression) {
  const bytes = Buffer.alloc(80)
  Buffer.from([0xab, 0x4b, 0x54, 0x58, 0x20, 0x32, 0x30, 0xbb, 0x0d, 0x0a, 0x1a, 0x0a]).copy(bytes)
  ;[vkFormat, 1, 1024, 512, 0, 0, 1, 11, supercompression].forEach((value, index) => bytes.writeUInt32LE(value, 12 + 4 * index))
  return bytes
}

const COMPONENTS = { 1: 'SCALAR', 2: 'VEC2', 3: 'VEC3', 4: 'VEC4', 16: 'MAT4' }

/** Collects the binary part of a hand-made glTF. `add` returns the index of the new accessor. */
export function binaryPart() {
  const accessors = []
  const bufferViews = []
  const parts = []
  let length = 0
  const view = bytes => {
    bufferViews.push({ buffer: 0, byteOffset: length, byteLength: bytes.length })
    parts.push(bytes, Buffer.alloc(-bytes.length & 3))
    length += bytes.length + (-bytes.length & 3)
    return bufferViews.length - 1
  }
  return {
    accessors, bufferViews, view,
    add(values, size, componentType = 5126, extra = {}) {
      const Type = { 5121: Uint8Array, 5122: Int16Array, 5123: Uint16Array, 5126: Float32Array }[componentType]
      const array = Type.from(values)
      const columns = Array.from({ length: size }, (_, c) => [...array].filter((_, i) => i % size === c))
      accessors.push({
        bufferView: view(Buffer.from(array.buffer)), componentType, count: array.length / size, type: COMPONENTS[size],
        min: columns.map(column => Math.min(...column)), max: columns.map(column => Math.max(...column)), ...extra,
      })
      return accessors.length - 1
    },
    bytes: () => Buffer.concat(parts),
  }
}

/** Packs JSON and binary data as the glTF specification describes GLB files. */
export function packGlb(json, binary) {
  const text = Buffer.from(JSON.stringify(json))
  const padded = Buffer.concat([text, Buffer.alloc(-text.length & 3, ' ')])
  const head = Buffer.alloc(20)
  head.write('glTF', 0)
  head.writeUInt32LE(2, 4)
  head.writeUInt32LE(20 + padded.length + 8 + binary.length, 8)
  head.writeUInt32LE(padded.length, 12)
  head.write('JSON', 16)
  const second = Buffer.alloc(8)
  second.writeUInt32LE(binary.length, 0)
  second.write('BIN\0', 4, 'latin1')
  return Buffer.concat([head, padded, second, binary])
}

export const RIG = [
  { name: 'root', parent: null, translation: [0, 0, 0], rotation: [-Math.SQRT1_2, 0, 0, Math.SQRT1_2] },
  { name: 'pelvis', parent: 'root', translation: [0, 0, 0.9], rotation: [Math.SQRT1_2, 0, 0, Math.SQRT1_2] },
  { name: 'spine', parent: 'pelvis', translation: [0, 0.4, 0], rotation: [0, 0, 0, 1] },
  { name: 'head', parent: 'spine', translation: [0, 0.3, 0], rotation: [0, 0, 0, 1] },
  { name: 'thigh', parent: 'pelvis', translation: [0, -0.4, 0], rotation: [0, 0, 1, 0] },
]

/**
 * A small character: the joints of `rig` below a node `top`, one triangle per joint and the given clips.
 * `clips` maps a name to `{ joint: { rotation: [[time, x, y, z, w], ...], translation: ..., scale: ... } }`.
 */
export function characterJson({ rig = RIG, top = 'Armature', meshes = [{ name: 'Body' }], clips = {}, inverseBind = () => null } = {}) {
  const data = binaryPart()
  const nodes = rig.map(({ name, translation, rotation }) => ({ name, translation, rotation }))
  rig.forEach(({ parent }, index) => {
    if (parent === null) return
    const owner = nodes[rig.findIndex(joint => joint.name === parent)]
    owner.children = [...(owner.children ?? []), index]
  })
  const materials = []
  const textures = []
  const images = []
  const gltfMeshes = meshes.map(({ name, material, colours, picture, influence = (i, count) => i % count }) => {
    const count = rig.length * 3
    const attributes = {
      POSITION: data.add(Array.from({ length: count }, (_, i) => [(i % 3) * 0.1, i * 0.05, (i % 2) * 0.1]).flat(), 3),
      NORMAL: data.add(Array(count).fill([0, 0, 1]).flat(), 3),
      TEXCOORD_0: data.add(Array.from({ length: count }, (_, i) => [(i % 3) / 2, i / count]).flat(), 2),
      TEXCOORD_1: data.add(Array(count).fill([0, 1]).flat(), 2),
      JOINTS_0: data.add(Array.from({ length: count }, (_, i) => [influence(Math.floor(i / 3), rig.length), 0, 0, 0]).flat(), 4, 5121),
      WEIGHTS_0: data.add(Array(count).fill([1, 0, 0, 0]).flat(), 4),
    }
    for (const [set, colour] of Object.entries(colours ?? {})) {
      attributes[set] = data.add(Array(count).fill(colour).flat(), 4, 5123, { normalized: true })
    }
    if (picture) {
      images.push({ name: picture, uri: picture, mimeType: 'image/png' })
      textures.push({ source: images.length - 1 })
    }
    materials.push({
      name: material ?? `M_${name}`, doubleSided: true,
      pbrMetallicRoughness: { metallicFactor: 0, ...(picture && { baseColorTexture: { index: textures.length - 1 } }) },
    })
    const indices = data.add(Array.from({ length: count }, (_, i) => i), 1, 5123)
    return { name, primitives: [{ attributes, indices, material: materials.length - 1 }] }
  })
  const meshNodes = gltfMeshes.map(({ name }, mesh) => ({ name, mesh, skin: 0 }))
  nodes.push(...meshNodes, { name: top, children: [0, ...meshNodes.map((_, i) => rig.length + i)] })
  const animations = Object.entries(clips).map(([name, joints]) => {
    const samplers = []
    const channels = []
    for (const [joint, tracks] of Object.entries(joints)) {
      for (const [path, keys] of Object.entries(tracks)) {
        samplers.push({
          input: data.add(keys.map(key => key[0]), 1), output: data.add(keys.flatMap(key => key.slice(1)), keys[0].length - 1),
        })
        channels.push({ sampler: samplers.length - 1, target: { node: rig.findIndex(({ name }) => name === joint), path } })
      }
    }
    return { name, samplers, channels }
  })
  const bind = inverseBind(rig)
  const skin = { name: top, joints: rig.map((_, index) => index) }
  if (bind) skin.inverseBindMatrices = data.add(bind.flat(), 16)
  const json = {
    asset: { version: '2.0', generator: 'test' }, scene: 0, scenes: [{ nodes: [nodes.length - 1] }], nodes,
    ...(meshes.length && { meshes: gltfMeshes, materials, skins: [skin] }),
    ...(images.length && { images, textures }), ...(animations.length && { animations }),
    accessors: data.accessors, bufferViews: data.bufferViews, buffers: [{ byteLength: data.bytes().length }],
  }
  return { json, binary: data.bytes() }
}

/** Runs one of the tools the way a person does. */
export function runTool(name, args, options = {}) {
  const tool = join(import.meta.dirname, '..', name)
  const { status, stdout, stderr } = spawnSync(process.execPath, [tool, ...args], { encoding: 'utf8', ...options })
  return { status, stdout, stderr }
}
