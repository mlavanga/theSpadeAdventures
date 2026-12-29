import assert from 'node:assert/strict'
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { inflateSync } from 'node:zlib'
import { lookInto, playOn, startWitness } from '../tools/witness.mjs'

/** A server with a page and one file, and a witness in front of it. */
async function between(use) {
  const results = mkdtempSync(join(tmpdir(), 'witness-'))
  const asked = []
  const game = createServer((request, response) => {
    asked.push(`${request.method} ${request.url}`)
    response.writeHead(200, { 'content-type': 'text/html', 'content-security-policy': "script-src 'self'", 'x-full-length': '7' }).end(request.url === '/' ? '<html><head><title>Game</title>' : 'program')
  })
  await new Promise(done => game.listen(0, '127.0.0.1', done))
  const witness = await startWitness({ onward: `http://127.0.0.1:${game.address().port}`, results })
  try {
    await use({ witness, results, asked })
  } finally {
    witness.stop()
    game.close()
    game.closeAllConnections()
    rmSync(results, { recursive: true, force: true })
  }
}

/** What the script in the page does with orders, without a browser, until the witness has gone. A page that is told to go somewhere is another one from then on. */
async function pageAt(address, answers) {
  for (let page = 'first'; ;) {
    const next = await fetch(`${address}/witness/next?page=${page}`).then(order => order.json(), () => null)
    if (!next) return
    const { id, name, word } = next
    if (name === 'go') page = word
    else await fetch(`${address}/witness/done`, { method: 'POST', body: JSON.stringify({ id, ...answers(name, page, word) }) }).catch(() => {})
  }
}

test('the witness puts its script into the page, passes everything else on and writes down what it hears', () => between(async ({ witness: { address }, results, asked }) => {
  const page = await fetch(`${address}/`)
  assert.equal(page.headers.get('content-security-policy'), null, 'the page would not run a strange script')
  assert.match(await page.text(), /^<html><head><script src="\/witness\/page.js"><\/script><title>Game/)
  const file = await fetch(`${address}/gl/game.wasm`)
  assert.deepEqual([await file.text(), file.headers.get('x-full-length')], ['program', '7'])
  await fetch(`${address}/api/save`, { method: 'PUT', body: '{}' })
  assert.deepEqual(asked, ['GET /', 'GET /gl/game.wasm', 'PUT /api/save'])
  for (const own of ['/witness/page.js', '/plain']) assert.match(await (await fetch(`${address}${own}`)).text(), /witness\/next|<head|<!doctype/, own)
  await fetch(`${address}/witness/said`, { method: 'POST', body: JSON.stringify({ at: 12, level: 'error', text: 'no colour' }) })
  assert.match(readFileSync(join(results, 'said.txt'), 'utf8'), /12 error: no colour/)
}))

test('a page answers orders, and one that is on its way out is not asked any more', () => between(async ({ witness: { address, order } }) => {
  await assert.rejects(order('state', null, 50), /does not answer to state/, 'nobody is there yet')
  pageAt(address, (name, page) => (name === 'fails' ? { error: 'not here' } : { value: `${name} on ${page}` }))
  assert.equal(await order('state'), 'state on first')
  await order('go', 'second')
  assert.equal(await order('state'), 'state on second')
  await assert.rejects(order('fails'), /not here/)
}))

test('it plays on for some minutes, tells every half a minute how fast and how big the game is, and why it has ended', async () => {
  const play = async (minutes, { lasts = Infinity, draws = 60 } = {}) => {
    const [said, keys] = [[], []]
    let [at, presents] = [0, 1000]
    const order = async (name, word) => {
      if (name === 'state') return { presents, unfinished: 2, memoryMb: 480, boot: { failure: at > lasts ? 'no memory' : null } }
      keys.push(word.key)
      at += word.hold * 1000 + 100
      presents += (word.hold + 0.1) * draws
    }
    return { fault: await playOn({ order, minutes, say: text => said.push(text), now: () => at }), said, keys, at }
  }
  const whole = await play(2)
  assert.equal(whole.fault, '')
  assert.equal(whole.keys[0], 'Escape', 'the way ends on the page of the pause')
  assert.ok(['KeyW', 'KeyA', 'KeyD', 'Enter', 'Space', 'Tab'].every(key => whole.keys.includes(key)), `${whole.keys}`)
  assert.ok(whole.at >= 120_000 && whole.at < 130_000, `${whole.at} ms`)
  assert.equal(whole.said.length, 4)
  assert.match(whole.said[0], /^ {2}after 0\.5 min of play: 60 pictures a second, 2 batches unfinished, the program has 480 MB$/)
  assert.match((await play(2, { lasts: 40_000 })).fault, /^the game has ended within 1\.\d min of play: no memory$/)
  assert.match((await play(2, { draws: 0 })).fault, /^no picture for half a minute after 0\.5 min of play$/)
})

