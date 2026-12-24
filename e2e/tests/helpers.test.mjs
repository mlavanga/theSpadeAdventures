import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  angleOf, brief, flatDistance, heading, lostBetween, nextVine, readTexts, turnBetween, turned, viewAngle,
} from '../play/helpers.mjs'

const near = (actual, expected) => actual.forEach((value, i) => assert.ok(Math.abs(value - expected[i]) < 1e-6, `${actual} is not ${expected}`))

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
