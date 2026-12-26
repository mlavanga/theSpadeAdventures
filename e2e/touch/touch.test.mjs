// What the player with fingers knows without a game: where the buttons are, where a thumb goes, what a key means for a hand.
//   node --test e2e/touch/touch.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { inflateSync } from 'node:zlib'
import { Player } from '../play/player.mjs'
import { SCREENS, Fingers, byTouch, isOn, padsOf, screenOf, thumbFor } from '../play/touch.mjs'
import { playInApp, pngOf } from './app.mjs'
import { PretendPhone } from './phone/pretend.mjs'
import { growthOf, isWhole, movesOf } from './steps.mjs'

const DEVICES = Object.entries(SCREENS)
const distance = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1])

test('the buttons of every device lie on the glass, for fingers, and none on another one', () => {
  for (const [name, { size: [width, height] }] of DEVICES) {
    const pads = padsOf([width, height], { sap: 3 })
    assert.deepEqual(Object.keys(pads).sort(), ['Digit2', 'Enter', 'Escape', 'KeyC', 'KeyH', 'KeyM', 'ShiftLeft', 'Space', 'Tab'].sort(), name)
    for (const [key, { at: [x, y], size }] of Object.entries(pads)) {
      assert.ok(size >= 44.9, `${name}: ${key} is ${size.toFixed(1)} wide`)
      assert.ok(x + size / 2 <= width - 16 && y + size / 2 <= height - 16 && x > width / 2 && y - size / 2 >= 16, `${name}: ${key} at ${x} ${y}`)
      // The left thumb has its own part.
      assert.ok(x - size / 2 > 0.45 * width, `${name}: ${key} in the part of the stick`)
    }
    const all = Object.entries(pads)
    for (const [i, [one, a]] of all.entries()) {
      for (const [other, b] of all.slice(i + 1)) {
        assert.ok(distance(a.at, b.at) >= (a.size + b.size) / 2 + 8, `${name}: ${one} and ${other} are ${distance(a.at, b.at).toFixed(1)} apart`)
      }
    }
  }
})

test('the big button lies in the lower right corner, on a tablet a hand higher', () => {
  const [phone, tablet] = [SCREENS.phone, SCREENS.tablet].map(({ size }) => ({ size, pad: padsOf(size, { sap: 0 }).Enter }))
  // Measured in the pictures of the app on both devices
  assert.ok(distance(phone.pad.at, [891 - 59, 411 - 59]) < 1.5, `${phone.pad.at}`)
  assert.ok(distance(tablet.pad.at, [1280 - 59, 854 - 119]) < 1.5, `${tablet.pad.at}`)
})

test('without Linfa there is no button for it, and the game itself knows better if it says where they are', () => {
  assert.equal(padsOf(SCREENS.phone.size, { sap: 0 }).KeyH, undefined)
  assert.ok(padsOf(SCREENS.phone.size, { sap: 1 }).KeyH)
  const told = padsOf(SCREENS.phone.size, { pads: [{ key: 'Enter', at: [700, 300], size: 90 }] })
  assert.deepEqual(told, { Enter: { at: [700, 300], size: 90 } })
  // The game calls them by its own keys, the steps by those that a person would press.
  const names = ['KeyP', 'Digit1', 'KeyM'].map(key => ({ key, at: [0, 0], size: 50 }))
  assert.deepEqual(Object.keys(padsOf(SCREENS.phone.size, { pads: names })), ['Escape', 'Digit2', 'KeyM'])
})

test('a thumb goes up to run ahead, to the left to run to the left', () => {
  const is = (a, b) => assert.ok(distance(a, b) < 0.01, `${a} instead of ${b}`)
  is(thumbFor(0, [100, 300]), [100, 248])
  is(thumbFor(90, [100, 300]), [48, 300])
  is(thumbFor(-90, [100, 300]), [152, 300])
  is(thumbFor(180, [100, 300]), [100, 352])
})

