import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { FORBIDDEN, KEYS, changesOf, deeds, dice, fits, isOpenToChance, keyOf, missesOf, sortLines } from '../chaos/helpers.mjs'

const first = (seed, count) => {
  const next = deeds(dice(seed))
  return Array.from({ length: count }, () => next.next().value)
}

test('the same seed mashes the same keys, another one does not', () => {
  assert.deepEqual(first(7, 500), first(7, 500))
  assert.notDeepEqual(first(7, 20), first(8, 20))
})

test('the dice are fair enough and stay below 1', () => {
  const { roll } = dice(3)
  const counts = Array(10).fill(0)
  for (let i = 0; i < 10_000; i++) counts[Math.floor(roll() * 10)]++
  for (const count of counts) assert.ok(count > 850 && count < 1150, `${counts}`)
})

test('every key of the game comes up, several at a time, and none that belongs to the browser', () => {
  const pressed = first(1, 20_000).flatMap(({ keys = [], key = [] }) => [...keys, key].flat())
  for (const key of Object.keys(KEYS)) assert.ok(pressed.includes(key), `${key} never comes up`)
  for (const key of new Set(pressed)) assert.ok(!FORBIDDEN.test(key), `${key} may leave the page`)
  for (const key of ['F5', 'F11', 'ControlLeft', 'AltLeft', 'MetaLeft', 'Backspace', 'BrowserBack', 'ContextMenu']) assert.match(key, FORBIDDEN)
  for (const key of ['KeyF', 'Digit5', 'Escape', 'Space']) assert.doesNotMatch(key, FORBIDDEN)
  const taps = first(1, 2000).filter(({ kind }) => kind === 'tap')
  assert.ok(taps.some(({ keys }) => keys.length >= 4))
  for (const { keys } of taps) assert.equal(new Set(keys).size, keys.length, 'one key twice at the same time')
})

test('these are the keys of the game, and all of them are mashed except the one for the full screen, which has a step of its own', () => {
  const source = readFileSync(new URL('../../crates/core/src/controls.rs', import.meta.url), 'utf8')
  const names = Object.fromEntries([...source.matchAll(/^\s+(\w+) = "(\w+)",$/gm)].map(([, name, key]) => [name, key]))
  const usual = [...source.matchAll(/Self::(\w+) => &\[([^\]]+)\]/g)]
  assert.equal(usual.length, Object.keys(names).length)
  assert.ok(usual.length > 10)
  for (const [, name, list] of usual) {
    const codes = list.match(/\w+/g)
    assert.equal(keyOf({ keys: {} }, names[name]), codes[0])
    for (const code of codes) assert.equal(code in KEYS, code !== 'KeyF', code)
  }
})

test('both buttons click and drag, the wheel turns both ways, and every place lies in the window', () => {
  const all = first(2, 5000)
  for (const kind of ['tap', 'hold', 'click', 'drag', 'wheel']) assert.ok(all.some(deed => deed.kind === kind), `no ${kind}`)
  for (const kind of ['click', 'drag']) {
    const buttons = new Set(all.filter(deed => deed.kind === kind).map(({ button }) => button))
    assert.deepEqual([...buttons].sort(), ['left', 'right'], kind)
  }
  const turns = all.filter(({ kind }) => kind === 'wheel').map(({ notches }) => notches)
  assert.ok(turns.some(notches => notches > 0) && turns.some(notches => notches < 0) && !turns.includes(0))
  for (const place of all.flatMap(({ at, from, to }) => [at, from, to]).filter(Boolean)) {
    assert.ok(place.every(share => share >= 0 && share < 1), `${place}`)
  }
})

test('nothing is left to chance where one key could begin a new game', () => {
  for (const phase of ['Running', 'Paused', 'Talking', 'Fallen']) assert.ok(isOpenToChance({ screen: 'InGame', phase }))
  for (const screen of ['Loading', 'Title', 'MainMenu', 'CharacterSelect']) assert.ok(!isOpenToChance({ screen, phase: null }))
  assert.ok(!isOpenToChance({ screen: 'InGame', phase: null }))
  assert.ok(!isOpenToChance(null))
})

const line = (at, type, text, url = '') => ({ at, type, text, url })
const REFUSED = 'Failed to load resource: net::ERR_CONNECTION_REFUSED'
const API = 'http://localhost:41234/api/save'

