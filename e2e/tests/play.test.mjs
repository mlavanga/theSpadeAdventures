// What the playing script knows and decides, without a game: node --test e2e/tests/play.test.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { DONE, foundPlaces, landmark, lostBetween, taskOf } from '../play/helpers.mjs'
import { LOCALES, roundFrom, textsIn, wordsLeft } from '../play/language.mjs'
import { Player } from '../play/player.mjs'
import { STEPS } from '../play/steps.mjs'

const read = path => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8')

test('a quest, a gift, a flask or a lord that a restart has lost is named', () => {
  const saved = {
    hero: 'ambra', level: 2, errands: [{ name: 'campana', step: 0, count: 1 }], follows: 'campana', sap: 3, bosses_defeated: 1,
    places_found: ['luogo-villaggio'],
  }
  const hero = { id: 'ambra', at: [0, 0, 0] }
  const lost = change => lostBetween(saved, hero, { ...saved, ...change })
  assert.deepEqual(lost({}), [])
  // The same quest, but not the same object
  assert.deepEqual(lost({ errands: [{ name: 'campana', step: 0, count: 1 }] }), [])
  assert.deepEqual(lost({ errands: [{ name: 'campana', step: 0, count: 0 }] }), [
    'errands: [{"name":"campana","step":0,"count":1}] became [{"name":"campana","step":0,"count":0}]',
  ])
  assert.deepEqual(lost({ follows: null }), ['follows: campana became null'])
  assert.deepEqual(lost({ sap: 0, bosses_defeated: 0 }), ['sap: 3 became 0', 'bosses_defeated: 1 became 0'])
  assert.deepEqual(lost({ places_found: [] }), ['places_found: ["luogo-villaggio"] became []'])
})

test('the open task of a quest is known, also before anybody has asked for it', () => {
  const state = { game: { errands: [{ name: 'passi', step: 255, count: 0 }, { name: 'campana', step: 1, count: 0 }] } }
  assert.deepEqual(['passi', 'campana', 'acque'].map(quest => taskOf(state, quest)), [DONE, 1, null])
  assert.equal(taskOf({ game: null }, 'passi'), null)
})

test('the map says how many places are found', () => {
  const label = 'Luoghi scoperti: { $trovati } su { $tutti }'
  const texts = [{ text: 'La mappa' }, { text: 'Luoghi scoperti: 3 su 20' }]
  assert.deepEqual(foundPlaces({ texts }, label), { found: 3, all: 20 })
  assert.equal(foundPlaces({ texts: [] }, label), null)
})

test('the arenas of the lords are where the data of the forest have them', () => {
  const world = read('assets/data/world.ron')
  for (const name of ['luogo-radura', 'luogo-piazzale', 'luogo-trono']) {
    const [x, , z] = landmark(world, name)
    assert.ok(Math.hypot(x, z) > 200, `${name} is at ${x} ${z}`)
  }
  assert.equal(landmark(world, 'luogo-che-non-esiste'), null)
})

test('a way through the large forest may have forty parts, and one without end is an error', async () => {
  let legs = 0
  const player = new Player({}, {})
  player.state = { phase: 'Running', screen: 'InGame', vines: [], hero: { id: 'iara', at: [0, 0, 0], way: 'Free', height: 0, life: [1, 1], is_on_ground: true } }
  const goal = [400, 0, 0]
  player.runTo = async () => {
    legs++
    player.state.hero.at = [legs * 10, 0, 0]
  }
  await player.travel(goal, { near: 15 })
  assert.equal(legs, 39)
  player.runTo = async () => {}
  player.state.hero.at = [0, 0, 0]
  await assert.rejects(player.travel(goal, { near: 15 }), /no way to 400,0,0/)
})

/** A game that answers with these states, one after the other, and stays with the last one. */
function playerOf(states) {
  const player = new Player({ state: async () => (states.length > 1 ? states.shift() : states[0]) }, { 'viaggio-fermo': 'Di qui non si passa.' })
  player.deeds = []
  for (const name of ['fight', 'getUp', 'dismount']) player[name] = async () => player.deeds.push(name)
  return player
}