/** A game that stands still and writes down every touch. The camera looks along +z, so that +x is to the left. */
class Glass {
  constructor(state = {}) {
    this.told = []
    this.state_ = {
      screen: 'InGame', phase: 'Running', frame: 0, size: SCREENS.phone.size, texts: [], vines: [], enemies: [],
      hero: { at: [0, 0, 0], way: 'Free', weapon: 0, is_on_ground: true, height: 0, energy: [100, 100], recharge: [0, 0], life: [100, 100] },
      game: { sap: 1 }, ...state,
    }
  }
  async state() { this.state_.frame += 30; return structuredClone(this.state_) }
  async touch(id, phase, x, y) { this.told.push([id, phase, Math.round(x), Math.round(y)]) }
  async send(...orders) {
    const [width, height] = this.state_.size
    return orders.map(({ project: [x, y, z] }) => {
      if (z <= 0.1) return { ok: true, at: null }
      const at = [width / 2 - (x / z) * height, height / 2 + ((1.5 - y) / z) * height]
      return { ok: true, at: at[0] < 0 || at[0] > width ? null : at }
    })
  }
}
const TEXTS = {
  'aiuto-scegli': 'Scegli', 'prova-titolo': 'Quanto', 'difficolta-facile': 'Facile', 'pausa-riprendi': 'Riprendi', 'aiuto-riprendi': 'Riprendi',
  'aiuto-indietro': 'Indietro', 'aiuto-salta': 'Salta', 'pausa-salva': 'Salva', 'aiuto-conferma': 'Conferma',
}
async function hand(state) {
  const glass = new Glass(state)
  const player = new Fingers(glass, TEXTS)
  await player.look()
  return { glass, player }
}

test('a key is a finger on the button that does the same', async () => {
  const { glass, player } = await hand()
  const pads = padsOf(glass.state_.size, { sap: 1 })
  for (const [key, pad] of [['Enter', 'Enter'], ['Tab', 'Tab'], ['Space', 'Space'], ['KeyH', 'KeyH'], ['KeyP', 'Escape'], ['Digit2', 'Digit2']]) {
    glass.told = []
    await player.press(key, 1)
    const [x, y] = pads[pad].at.map(Math.round)
    assert.deepEqual(glass.told.map(([, ...rest]) => rest), [['start', x, y], ['end', x, y]], key)
  }
  // It holds that weapon already.
  glass.told = []
  await player.press('Digit1', 1)
  assert.deepEqual(glass.told, [])
  await assert.rejects(player.press('F12', 1), /no button/)
})

test('the thumb leads the hero while another finger strikes, and both lift at last', async () => {
  const { glass, player } = await hand()
  await player.pointAhead([0, 0, 1])
  await player.run(true)
  const [start, move] = glass.told
  assert.equal(start[1], 'start')
  assert.ok(start[2] < 0.45 * 891 && start[3] > 0.25 * 411, 'in the part of the stick')
  assert.deepEqual([move[1], Math.abs(move[2] - start[2]) <= 1, start[3] - move[3]], ['move', true, 52])
  await player.press('Enter', 1)
  assert.notEqual(glass.told[2][0], start[0], 'another finger')
  assert.equal(glass.told.length, 4)
  await player.pointAhead([1, 0, 0])
  await player.run(true)
  const last = glass.told.at(-1)
  assert.deepEqual([last[0], last[1], start[2] - last[2]], [start[0], 'move', 52])
  await player.letGoOfEverything()
  assert.deepEqual(glass.told.at(-1).slice(0, 2), [start[0], 'end'])
  const still = glass.told.length
  await player.letGoOfEverything()
  assert.equal(glass.told.length, still, 'nothing lies on the glass any more')
})

test('hands on a vine push the swing at once, and the thumb is gone before he lands', async () => {
  const { glass, player } = await hand({ hero: { at: [0, 5, 0], way: 'Vine(3)', weapon: 0, is_on_ground: false, height: 5 } })
  await player.pointAhead([0, 0, 1])
  assert.equal(glass.told.at(-1)?.[1], 'move')
  await player.look()
  assert.equal(glass.told.at(-1)?.[1], 'move', 'as long as he hangs there')
  glass.state_.hero.way = 'Free'
  await player.look()
  assert.equal(glass.told.at(-1)?.[1], 'end')
  // Whoever is asked to run keeps running from a vine on.
  glass.state_.hero.way = 'Vine(3)'
  await player.look()
  await player.run(true)
  glass.state_.hero.way = 'Free'
  await player.look()
  assert.equal(glass.told.at(-1)?.[1], 'move')
})

