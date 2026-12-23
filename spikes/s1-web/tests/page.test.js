import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { MESSAGES } from '../web/boot.js'

const html = readFileSync(new URL('../web/index.html', import.meta.url), 'utf8')
const script = readFileSync(new URL('../web/boot.js', import.meta.url), 'utf8')

/** The markup of the element with this id, up to the end tag of the same kind. */
function element(id) {
  const start = html.search(new RegExp(`<(\\w+)[^>]*\\bid="${id}"`))
  assert.notEqual(start, -1, `#${id} is missing in index.html`)
  const tag = html.slice(start).match(/^<(\w+)/)[1]
  return html.slice(start, html.indexOf(`</${tag}>`, start))
}

test('the page is in Italian and starts boot.js as a module', () => {
  assert.match(html, /<html lang="it">/)
  assert.match(html, /<script type="module" src="boot\.js"><\/script>/)
  assert.match(html, /<meta charset="utf-8">/)
})

test('the page names both bundles and its limits as data', () => {
  const config = JSON.parse(element('boot-config').replace(/^[^>]*>/, ''))
  for (const bundle of ['gl', 'gpu']) {
    assert.match(config.bundles[bundle].module, new RegExp(`^${bundle}/.+\\.js$`))
    assert.match(config.bundles[bundle].wasm, new RegExp(`^${bundle}/.+\\.wasm$`))
  }
  for (const number of ['adapterLimitMs', 'gpuStartLimitMs', 'httpsPort']) assert.ok(config[number] > 0, number)
})

test('every message exists, starts hidden and has a text', () => {
  assert.deepEqual(Object.keys(MESSAGES).sort(), ['failure', 'https', 'software', 'webgl'])
  for (const id of Object.values(MESSAGES)) {
    const markup = element(id)
    assert.match(markup, /^<[^>]*\bhidden\b/, `#${id} starts hidden`)
    assert.ok(markup.replace(/<[^>]*>/g, ' ').trim().length > 80, `#${id} explains something`)
  }
})

test('both messages about missing acceleration give the same steps', () => {
  // With acceleration off, Chrome 155 has no WebGL2 at all, while other browsers draw it with the processor.
  const steps = id => element(id).match(/<ul>[\s\S]*<\/ul>/)?.[0]
  assert.equal(steps(MESSAGES.webgl), steps(MESSAGES.software))
  assert.match(steps(MESSAGES.webgl), /Chrome e Brave[\s\S]*Usa l’accelerazione grafica quando disponibile/)
  assert.match(steps(MESSAGES.webgl), /Firefox[\s\S]*Utilizza l’accelerazione hardware quando disponibile/)
})

test('the messages say what to do', () => {
  assert.match(element(MESSAGES.software), /<button[^>]*data-action="continue"/)
  assert.match(element(MESSAGES.webgl), /WebGL 2/)
  assert.match(element(MESSAGES.webgl), /<button[^>]*data-action="reload"/)
  assert.match(element(MESSAGES.https), /<a[^>]*data-https/)
  assert.match(element(MESSAGES.https), /certificato/)
  assert.match(element(MESSAGES.failure), /<button[^>]*data-action="reload"/)
})

test('player-facing text lives in the page, not in the script', () => {
  assert.doesNotMatch(script, /\.(textContent|innerText|innerHTML|title|placeholder)\s*=\s*['"`]/)
  assert.doesNotMatch(script, /insertAdjacent|createTextNode|\balert\(/)
  assert.doesNotMatch(script.replace(/\/\/.*|\/\*[\s\S]*?\*\//g, ''), /[àèéìòù]/)
})
