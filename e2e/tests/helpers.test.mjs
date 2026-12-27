import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { deflateSync } from 'node:zlib'
import {
  angleOf, brief, checksum, complaintsOf, dearest, flatDistance, heading, isOfOneColour, lostBetween, nearestOnHisLevel, nextVine, readTexts, summary, turnBetween, turned,
  viewAngle,
} from '../play/helpers.mjs'
import { Player } from '../play/player.mjs'

const near = (actual, expected) => actual.forEach((value, i) => assert.ok(Math.abs(value - expected[i]) < 1e-6, `${actual} is not ${expected}`))

test('a black picture is noticed at any size, and a page with a few words is not taken for one', () => {
  // The beginning of a PNG with its width and height, and the packed pixels: that is nearly all that such a file is made of.
  const png = (width, height, colourOf) => {
    const pixels = Buffer.alloc((width * 3 + 1) * height)
    for (let i = 0; i < pixels.length; i++) pixels[i] = colourOf(i)
    const head = Buffer.alloc(33)
    head.writeUInt32BE(width, 16)
    head.writeUInt32BE(height, 20)
    return Buffer.concat([head, deflateSync(pixels)])
  }
  for (const [width, height] of [[720, 412], [1280, 720], [2340, 1080]]) {
    assert.ok(isOfOneColour(png(width, height, () => 0)), `${width} x ${height}, black`)
    // One pixel in a hundred belongs to a letter.
    assert.ok(!isOfOneColour(png(width, height, i => (i * 7919) % 100 < 1 ? i % 251 : 0)), `${width} x ${height}, with words`)
  }
})

test('directions lie on the map and turn to the left', () => {
  near(heading([1, 5, 1], [1, 9, 4]), [0, 0, 1])
  near(heading([1, 5, 1], [1, 9, 1]), [0, 0, 0])
  near(turned([0, 0, 1], 90), [1, 0, 0])
  for (const angle of [-170, -90, 0, 30, 180]) {
    assert.ok(Math.abs(turnBetween(angleOf(turned([0, 0, 1], angle)), angle)) < 1e-6)
  }
  assert.equal(flatDistance([0, 7, 0], [3, 0, 4]), 5)
})

test('a turn takes the short way round', () => {
  assert.equal(turnBetween(170, -170), 20)
  assert.equal(turnBetween(-170, 170), -20)
  assert.equal(turnBetween(350, 10), 20)
})

test('the view lies between the two points next to the middle of the picture', () => {
  const hidden = { angle: 90, x: null }
  near([viewAngle([hidden, { angle: 0, x: 0.4 }, { angle: 15, x: 0.6 }, { angle: 30, x: 0.9 }])], [7.5])
  near([viewAngle([{ angle: 345, x: 0.4 }, { angle: 0, x: 0.6 }])], [352.5])
  assert.equal(viewAngle([hidden, { angle: 45, x: 0.7 }]), 45)
  assert.equal(viewAngle([hidden]), null)
})

test('texts are read from Fluent files', () => {
  const texts = readTexts('# Menu\nmenu-nuova = Nuova partita\nmenu-continua = Continua\n', 'caduta-titolo = { $eroe ->\n    [ambra] Caduta\n}\nx = y = z\n')
  assert.equal(texts['menu-nuova'], 'Nuova partita')
  assert.equal(texts['menu-continua'], 'Continua')
  assert.equal(texts.x, 'y = z')
})

test('the next vine is within reach, new, no ladder, and leads towards the goal', () => {
  const vine = (index, x, z, is_ladder = false) => ({ index, anchor: [x, 23, z], tip: [x, 11, z], is_ladder })
  const vines = [vine(1, 0, -8), vine(2, 8, 0), vine(3, 2, 0, true), vine(4, 30, 0)]
  const feet = [0, 10, 0]
  assert.equal(nextVine(vines, feet, [70, 10, 0], new Set()).index, 2)
  assert.equal(nextVine(vines, feet, [70, 10, 0], new Set([2])).index, 1)
  assert.equal(nextVine(vines, feet, [70, 10, 0], new Set([1, 2])), null)
  // Everything hangs too high for somebody on the ground.
  assert.equal(nextVine(vines, [0, -1, 0], [70, 10, 0], new Set()), null)
})

test('an enemy on the ground is no matter for whoever is up in the trees', () => {
  const enemy = (kind, height, life = 5) => ({ kind, at: [3, height, 0], life: [life, 5] })
  const enemies = [enemy('fallen', 11, 0), enemy('below', 0), enemy('here', 10.5)]
  assert.equal(nearestOnHisLevel({ hero: { at: [0, 11, 0], height: 11 }, enemies }).kind, 'here')
  assert.equal(nearestOnHisLevel({ hero: { at: [0, 11, 0], height: 11 }, enemies: enemies.slice(0, 2) }), null)
  // On a slope both stand on the ground, however much lower one of them is.
  assert.equal(nearestOnHisLevel({ hero: { at: [0, 11, 0], height: 0 }, enemies }).kind, 'below')
})

