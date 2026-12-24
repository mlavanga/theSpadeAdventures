// What web/index.html promises to web/boot.js and to the player.
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { MESSAGES } from '../../../web/boot.js'

const root = new URL('../../../', import.meta.url)
const html = readFileSync(new URL('web/index.html', root), 'utf8')
const script = readFileSync(new URL('web/boot.js', root), 'utf8')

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

test('the page names the files of the game and its limits as data', () => {
  const config = JSON.parse(element('boot-config').replace(/^[^>]*>/, ''))
  assert.deepEqual(config.bundles.gl, { module: 'gl/thespade.js', wasm: 'gl/thespade_bg.wasm' })
  for (const number of ['adapterLimitMs', 'downloadLimitMs', 'startLimitMs']) assert.ok(config[number] > 0, number)
})

test('the canvas is the one that the game opens', () => {
  const contracts = readFileSync(new URL('crates/contracts/src/lib.rs', root), 'utf8')
  assert.equal(contracts.match(/CANVAS: &str = "#(\w+)"/)[1], 'game')
  assert.match(element('game'), /^<canvas/)
})

test('the letters of the page are there, because they are those of the game', () => {
  const fonts = [...html.matchAll(/url\("assets\/([^"]+)"\)/g)].map(match => match[1])
  assert.equal(fonts.length, 2)
  for (const font of fonts) assert.ok(existsSync(new URL(`assets/${font}`, root)), font)
})

test('every message exists, starts hidden, explains something and offers a way on', () => {
  const ids = [...html.matchAll(/id="(message-\w+)"/g)].map(match => match[1])
  assert.deepEqual(Object.values(MESSAGES).sort(), ids.sort())
  for (const id of ids) {
    const markup = element(id)
    assert.match(markup, /^<[^>]*\bhidden\b/, `#${id} starts hidden`)
    assert.ok(markup.replace(/<[^>]*>/g, ' ').trim().length > 80, `#${id} explains something`)
    // To try again leads nowhere for whoever has opened the file.
    if (id === MESSAGES.file) assert.match(markup, /<a href="http:\/\/localhost:8080\/">/)
    else assert.match(markup, /<button[^>]*data-action="reload">(Riprova|Ricarica)</)
  }
  assert.match(element(MESSAGES.software), /data-action="continue"/)
  assert.match(element(MESSAGES.late), /data-action="wait"/)
  assert.match(element(MESSAGES.webgl), /WebGL 2/)
})

/** Runs the script that stands in the page itself, and says which message it shows at once, and after its wait. */
function shownWithoutBoot(protocol, window) {
  const shown = []
  let later = () => {}
  const document = {
    getElementById: id => ({ setAttribute: () => {}, removeAttribute: name => name === 'hidden' && shown.push(id) }),
  }
  const code = html.match(/<script>([\s\S]*?)<\/script>/)[1]
  new Function('document', 'location', 'window', 'setTimeout', code)(document, { protocol }, window, action => { later = action })
  const atOnce = [...shown]
  later()
  return { atOnce, afterwards: shown }
}

test('whoever opens the file or has a very old browser is told so, although boot.js does not run', () => {
  assert.deepEqual(shownWithoutBoot('file:', {}), { atOnce: [MESSAGES.file], afterwards: [MESSAGES.file] })
  assert.deepEqual(shownWithoutBoot('http:', {}), { atOnce: [], afterwards: [MESSAGES.old] })
  assert.deepEqual(shownWithoutBoot('http:', { __thespade: {} }), { atOnce: [], afterwards: [] })
})

test('both messages about missing acceleration give the same steps', () => {
  // With acceleration off, Chrome 155 has no WebGL2 at all, while other browsers draw it with the processor.
  const steps = id => element(id).match(/<ul>[\s\S]*<\/ul>/)?.[0]
  assert.equal(steps(MESSAGES.webgl), steps(MESSAGES.software))
  assert.match(steps(MESSAGES.webgl), /Chrome e Brave[\s\S]*Usa l’accelerazione grafica quando disponibile/)
  assert.match(steps(MESSAGES.webgl), /Firefox[\s\S]*Utilizza l’accelerazione hardware quando disponibile/)
})

test('player-facing text lives in the page, not in the script', () => {
  assert.doesNotMatch(script, /\.(textContent|innerText|innerHTML|title|placeholder)\s*=\s*['"`][^$]/)
  assert.doesNotMatch(script, /insertAdjacent|createTextNode|\balert\(/)
  assert.doesNotMatch(script.replace(/\/\/.*|\/\*[\s\S]*?\*\//g, ''), /[àèéìòù]/)
})