test('a tap goes to what a player sees, never to what lies under a button', async () => {
  const { player } = await hand()
  const { size } = player.state
  const pad = padsOf(size, { sap: 1 }).Space
  const [seen] = await player.placesOf([[0, 1.5, 10]])
  assert.ok(seen, 'the middle of the picture is free')
  assert.ok(isOn(pad, pad.at) && isOn(pad, [pad.at[0] + pad.size / 2 + 7, pad.at[1]]) && !isOn(pad, [pad.at[0] + pad.size / 2 + 12, pad.at[1]]))
  // A place that the camera shows exactly there
  const z = 10
  const x = -((pad.at[0] - size[0] / 2) / size[1]) * z
  const y = 1.5 - ((pad.at[1] - size[1] / 2) / size[1]) * z
  assert.deepEqual(await player.placesOf([[x, y, z]]), [null])
})

test('a tap stays short however slow the game is', async () => {
  const { glass, player } = await hand()
  const times = []
  glass.touch = async (id, phase) => { times.push([phase, Date.now()]); await new Promise(done => setTimeout(done, 400)) }
  await player.tap([400, 200])
  const [[start, from], [end, to]] = times
  assert.deepEqual([start, end], ['start', 'end'])
  assert.ok(to - from < 250, `${to - from} ms`)
  assert.equal(player.touching.size, 0)
})

test('a drag turns the view as far as a mouse would, or as far as the glass goes, and starts beside every button', async () => {
  for (const [name, { size }] of DEVICES) {
    for (const pixels of [200, -200, 420, -420]) {
      const { glass, player } = await hand({ size })
      await player.drag(pixels)
      const [first, last] = [glass.told[0], glass.told.at(-1)]
      assert.deepEqual([first[1], last[1]], ['start', 'end'])
      assert.ok(first[2] >= 0.45 * size[0], `${name}: not the stick`)
      for (const [key, pad] of Object.entries(padsOf(size, { sap: 3 }))) assert.ok(!isOn(pad, [first[2], first[3]]), `${name}: ${key}`)
      assert.ok(last[2] >= 0 && last[2] <= size[0], `${name}: on the glass`)
      const way = last[2] - first[2]
      assert.equal(Math.sign(way), Math.sign(pixels))
      // The first 12 pixels of a finger do not count, and each of the others turns by 0.0055 instead of 0.005.
      const wanted = 12 + Math.abs(pixels) / 1.1
      const longest = size[0] * 0.53 - 12
      assert.ok(Math.abs(Math.abs(way) - Math.min(wanted, longest)) <= 1.5, `${name}: ${way} instead of ${wanted}`)
    }
  }
})

test('on a page the same keys are taps on what stands there', async () => {
  const text = (text, at) => ({ text, at, size: 20 })
  const cases = [
    ['the title', { screen: 'Title', phase: null, hero: null, texts: [] }, 'Enter', [446, 206]],
    ['the heroes', { screen: 'CharacterSelect', phase: null, hero: null, texts: [text('Scegli', [800, 380])] }, 'Enter', [800, 380]],
    ['the difficulty', {
      screen: 'CharacterSelect', phase: null, hero: null, texts: [text('Scegli', [800, 380]), text('Quanto', [400, 50]), text('Facile', [200, 200])],
    }, 'Enter', [200, 200]],
    ['the pause', { phase: 'Paused', texts: [text('Riprendi', [300, 100])] }, 'Escape', [300, 100]],
    ['a page of a tablet', { phase: 'Paused', texts: [text('Indietro', [90, 800])] }, 'Escape', [90, 800]],
    // On a phone there is only an arrow at the upper left.
    ['a page of a phone', { phase: 'Paused', texts: [] }, 'Escape', [70, 37]],
  ]
  for (const [what, state, key, at] of cases) {
    const { glass, player } = await hand(state)
    await player.press(key, 1)
    assert.equal(glass.told.length, 2, what)
    assert.ok(distance(glass.told[0].slice(2), at) < 2, `${what}: ${glass.told[0]} instead of ${at}`)
  }
})