test('whatever is lost by a restart is named', () => {
  const saved = { hero: 'ambra', level: 2, experience: 40, seeds_found: 1, difficulty: 'facile', enemies_defeated: 3, place: [1, 2, 3] }
  const hero = { id: 'ambra', at: [1.5, 2, 3] }
  assert.deepEqual(lostBetween(saved, hero, { ...saved }), [])
  assert.deepEqual(lostBetween(saved, hero, { ...saved, level: 1 }), ['level: 2 became 1'])
  assert.deepEqual(lostBetween(saved, { id: 'toro', at: [1, 2, 3] }, { ...saved }), ['hero: ambra became toro'])
  assert.deepEqual(lostBetween(saved, { id: 'ambra', at: [1, 2, 33] }, { ...saved }), ['place: 30.0 m away from where the hero was'])
})

test('a state is told in one line, even an empty one', () => {
  assert.equal(brief(null), 'the game gives no state')
  assert.equal(brief({ screen: 'Loading', loading: 0.5 }), 'Loading, 50 % loaded')
  const hero = { id: 'iara', at: [1, 2, 3], way: 'Free', life: [80, 100] }
  assert.equal(brief({ screen: 'InGame', phase: 'Running', hero, action: 'Attack', saving: 'Failed' }),
    'InGame/Running, iara at 1.0 2.0 3.0, Free, life 80, Enter: Attack, saving: Failed')
})

test('an error in the log of the game counts, in every browser and in the desktop program', () => {
  const chrome = 'log: %cERROR%c crates/ui/src/look/mod.rs:46%c no symbols: broken color: red; background: #444 color: gray; font-style: italic color: inherit'
  const firefox = 'log: ERROR  crates/ui/src/look/mod.rs:46  no symbols: broken'
  const desktop = '2026-12-24T02:24:01.123456Z ERROR ts_ui::look: no symbols: broken'
  for (const message of [chrome, firefox, desktop]) assert.equal(complaintsOf([message]).faults.length, 1, message)
  const later = desktop.replace('01.1', '07.9')
  assert.deepEqual(complaintsOf([desktop, later]), { faults: ['ERROR ts_ui::look: no symbols: broken'], remarks: [] })
})

test('what is no fault of the game is at most a remark', () => {
  const missing = 'error: Failed to load resource: the server responded with a status of 404 (Not Found)'
  const pointer = 'ERROR bevy_winit::system: could not set cursor position: os error'
  const sound = 'ERROR rodio::stream: audio stream error: Buffer underrun/overrun occurred.'
  const messages = [
    'log: %cWARN%c crates/net/src/desk.rs:279%c save: TimeoutError: signal timed out color: orange', 'warning: GL_ERROR',
    '2026-12-24T02:24:01.123456Z  INFO ts_render::pace: 3D image 1408 x 792', missing, `2026-12-24T02:24:02Z ${pointer}`, `2026-12-24T02:24:03Z ${sound}`,
  ]
  assert.deepEqual(complaintsOf(messages), { faults: [], remarks: [missing, pointer, sound] })
  // The step two-devices wants to see this answer.
  assert.deepEqual(complaintsOf([missing.replace('404 (Not Found)', '409 (Conflict)')]), { faults: [], remarks: [] })
})

test('a game that has stopped ends the step at once with the reason, whoever noticed it', async () => {
  const states = [
    { screen: 'InGame', failure: 'the forest is lost', boot: { failure: null } },
    // The page around the game notices a lost graphics card; the game itself does not.
    { screen: 'Title', failure: null, boot: { failure: 'WebGL context lost' } },
    // The program was never there.
    { ready: false, boot: { failure: 'Error: 404 gl/thespade_bg.wasm' } },
  ]
  for (const state of states) {
    const reason = state.failure ?? state.boot.failure
    const player = new Player({ state: async () => state }, {})
    await assert.rejects(player.until('the menu', () => true, { seconds: 0 }), { message: `the game has stopped: ${reason}` })
    // The file with the state of this step says it as well.
    assert.equal(player.state, state)
    assert.ok(brief(state).endsWith(`failure: ${reason}`), brief(state))
  }
})

test('the checksum is the one of the game', () => {
  for (const name of ['save', 'settings']) {
    const text = readFileSync(new URL(`../../crates/save/samples/v1/${name}.json`, import.meta.url), 'utf8')
    const content = text.slice(text.indexOf('"content":') + 10).trim().slice(0, -1).trim()
    const { version, checksum: written } = JSON.parse(text)
    assert.equal(checksum(version, content), written)
  }
})

test('frames are summed up', () => {
  const times = Array.from({ length: 101 }, (_, i) => 101 - i)
  assert.deepEqual(summary(times), { seconds: 5.2, frames: 101, rate: 19.6, p95: 96, p99: 100, longest: 101 })
})

test('the part with the most work is found, also where one cannot tell', () => {
  const parts = { look: { work: { game: 10, rules: 0.6 } }, fight: { work: { game: 12.3, rules: 0.9 } }, seed: { work: { game: null, rules: 0.7 } }, broken: {} }
  assert.deepEqual(dearest(parts, 'game'), { part: 'fight', ms: 12.3 })
  assert.deepEqual(dearest(parts, 'rules'), { part: 'fight', ms: 0.9 })
  assert.equal(dearest({ look: { work: { game: null } } }, 'game'), undefined)
})