test('on a journey he fights whoever stops him, and sets out again', async () => {
  let frame = 0
  const moment = (more, hero = {}) => ({
    screen: 'InGame', phase: 'Running', frame: (frame += 40), enemies: [], journey: null, texts: [], ...more,
    hero: { at: [0, 0, 0], way: 'Free', ...hero },
  })
  const troll = { life: [50, 50], distance: 12 }
  const there = moment({}, { at: [100, 0, 0] })
  const player = playerOf([
    moment(), moment({ journey: 90 }), moment({ journey: 70 }, { way: 'Vine(3)' }),
    // Somebody has seen him while he hangs on a vine.
    moment({ enemies: [troll] }, { way: 'Vine(3)' }), moment({ enemies: [troll] }), moment({ phase: 'Fallen' }), there,
  ])
  player.nowAndThen = () => () => true
  await player.journey('the end of the way', async () => player.deeds.push('sets out'), ({ hero }) => hero.at[0] > 90)
  assert.deepEqual(player.deeds, ['sets out', 'dismount', 'fight', 'getUp'])
})

test('where no way begins, as on top of a stone, he walks away by key and sets out again, never twice in the same direction', async () => {
  let frame = 0
  const moment = (x, more) => ({
    screen: 'InGame', phase: 'Running', frame: (frame += 40), enemies: [], journey: null, texts: [], hero: { at: [x, 1.8, 0], way: 'Free' }, ...more,
  })
  const refused = { texts: [{ text: 'Di qui non si passa.' }] }
  const player = playerOf([moment(0), moment(0, refused), moment(0, refused), moment(0, { journey: 40 }), moment(100)])
  player.nowAndThen = () => () => true
  player.press = async key => player.deeds.push(key)
  player.frames = async () => {}
  await player.journey('the end of the way', () => player.press('KeyG'), ({ hero }) => hero.at[0] > 90)
  assert.deepEqual(player.deeds, ['KeyG', 'KeyW', 'KeyG', 'KeyD', 'KeyG'])
  assert.deepEqual(player.notes, Array(2).fill('stuck at 0.0 1.8 0.0 and walks away by key'))
})

test('whoever does not get on with the button held down walks away by key too, but not from a platform', async () => {
  for (const [height, walks] of [[0.7, 1], [10, 0]]) {
    let frame = 0
    const player = playerOf([])
    const stone = [0, 1.8, 0]
    let at = stone
    player.driver.state = async () => ({ screen: 'InGame', phase: 'Running', frame: frame++, enemies: [], texts: [], hero: { id: 'ambra', at, height, way: 'Free', life: [1, 1] } })
    player.patience = 0.02
    player.state = await player.driver.state()
    player.pointAhead = async () => {}
    player.run = async () => {}
    player.walkAway = async () => {
      player.deeds.push('walks')
      at = [30, 0, 0]
    }
    await player.runTo([30, 0, 0], { seconds: 50 }).catch(error => assert.match(error.message, /in vain/))
    assert.equal(player.deeds.length, walks, `${height} m above the ground`)
  }
})

test('whoever comes down to the ground climbs up again, and only vines in a row count', async () => {
  const vines = [1, 2, 3, 4, 5].map(index => ({ index, is_ladder: false, anchor: [index * 12, 24, 0], tip: [index * 12, 12, 0] }))
  const ladder = { index: 9, is_ladder: true, anchor: [0, 12, 1], tip: [0, 0, 1] }
  const player = playerOf([])
  const stand = at => ({ phase: 'Running', vines: [ladder, ...vines], places: { seeds: [[90, 10, 0], [0, 0, 90]] }, hero: { at } })
  player.state = stand([0, 10, 0])
  const falls = [3, 1]
  player.swing = async ({ index }) => {
    player.deeds.push(index)
    const isFall = falls[0] === index && falls.shift()
    player.state = stand([index * 12 + 6, isFall ? 0 : 10, 0])
    return player.state
  }
  player.climb = async ({ index }) => {
    player.deeds.push(`up ${index}`)
    player.state = stand([0, 10, 0])
  }
  await player.swings(4)
  assert.deepEqual(player.deeds, [1, 2, 3, 'up 9', 1, 'up 9', 1, 2, 3, 4])
  assert.deepEqual(player.notes.slice(-1), ['vines 1, 2, 3, 4 without touching the ground'])
  // Three times is enough.
  falls.push(2, 2, 2)
  player.state = stand([0, 10, 0])
  await assert.rejects(player.swings(4), /3 times/)
})

const step = name => STEPS.find(step => step.name === name)