test('a row that is still below is brought into the picture first', async () => {
  const { glass, player } = await hand({ phase: 'Paused', texts: [{ text: 'Salva', at: [400, 520], size: 20 }] })
  // The list follows the finger.
  const touch = glass.touch.bind(glass)
  let last = null
  glass.touch = async (id, phase, x, y) => {
    if (phase === 'move') glass.state_.texts[0].at[1] += y - last
    last = y
    return touch(id, phase, x, y)
  }
  let isSaved = false
  await player.choose('pausa-salva', 'the saved game', () => {
    const [start] = glass.told.slice(-2)
    isSaved = glass.told.at(-1)?.[1] === 'end' && Math.abs(start[3] - glass.state_.texts[0].at[1]) < 2 && start[1] === 'start'
    return isSaved
  }, { seconds: 10 })
  assert.ok(glass.told.at(-1)[3] < 411 - 20, 'tapped where it can be seen')
})

test('a button at the edge of a page that does not follow the finger is tapped where it is', async () => {
  // The first entry of the pause on a screen where all eight stand below each other: half of it is above the edge.
  const { glass, player } = await hand({ phase: 'Paused', texts: [{ text: 'Riprendi', at: [97, 20], size: [80, 25] }] })
  const isTapped = () => {
    const [start, end] = glass.told.slice(-2)
    return end?.[1] === 'end' && start[1] === 'start' && [start, end].every(([, , x, y]) => distance([x, y], [97, 20]) < 2)
  }
  await player.choose('pausa-riprendi', 'the game to go on', isTapped, { seconds: 5 })
  assert.equal(glass.told.filter(([, phase]) => phase === 'start').length, 2, 'one try to pull the page, then the tap')
})

const LADDER = { index: 7, is_ladder: true, tip: [0, 0, 6], anchor: [0, 12, 6] }
/** The hero within reach of it */
const BELOW = { at: [0, 0, 4], way: 'Free', is_on_ground: true, action: 'Grab(7)' }

/**
 * A forest with one ladder right ahead, in a game that tells only now and then what has happened, as on a slow computer. A tap on the ladder sends
 * the hero there, any other tap sends him away from it. `ends`: the height at which every climb ends. `grabs`: whether he takes hold by himself.
 * `isBelow`: whether he stands within reach of it from the beginning.
 */
class SlowForest extends Glass {
  constructor({ ends = [10], grabs = true, isBelow = false } = {}) {
    super({ action: 'LetGo' })
    Object.assign(this, { ends, grabs, next: 0, way: isBelow ? [BELOW] : [], taps: 0, strays: 0, orders: 0 })
  }

  async state() {
    if (Date.now() >= this.next) {
      this.next = Date.now() + 100
      this.state_.frame += 3
      const { action = 'LetGo', ...hero } = this.way.shift() ?? { ...this.state_.hero, action: this.state_.action }
      this.state_.action = action
      Object.assign(this.state_.hero, hero)
    }
    return structuredClone(this.state_)
  }

  async touch(id, phase, x, y) {
    if (phase !== 'end') return
    const { hero, size, action } = this.state_
    const stand = { at: hero.at, way: 'Free', is_on_ground: true, action }
    const up = () => {
      const y = this.ends.shift()
      return [{ way: 'Climb(7, 0.0)', is_on_ground: true }, { at: [0, 5, 6], way: 'Climb(7, 3.0)', is_on_ground: false }, { at: [0, y, 6], way: 'Free', is_on_ground: true }]
    }
    if (isOn(padsOf(size, { sap: 1 }).Enter, [x, y])) {
      this.orders++
      this.way = up()
    } else if (Math.abs(x - size[0] / 2) < 5) {
      this.taps++
      // For nine pictures nothing shows that he has understood. Before he takes hold he stands there for a moment.
      this.way = [stand, stand, stand, { ...stand, at: [0, 0, 2] }, BELOW, BELOW, ...(this.grabs ? up() : [])]
    } else {
      this.strays++
      this.way = [stand, stand, stand, { ...stand, at: [3, 0, 0] }]
    }
  }
}