test('a request in vain is expected only while the server is away', () => {
  const outages = [{ from: 1000, to: 5000 }]
  const lines = [line(500, 'error', REFUSED, API), line(1500, 'error', REFUSED, API), line(9000, 'error', REFUSED, API)]
  const { faults, expected } = sortLines(lines, outages)
  assert.deepEqual(faults.map(({ at }) => at), [500, 9000])
  assert.deepEqual(expected.map(({ at }) => at), [1500])
  // A server that has not come back yet
  assert.equal(sortLines([line(9000, 'error', REFUSED, API)], [{ from: 1000, to: null }]).expected.length, 1)
})

test('while the server is away only its saved games may fail, and nothing else', () => {
  const outages = [{ from: 0, to: null }]
  const isFault = (type, text, url) => sortLines([line(10, type, text, url)], outages).faults.length === 1
  assert.ok(isFault('error', REFUSED, 'http://localhost:41234/assets/models/troll.glb'), 'a part of the forest is missing')
  assert.ok(isFault('error', 'panicked at crates/hud/src/notes.rs:12:3: index out of bounds', ''))
  assert.ok(isFault('log', '%cERROR%c bevy_asset%c Failed to load asset color: red', ''))
  assert.ok(isFault('error', 'Uncaught TypeError: Failed to fetch', ''))
  assert.ok(isFault('error', 'WebGL: CONTEXT_LOST_WEBGL: loseContext: context lost', ''))
})

test('the game may warn that it cannot save, but only then', () => {
  const failed = '%cWARN%c crates/net/src/desk.rs:349%c save: TypeError: Failed to fetch. Next attempt in 2 s color: orange'
  assert.equal(sortLines([line(10, 'log', failed)], [{ from: 0, to: 20 }]).expected.length, 1)
  assert.equal(sortLines([line(10, 'log', failed)], []).faults.length, 1)
})

test('other warnings are only worth a look, and what a browser on this chip always says is not even that', () => {
  const missing = '%cWARN%c /x/bevy_pbr-0.20.1/src/atmosphere/mod.rs:241%c AtmospherePlugin not loaded. GPU lacks support for compute shaders.'
  const lines = [line(1, 'log', missing), line(2, 'log', '%cWARN%c a%c b'), line(3, 'log', 'hello'), line(4, 'warning', 'slow')]
  const { faults, remarks } = sortLines(lines, [])
  assert.equal(faults.length, 0)
  assert.deepEqual(remarks.map(({ at }) => at), [2, 4])
})

test('the picture fits the window if canvas, game and forest agree about it', () => {
  const view = { inner: [400, 300], box: [0, 0, 400, 300], canvas: [400, 300], density: 1 }
  const state = { size: [400, 300], pixels: [320, 240] }
  assert.deepEqual(missesOf(view, state), [])
  assert.match(missesOf(view, { ...state, size: [1280, 720] })[0], /1280 x 720/)
  assert.match(missesOf({ ...view, box: [0, 0, 400, 280] }, state)[0], /400 x 280/)
  assert.match(missesOf({ ...view, canvas: [200, 150] }, state)[0], /200 x 150/)
  assert.match(missesOf(view, { ...state, pixels: [320, 180] })[0], /320 x 180/)
  // A screen with twice as many pixels, and a forest whose size is rounded to full pixels
  assert.deepEqual(missesOf({ ...view, canvas: [800, 600], density: 2 }, { ...state, pixels: [321, 240] }), [])
})

test('a text fits if nothing of it lies beyond the rim of the window', () => {
  assert.ok(fits({ at: [50, 20], size: [80, 20] }, [400, 300]))
  assert.ok(!fits({ at: [30, 20], size: [80, 20] }, [400, 300]))
  assert.ok(!fits({ at: [50, 295], size: [80, 20] }, [400, 300]))
})

test('a key is the one that the settings say', () => {
  assert.equal(keyOf({ keys: {} }, 'mappa'), 'KeyM')
  assert.equal(keyOf({ keys: { mappa: { code: 'KeyJ', label: 'J' } } }, 'mappa'), 'KeyJ')
  assert.throws(() => keyOf({ keys: {} }, 'volare'), /volare/)
})

test('the mashing says which settings it has changed', () => {
  const before = { language: null, volume: 0.8, keys: {}, learnt: [] }
  assert.deepEqual(changesOf(before, { ...before, learnt: ['impara-corri'] }), [])
  assert.deepEqual(changesOf(before, { ...before, volume: 0.5, keys: { cura: { code: 'KeyT', label: 'T' } } }),
    ['volume 0.8 -> 0.5', 'keys {} -> {"cura":{"code":"KeyT","label":"T"}}'])
})
