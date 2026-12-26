// The game from the title to the end, step by step (plan section 9 B, exit criterion 2). Each step does something and waits until the
// game shows its effect; whatever does not happen ends the step with a message that says what was missing.
//
// The next step: an entry here. `screen` says where the game has to be before it; otherwise the step is not tried.
import { brief, flatDistance, isNewer, lostBetween, nextVine, plus } from './helpers.mjs'
import { SEEN_FRAMES } from './player.mjs'

const isIn = (screen, phase) => state => state.screen === screen && (!phase || state.phase === phase)
const isRunning = isIn('InGame', 'Running')
/** So often somebody who falls may try again. */
const FIGHTS = 4

export const STEPS = [
  {
    name: 'title', about: 'the game loads and shows its title',
    async play(player) {
      await player.until('the title', isIn('Title'), { seconds: 90 })
      return player.until('the name of the game', state => player.find(state, 'titolo'))
    },
  },
  {
    name: 'menu', about: 'Enter leads to the menu', screen: isIn('Title'),
    play: player => player.pressUntil('Enter', 'the menu', isIn('MainMenu')),
  },
  {
    name: 'new-game', about: 'a click on "Nuova partita" leads to the heroes', screen: isIn('MainMenu'),
    play: player => player.choose('menu-nuova', 'the choice of the hero', isIn('CharacterSelect')),
  },
  {
    name: 'hero', about: 'choice of the hero and the difficulty', screen: isIn('CharacterSelect'),
    async play(player, { hero }) {
      // The list names everybody, the page beside it only the one that is chosen. When the difficulty is asked, the list is gone.
      const isChosen = state =>
        state.texts.filter(({ text }) => text === player.label(`eroe-${hero}`)).length > (player.find(state, 'prova-titolo') ? 0 : 1)
      await player.choose(`eroe-${hero}`, `${hero} to be chosen`, isChosen)
      await player.pressUntil('Enter', 'the choice of the difficulty', state => player.find(state, 'prova-titolo'))
      const state = await player.pressUntil('Enter', 'the forest', isRunning, { seconds: 40 })
      const arrived = await player.until('the hero in the forest', state => state.hero)
      if (arrived.hero.id !== hero) throw new Error(`${arrived.hero.id} stands in the forest instead of ${hero}`)
      if (arrived.game?.difficulty !== 'facile') throw new Error(`the difficulty is ${arrived.game?.difficulty} and not facile`)
      return state
    },
  },
  {
    name: 'run', about: 'the hero runs after the pointer', screen: isRunning,
    async play(player) {
      const start = player.state.hero.at
      const ladder = nearestLadder(player.state)
      // To a place beside the ladder, where the way to it is free
      const beside = plus(ladder.tip, [6 * Math.sign(start[0] - ladder.tip[0] || 1), 0, 3])
      const state = await player.runTo(beside, { near: 2, seconds: 30 })
      const distance = flatDistance(state.hero.at, start)
      if (distance < 5) throw new Error(`the hero ran only ${distance.toFixed(1)} m`)
      const sound = await player.driver.sound?.()
      if (sound && !sound.includes('running')) throw new Error(`the forest is silent: ${sound.join(', ') || 'no sound was made'}`)
      return state
    },
  },
  {
    name: 'climb', about: 'a click on a ladder leads up to a platform', screen: isRunning,
    play: player => player.climb(nearestLadder(player.state)),
  },
  {
    name: 'swing', about: 'at least four vines in a row without touching the ground', screen: isRunning,
    async play(player) {
      const level = player.state.hero.at[1]
      const used = []
      while (used.length < 4) {
        const { hero, vines, places } = player.state
        // Towards the highest seed, the one on the platforms, so that the way goes on.
        const goal = places.seeds.toSorted((a, b) => b[1] - a[1])[0]
        const vine = nextVine(vines, hero.at, goal, new Set(used))
        if (!vine) throw new Error(`no further vine near ${hero.at.map(value => value.toFixed(1))} after ${used.length} vines`)
        await player.swing(vine, { isHidden: used.length > 0 })
        used.push(vine.index)
        const { hero: landed } = player.state
        if (landed.at[1] < level - 5) throw new Error(`the hero fell to the ground after ${used.length} vines (${used.join(', ')})`)
      }
      player.note(`vines ${used.join(', ')} without touching the ground`)
      return player.state
    },
  },
  {
    name: 'fight', about: 'the guards of an ancient seed are defeated', screen: isRunning,
    async play(player) {
      const place = player.state.places.seeds[nearestSeed(player.state)]
      const before = player.state.game.enemies_defeated
      const isWon = state =>
        state.game.enemies_defeated > before && !(nearestEnemy(state)?.distance < 20) && !state.hero.way.startsWith('Vine')
      for (let fight = 0; fight < FIGHTS && !isWon(player.state); fight++) {
        await player.travel(place, { near: 14, isEnough: state => nearestEnemy(state)?.distance < 12 })
        // Whoever falls wakes up at the last altar, perhaps far from the enemies, and has to go back to them.
        const from = player.state.hero.at
        await player.fight(state => isWon(state) || flatDistance(state.hero.at, from) > 40)
      }
      if (!isWon(player.state)) throw new Error(`the guards have won ${FIGHTS} fights. Now: ${brief(player.state)}`)
      player.note(`${player.state.game.enemies_defeated - before} enemies defeated`)
      return player.state
    },
  },
  {
    name: 'seed', about: 'an ancient seed is found and taken with Enter', screen: isRunning,
    async play(player) {
      const seed = nearestSeed(player.state)
      return player.takeSeed(seed)
    },
  },
  {
    name: 'save', about: '"Salva" in the pause menu saves the game as it is at this moment', screen: isRunning,
    async play(player) {
      await player.pressUntil('Escape', 'the pause', isIn('InGame', 'Paused'))
      // The game also saves by itself, perhaps right now and at this place. Nobody may take that for the answer to the click, so it has to be over.
      const isAnnounced = state => Boolean(player.find(state, 'salvataggio-fatto'))
      let quiet = null
      const { saved: before } = await player.until('the pause without news of a saved game', state => {
        quiet = state.saving === 'Busy' || isAnnounced(state) ? null : quiet ?? state.frame
        return quiet !== null && state.frame >= quiet + SEEN_FRAMES
      })
      const state = await player.choose('pausa-salva', 'a saved game after the click on "Salva"', (state, isClicked) =>
        isClicked && state.saving === 'Idle' && Boolean(state.saved) && (isNewer(state.saved, before) || isAnnounced(state)))
      // Whoever hangs on a vine begins again where he last stood on firm ground.
      const lost = lostBetween(state.saved, state.hero, state.game).filter(what => state.hero.is_on_ground || !what.startsWith('place'))
      if (lost.length || !state.saved.place) throw new Error(`"Salva" has not saved the game that is played: ${lost.join('; ') || 'no place'}`)
      player.saved = state.saved
      return state
    },
  },
  {
    name: 'continue', about: 'after a restart "Continua" brings back place, level and seeds', screen: isIn('InGame'),
    async play(player) {
      const { saved } = player
      if (!saved) throw new Error('nothing was saved')
      player.state = null
      await player.driver.restart()
      await player.until('the title after the restart', isIn('Title'), { seconds: 90 })
      await player.pressUntil('Enter', 'the menu', isIn('MainMenu'))
      await player.choose('menu-continua', 'the forest', isRunning, { seconds: 40 })
      const state = await player.until('the hero in the forest', state => state.hero && state.game)
      const lost = lostBetween(saved, state.hero, state.game)
      if (lost.length) throw new Error(`the saved game is not the same: ${lost.join('; ')}`)
      return state
    },
  },
  {
    name: 'two-devices', about: 'a game that another device has saved meanwhile is not replaced without a question', screen: isRunning,
    needsServer: true,
    async play(player, { saveElsewhere }) {
      const { level } = player.state.game
      await saveElsewhere(game => ({ ...game, level: level + 3 }))
      await player.pressUntil('Escape', 'the pause', isIn('InGame', 'Paused'))
      const asked = await player.choose('pausa-salva', 'the question', state => player.find(state, 'conflitto'))
      if (asked.saved?.level !== level + 3) throw new Error(`the question shows a game of level ${asked.saved?.level} and not ${level + 3}`)
      await player.choose('conflitto-si', 'this game to be kept',
        state => !player.find(state, 'conflitto') && state.saving === 'Idle' && state.saved?.level === level)
      return player.pressUntil('Escape', 'the forest', isRunning)
    },
  },
  {
    name: 'ending', about: 'all seeds, then the heart of the forest burns again', screen: isRunning, isExtra: true,
    async play(player) {
      const { seeds, heart } = player.state.places
      for (let seed = 0; seed < seeds.length; seed++) {
        if (hasSeed(player.state, seed)) continue
        await player.appearAt(seeds[seed])
        await player.fight(state => !(nearestEnemy(state)?.distance < 20))
        await player.takeSeed(seed)
      }
      await player.appearAt(heart)
      await player.fight(state => !(nearestEnemy(state)?.distance < 20))
      await player.runTo(heart, { near: 4, seconds: 40, isEnough: state => state.action === 'Rekindle' })
      return player.pressUntil('Enter', 'the ending', isIn('InGame', 'Won'), { seconds: 40 })
    },
  },
]

const hasSeed = ({ game }, seed) => Boolean(game.seeds_found & (1 << seed))
export const nearestEnemy = ({ enemies }) => enemies.find(({ life }) => life[0] > 0) ?? null

function nearestLadder({ vines, hero }) {
  const ladders = vines.filter(({ is_ladder }) => is_ladder)
  if (!ladders.length) throw new Error('no ladder nearby')
  return ladders.sort((a, b) => flatDistance(a.tip, hero.at) - flatDistance(b.tip, hero.at))[0]
}

/** The nearest seed that has not been found yet. */
function nearestSeed(state) {
  const open = state.places.seeds.map((_, seed) => seed).filter(seed => !hasSeed(state, seed))
  if (!open.length) throw new Error('no seed is left')
  return open.sort((a, b) => flatDistance(state.places.seeds[a], state.hero.at) - flatDistance(state.places.seeds[b], state.hero.at))[0]
}