/** Five times as hurried as in earnest. */
const climber = async forest => {
  const player = new Fingers(forest, TEXTS, 0.2)
  await player.look()
  return player
}

test('one tap on a ladder is enough, however late the game tells that the hero is on his way', async () => {
  const forest = new SlowForest()
  const player = await climber(forest)
  const state = await player.climb(LADDER)
  assert.equal(state.hero.at[1], 10)
  assert.deepEqual([forest.taps, forest.strays, forest.orders], [1, 0, 0], 'taps on the ladder, beside it, on the big button')
})

test('as long as the big button offers the ladder nobody taps beside it: that button leads up', async () => {
  const forest = new SlowForest({ grabs: false })
  const player = await climber(forest)
  await player.climb(LADDER)
  assert.deepEqual([forest.taps, forest.strays, forest.orders], [1, 0, 1], 'taps on the ladder, beside it, on the big button')
  assert.match(player.notes.join(), /vine 7/)
  // Also if the vine itself cannot be tapped, because a trunk hides it
  const near = new SlowForest({ isBelow: true })
  await (await climber(near)).getOnto(LADDER, ({ hero }) => hero.way.startsWith('Climb'), 'the hero on the ladder', { isHidden: true })
  assert.deepEqual([near.taps, near.strays, near.orders], [0, 0, 1], 'taps on the ladder, beside it, on the big button')
})

test('a hero who comes down a ladder again climbs once more, but not for ever', async () => {
  const forest = new SlowForest({ ends: [0, 10] })
  const player = await climber(forest)
  assert.equal((await player.climb(LADDER)).hero.at[1], 10)
  assert.match(player.notes.join(), /came down ladder 7/)
  await assert.rejects((await climber(new SlowForest({ ends: [0, 0, 0, 10] }))).climb(LADDER), /came down ladder 7 3 times/)
})

test('texts that say the same are compared each with itself, and a map has grown only if its names are farther apart', () => {
  const page = (...places) => ({ texts: places.map(at => ({ text: '?', at, size: [6, 16] })) })
  const [whole, shifted, larger] = [page([100, 100], [200, 100], [100, 300]), page([70, 140], [170, 140], [70, 340]), page([50, 50], [300, 50], [50, 550])]
  assert.deepEqual(movesOf(whole, shifted).map(({ by }) => Math.round(by)), [50, 50, 50])
  assert.equal(growthOf(movesOf(whole, shifted)).toFixed(2), '1.00')
  assert.equal(growthOf(movesOf(whole, larger)).toFixed(2), '2.50')
  assert.deepEqual(movesOf(whole, page([100, 100])), [], 'nobody knows which one is gone')
})

test('whoever plays with keys gets fingers and stays the same one', async () => {
  class Hurried extends Player {
    constructor(...all) { super(...all); this.end = Infinity }
    until(what, isTrue, options) { if (Date.now() > this.end) throw new Error('no time is left'); return super.until(what, isTrue, options) }
  }
  const glass = new Glass()
  const told = []
  const driver = {
    state: () => glass.state(),
    async send(...orders) {
      told.push(...orders.filter(({ touch }) => touch))
      return glass.send(...orders.filter(({ project }) => project))
    },
    key: async () => assert.fail('a key'),
  }
  const player = new Hurried(driver, TEXTS)
  const twin = byTouch(player)
  await twin.look()
  assert.equal(player.state.hero.way, 'Free', 'both know what one has seen')
  await twin.pointAhead([0, 0, 1])
  await twin.run(true)
  await twin.press('Space', 1)
  await twin.letGoOfEverything()
  assert.deepEqual(told.map(({ touch: [id, phase] }) => `${id} ${phase}`), ['1 start', '1 move', '2 start', '2 end', '1 end'])
  player.end = 0
  await assert.rejects(async () => twin.until('anything', () => true), /no time/)
  twin.note('something')
  assert.deepEqual(player.notes, ['something'])
})

