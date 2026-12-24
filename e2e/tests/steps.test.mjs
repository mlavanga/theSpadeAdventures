import assert from 'node:assert/strict'
import test from 'node:test'
import { STEPS } from '../play/steps.mjs'

const guard = { life: [94, 94], distance: 10 }
const moment = (at, enemies_defeated, enemies = []) => ({
  screen: 'InGame', phase: 'Running', hero: { at, way: 'Free' }, game: { enemies_defeated, seeds_found: 0 }, enemies, places: { seeds: [[70, 10, 10]] },
})

test('whoever falls in the fight and wakes up at an altar far away goes back to it', async () => {
  // Every journey leads to the guards. The first fight is lost, the second one won.
  const ends = [moment([6, -1, 86], 0), moment([52, 3, 12], 1)]
  const player = {
    state: moment([40, 10, 30], 0), journeys: 0, notes: [],
    note(text) { this.notes.push(text) },
    async travel() {
      this.journeys++
      this.state = moment([50, 3, 12], 0, [guard])
    },
    async fight(isOver) {
      assert.equal(isOver(this.state), false, 'the guards are still there')
      const end = ends.shift()
      assert.ok(isOver(end), `nobody waits at ${end.hero.at} for enemies that never come`)
      this.state = end
    },
  }
  await STEPS.find(({ name }) => name === 'fight').play(player)
  assert.deepEqual([player.journeys, player.notes], [2, ['1 enemies defeated']])
})