test('it looks at words and plain canvases, goes the way of the game by keys, and tries other canvases as long as the game cannot be seen', () => between(async ({ witness, results }) => {
  const isOpaque = page => decodeURIComponent(page).includes('"alpha":false')
  const isPlain = page => page === 'first' || page.startsWith('/plain')
  let shown = 'first'
  const [helped, pressed, itself] = [[], [], []]
  const keys = []
  let hasClicked = false
  let onItsWay = null
  // Two pixels, the lower one first: blue below red
  const pixels = Buffer.from([0, 0, 255, 255, 255, 0, 0, 255]).toString('base64')
  pageAt(witness.address, (name, page, word) => {
    shown = page
    if (name === 'help') helped.push(word)
    if (name === 'press') { itself.push(word); keys.push(`${word.key} by itself`) }
    // The browser is slow: a key is in the page only when it is asked for the second time.
    if (name === 'state' && onItsWay && onItsWay.looks-- === 0) { keys.push(onItsWay.key); onItsWay = null }
    if (name === 'state') return { value: isPlain(page) ? { plain: { count: 9, kinds: [{ name: 'red', pixel: [255, 0, 0, 255] }] } } : { hasCanvas: true, ready: true, boot: { failure: keys.length > 1 ? 'no memory' : null }, keys, presents: 5, unfinished: 1, memoryMb: 400 } }
    return { value: { presents: 5, canvas: [1, 2], colours: [[1, 0, 0, 1]], pixels } }
  })
  // The first time the screen has nothing to give, as it happens on a Mac that nobody sits at.
  let isReady = false
  const picture = file => {
    if (!isReady) {
      isReady = true
      throw new Error('could not create image from display')
    }
    const data = Buffer.alloc(isOpaque(shown) ? 9000 : 900)
    for (const at of [16, 20]) data.writeUInt32BE(100, at)
    writeFileSync(file, data)
  }
  const said = []
  // The first key goes to the address of the browser, because nobody has clicked into the page.
  const way = [{ name: 'title', after: 1, key: 'Enter' }, { name: 'menu', after: 1, hasClick: true, key: 'Enter' }, { name: 'forest', after: 1 }]
  const unseen = await lookInto({
    name: 'test', open: () => {}, picture, press: key => async () => { pressed.push(key); if (hasClicked) onItsWay = { key, looks: 1 } }, click: () => async () => { hasClicked = true }, way, witness, results, patience: 0.001, say: text => said.push(text),
  })
  assert.deepEqual(unseen, ['game'], said.join('\n'))
  assert.deepEqual(said.filter(text => text.includes('once more')), ['test: words once more: could not create image from display'])
  assert.deepEqual([helped, pressed, itself], [['lifted', 'alone', 'copied'], ['Enter', 'Enter'], [{ key: 'Enter', hold: 0.09 }]])
  assert.ok(said.includes('test: keys in the page: Enter by itself,Enter'), said.join('\n'))
  const pulse = '  5 pictures, 1 batches unfinished, the program has 400 MB'
  assert.deepEqual(said.filter(text => text.startsWith(pulse)), [pulse, pulse, `${pulse}, and it has ended: no memory`], 'beside every picture of the way')
  const files = readdirSync(results)
  for (const name of ['words-screen', 'canvas-screen', 'plain-screen', 'game-screen', 'game-canvas', 'way-01-title', 'way-03-forest', 'opaque-screen']) assert.ok(files.includes(`test-${name}.png`), `${name} of ${files}`)
  assert.ok(['test-plain.json', 'test-game.json'].every(name => files.includes(name)))
  assert.ok(said.includes('test: closed, the server has the game'), said.join('\n'))
  // The canvas gives its lowest row first, and a picture begins at the top.
  const drawn = readFileSync(join(results, 'test-way-03-forest.png'))
  const at = drawn.indexOf('IDAT')
  assert.deepEqual([...inflateSync(drawn.subarray(at + 4, at + 4 + drawn.readUInt32BE(at - 4)))], [0, 255, 0, 0, 0, 0, 0, 255])
}))