test('a raw picture of the phone becomes a PNG', () => {
  const raw = Buffer.alloc(16 + 2 * 3 * 4)
  raw.writeUInt32LE(2, 0)
  raw.writeUInt32LE(3, 4)
  for (let i = 0; i < 6; i++) raw.set([i, 10 + i, 20 + i, 255], 16 + i * 4)
  const png = pngOf(raw)
  assert.equal(png.toString('latin1', 1, 4), 'PNG')
  assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [2, 3])
  const at = png.indexOf('IDAT')
  const rows = inflateSync(png.subarray(at + 4, at + 4 + png.readUInt32BE(at - 4)))
  assert.deepEqual([...rows], [0, 0, 10, 20, 1, 11, 21, 0, 2, 12, 22, 3, 13, 23, 0, 4, 14, 24, 5, 15, 25])
  assert.throws(() => pngOf(raw.subarray(0, 30)), /no picture/)
})

test('on a real phone nothing is deleted and the screen stays as it is; on the virtual one everybody begins anew', async () => {
  const app = new URL('app.mjs', import.meta.url).pathname
  for (const isEmulator of [false, true]) {
    const phone = await new PretendPhone({ titolo: 'T', 'titolo-tocca': 'Tocca' }).open()
    Object.assign(phone, { isEmulator, answers: { 'sys.boot_completed': '1' } })
    try {
      const driver = await playInApp({ app, serial: 'pretend', pixels: [3200, 2136], density: 2.5, phone })
      assert.equal((await driver.state()).screen, 'Title')
      await driver.touch(1, 'start', 10, 20)
      await assert.rejects(driver.key('Enter', true), /nobody has a keyboard/)
      assert.ok(await driver.isAlive())
      await driver.restart()
      assert.equal((await driver.state()).screen, 'Title')
      await driver.close()
      assert.equal(await driver.state(), null)
      const has = part => phone.asked.some(line => line.includes(part))
      assert.deepEqual([has('pm clear'), has('wm size 2136x3200; wm density 400'), has('wm size reset')], [isEmulator, isEmulator, isEmulator])
      assert.ok(has('am force-stop thespade.adventures') && has('forward --remove'), 'nothing is left behind')
      assert.deepEqual(driver.errors, [])
    } finally {
      phone.close()
    }
  }
  const nobody = new PretendPhone({})
  await assert.rejects(playInApp({ app, serial: 'emulator-5554', phone: nobody }), /is not there/)
})

test('any screen can be named by its numbers', () => {
  assert.equal(screenOf('tablet'), SCREENS.tablet)
  assert.deepEqual(screenOf('844x390x3'), { size: [844, 390], density: 3, pixels: [2532, 1170] })
  assert.deepEqual(screenOf('915x412x2.625').pixels, [2402, 1082])
  for (const name of ['large', 'toString', '844x390', '844x390x0', 'ax1x1']) assert.equal(screenOf(name), null, name)
})

test('a page is not whole if the edge of the screen cuts a word or if one is missing', () => {
  // The pause on 2943 x 1440 pixels, where every entry got a line of its own
  const texts = [['Riprendi', 19], ['Salva', 77], ['Opzioni', 255], ['Torna', 405]].map(([text, y]) => ({ text, at: [100, y], size: [80, 25] }))
  const player = new Fingers({}, { riprendi: 'Riprendi', salva: 'Salva', opzioni: 'Opzioni', menu: 'Torna', mappa: 'Mappa' })
  player.state = { size: [841, 411], texts }
  isWhole(player, ['riprendi', 'salva', 'opzioni'])
  assert.throws(() => isWhole(player, ['riprendi', 'salva', 'menu', 'mappa']), /841\.0 x 411\.0: Torna, Mappa$/)
  texts[0].at[1] = 12
  assert.throws(() => isWhole(player, ['riprendi', 'salva']), /: Riprendi$/)
})