test('an ambush on the way to the guards ends when nobody is left, and only a victory at the seed counts', async () => {
  const foe = { life: [50, 50], distance: 9 }
  const moment = (at, enemies_defeated, enemies = [], phase = 'Running') => ({
    screen: 'InGame', phase, hero: { at, way: 'Free' }, game: { enemies_defeated, seeds_found: 0 }, enemies, places: { seeds: [[200, 0, 0]] },
  })
  // Where each part of the way ends, and what happens in the fight there: an ambush is defeated, one gives up, the hero falls near the seed,
  // and then he wins.
  const ways = [moment([90, 0, 0], 0, [foe]), moment([130, 0, 0], 2, [foe]), moment([190, 0, 0], 2, [foe]), moment([192, 0, 0], 2, [foe])]
  const fights = [
    [moment([92, 0, 0], 1, [foe]), moment([95, 0, 0], 2)],
    [moment([135, 0, 0], 2)],
    [moment([190, 0, 0], 2, [], 'Fallen'), moment([175, 0, 0], 2)],
    [moment([195, 0, 0], 3, [foe]), moment([194, 0, 0], 4)],
  ]
  const player = {
    state: moment([0, 0, 0], 0), notes: [],
    note(text) { this.notes.push(text) },
    async travel() { this.state = ways.shift() },
    async fight(isOver) {
      for (const state of fights.shift()) {
        assert.equal(isOver(this.state), false, `${this.state.enemies.length} enemies at ${this.state.hero.at}`)
        this.state = state
      }
      assert.ok(isOver(this.state), `nobody comes to ${this.state.hero.at} any more`)
    },
  }
  await step('fight').play(player)
  assert.deepEqual([ways.length, fights.length, player.notes], [0, 0, ['2 enemies defeated']])
})

test('he runs a few metres, wherever he stands beside the ladder', async () => {
  const tip = [0, 0, 221]
  for (const [x, z] of [[0, 0], [8, 4], [3, 9], [-8, -4], [6, 3], [30, 0]]) {
    const at = [tip[0] + x, 0, tip[2] + z]
    const player = {
      state: { hero: { at }, vines: [{ is_ladder: true, tip }] }, driver: {},
      async runTo(goal, { near }) {
        const metres = Math.hypot(goal[0] - at[0], goal[2] - at[2])
        return { hero: { at: at.map((value, axis) => value + ((goal[axis] - value) * (metres - near)) / metres) } }
      },
    }
    await step('run').play(player)
  }
})

test('every step has a name of its own, and those that others play as well keep theirs', () => {
  const names = STEPS.map(({ name }) => name)
  assert.equal(new Set(names).size, names.length)
  const usual = ['title', 'menu', 'new-game', 'hero', 'run', 'climb', 'swing', 'fight', 'seed', 'save', 'continue']
  assert.deepEqual(names.filter(name => usual.includes(name)), usual)
  for (const name of ['villaggio', 'scheda', 'mappa', 'viaggio', 'tasti', 'lingua', 'signore', 'ripresa']) assert.ok(names.includes(name), `no step ${name}`)
  assert.ok(names.indexOf('villaggio') === names.indexOf('hero') + 1, 'the village comes right after the choice of the hero')
})

test('a click on the language leads once around all of them, and a word of the one before is noticed', () => {
  assert.deepEqual(roundFrom('it'), ['en', 'es', 'it'])
  assert.deepEqual(roundFrom('es'), ['it', 'en', 'es'])
  const [it, en] = [textsIn('it'), textsIn('en')]
  const shown = names => names.map(name => ({ text: name }))
  assert.deepEqual(wordsLeft(shown([en['opzioni-titolo'], en['eroe-ambra'], '12 m']), it, en), [])
  assert.deepEqual(wordsLeft(shown([en['opzioni-titolo'], it['opzioni-suono']]), it, en), [it['opzioni-suono']])
})

test('every text and every quest that a step looks for exists in the game, in every language', () => {
  const steps = read('e2e/play/steps.mjs') + read('e2e/play/player.mjs')
  const groups = 'menu|pausa|opzioni|opzione|tasti|scheda|mappa|risposta|incarico|dono|luogo|capo|conflitto|caduta|salvataggio|prova|titolo'
  const wanted = [...steps.matchAll(new RegExp(`'((?:${groups})-[a-z_-]+)'`, 'g'))].map(([, name]) => name)
  assert.ok(wanted.length > 20, `only ${wanted.length} texts`)
  for (const language of Object.keys(LOCALES)) {
    const texts = textsIn(language)
    assert.deepEqual(wanted.filter(name => !texts[name]), [], language)
  }
  const quests = read('assets/data/quests.ron')
  for (const name of ['passi', 'campana', 'rami', 'acque', 'ferri']) assert.ok(quests.includes(`name: "${name}"`), name)
})
