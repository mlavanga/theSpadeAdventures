import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { SITUATIONS, serveSite, simulate } from '../tools/site.mjs'

const html = readFileSync(new URL('../web/index.html', import.meta.url), 'utf8')
const config = page => JSON.parse(page.match(/id="boot-config">([\s\S]*?)<\/script>/)[1])

test('a simulated situation runs before boot.js and leaves the page itself alone', () => {
  for (const [name, situation] of Object.entries(SITUATIONS)) {
    const page = simulate(html, situation)
    if (situation.script) assert.ok(page.indexOf('<script data-simulated>') < page.indexOf('src="boot.js"'), name)
    assert.notEqual(page, html, name)
    assert.deepEqual(Object.keys(config(page)), Object.keys(config(html)), name)
    new Function(situation.script ?? '')
  }
})

test('a situation can restyle the page, after the rules of the page itself', () => {
  const page = simulate(html, { style: '#stage { width: 10px }' })
  assert.ok(page.indexOf('#stage { width: 10px }') > page.lastIndexOf('#stage {', page.indexOf('</head>') - 100))
  assert.match(page, /<style data-simulated>#stage { width: 10px }<\/style>\s*<\/head>/)
  assert.doesNotMatch(page, /<script data-simulated>/)
})

test('a situation changes only the settings it names', () => {
  const page = simulate(html, { settings: { gpuStartLimitMs: 1500, bundles: { gpu: { module: 'stubs/silent.js' } } } })
  assert.equal(config(page).gpuStartLimitMs, 1500)
  assert.equal(config(page).bundles.gpu.module, 'stubs/silent.js')
  assert.deepEqual(config(page).bundles.gl, config(html).bundles.gl)
  assert.equal(config(page).httpsPort, config(html).httpsPort)
})

test('the server gives out the site, its situations and nothing else', async () => {
  const folder = mkdtempSync(join(tmpdir(), 's1-site-'))
  mkdirSync(join(folder, 'site', 'gl'), { recursive: true })
  writeFileSync(join(folder, 'site', 'index.html'), html)
  writeFileSync(join(folder, 'site', 'gl', 'x.wasm'), 'wasm')
  writeFileSync(join(folder, 'secret.txt'), 'secret')
  const site = await serveSite(join(folder, 'site'))
  try {
    const get = async path => {
      const response = await fetch(site.origin + path, { headers: { 'accept-encoding': 'gzip, deflate' } })
      return { status: response.status, type: response.headers.get('content-type'), text: await response.text() }
    }
    assert.match(site.origin, /^http:\/\/localhost:\d+$/)
    assert.equal((await get('/')).text, html)
    assert.equal((await get('/gl/x.wasm')).type, 'application/wasm')
    assert.match((await get('/simulated/gpu-silent/?fx=none')).text, /data-simulated/)
    assert.equal((await get('/simulated/gpu-silent/gl/x.wasm')).text, 'wasm')
    assert.equal((await get('/simulated/gpu-silent/stubs/silent.js')).type, 'text/javascript')
    assert.equal(site.encodings['/gl/x.wasm'], 'gzip, deflate', 'what a browser offers to unpack is written down')
    for (const path of ['/missing.js', '/simulated/unknown/', '/%2e%2e/secret.txt', '/..%2fsecret.txt', '/%zz']) {
      assert.equal((await get(path)).status, 404, path)
    }
  } finally {
    site.close()
    rmSync(folder, { recursive: true })
  }
})
