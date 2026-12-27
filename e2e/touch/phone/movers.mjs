// Who moves the hero through the forest while the script counts pictures. Pages are not their business: a real finger touches those (hand.mjs).
//
// The next one is an entry in MOVERS, chosen with `--mover <name>`. A mover is a class:
//
//   constructor(player)   `player` is a Player of e2e/play/player.mjs: `look()`, `until()`, `state`; `player.driver.send(...)` speaks to the game
//   run(seconds)          runs through the forest for so long
//   toVines()             gets the hero onto a platform with vines before him; this is not counted
//   swing(seconds)        from vine to vine for so long; returns how many he caught
//   toEnemies()           brings him to somebody who fights; not counted either
//   fight(seconds)        fights until everybody is defeated, but for no longer; returns how many that were
//   rest()                lets go of everything
//
// Whatever goes wrong is an error with a sentence that says what.
import { flatDistance, heading, nextVine, plus, times } from '../../play/helpers.mjs'
import { byTouch } from '../../play/touch.mjs'
import { GameOver } from './hand.mjs'

const isRunning = state => state?.screen === 'InGame' && state.phase === 'Running' && state.hero
const isAlive = ({ life }) => life[0] > 0
const over = end => () => Date.now() > end

/** Takes keys and pointer, as e2e/play does with the desktop program. The display shows keys meanwhile, not the buttons for fingers. */
class Keys {
  constructor(player) {
    this.player = player
    this.leg = 0
  }

  get state() {
    return this.player.state
  }

  async rest() {
    await this.player.letGoOfEverything()
  }

  async up() {
    if (this.state?.phase === 'Fallen') await this.player.getUp()
    if (this.state?.hero?.way.startsWith('Vine')) await this.player.dismount()
  }

  /** Towards one far place after the other, so that new parts of the forest have to be built, as for somebody who explores. */
  async run(seconds) {
    const end = Date.now() + seconds * 1000
    const { places } = this.state
    const goals = [...places.seeds, ...places.altars, places.heart].filter(place => flatDistance(place, this.state.hero.at) > 25)
    let metres = 0
    while (Date.now() < end) {
      await this.up()
      const from = this.state.hero.at
      const goal = goals[this.leg % goals.length] ?? plus(from, [0, 0, -30])
      // A piece of the way only: whoever stands in front of a wall takes another direction soon.
      const piece = plus(from, times(heading(from, goal), 30))
      await this.player.runTo(piece, { near: 3, seconds: 12, isEnough: state => over(end)() || !isRunning(state) })
        .catch(error => { if (error instanceof GameOver) throw error; this.leg++ })
      metres += flatDistance(this.state.hero?.at ?? from, from)
      this.leg += flatDistance(this.state.hero?.at ?? from, from) < 4 ? 1 : 0
    }
    await this.rest()
    return Math.round(metres)
  }

  /** The test hooks put him beside the upper end of a ladder, 2 m below which a platform lies: climbing would take ten seconds of the hour. */
  async toVines() {
    await this.up()
    const { player } = this
    if (player.isHigh() && this.nextVine(new Set())) return
    const ladders = this.state.vines.filter(({ is_ladder }) => is_ladder)
      .sort((a, b) => flatDistance(a.tip, this.state.hero.at) - flatDistance(b.tip, this.state.hero.at))
    for (const { anchor } of ladders) {
      await player.driver.send({ teleport: plus(anchor, [0, -1.2, 0]) })
      const isUp = state => state.hero.is_on_ground && flatDistance(state.hero.at, anchor) < 6
      const isThere = await player.until('the hero on a platform', isUp, { seconds: 5 }).then(() => player.isHigh(), () => false)
      if (isThere && this.nextVine(new Set())) return
    }
    throw new Error(ladders.length ? 'no platform nearby has a vine that can be reached' : 'there is no ladder near the hero')
  }

  nextVine(used) {
    const { hero, vines, places } = this.state
    const goal = places.seeds.toSorted((a, b) => b[1] - a[1])[0] ?? places.heart
    return nextVine(vines, hero.at, goal, used)
  }

  async swing(seconds) {
    const end = Date.now() + seconds * 1000
    let used = new Set()
    let caught = 0
    while (Date.now() < end) {
      await this.up()
      if (!this.player.isHigh()) await this.toVines()
      let vine = this.nextVine(used)
      if (!vine) { used = new Set(); vine = this.nextVine(used) }
      if (!vine) throw new Error(`no vine can be reached any more after ${caught}`)
      used.add(vine.index)
      if (await this.player.swing(vine, { isHidden: caught > 0 })) caught++
    }
    await this.rest()
    return caught
  }

  /** Beside an ancient seed: its guards come by themselves. */
  async toEnemies() {
    await this.up()
    const { player } = this
    const { hero, places, game } = this.state
    if (this.state.enemies.some(enemy => isAlive(enemy) && enemy.distance < 15)) return
    const open = places.seeds.filter((_, seed) => !(game.seeds_found & (1 << seed)))
    const near = (open.length ? open : places.seeds).toSorted((a, b) => flatDistance(a, hero.at) - flatDistance(b, hero.at))
    for (const seed of near) {
      await player.appearAt(seed).catch(() => {})
      const found = await player.until('an enemy', state => state.enemies.some(enemy => isAlive(enemy) && enemy.distance < 25), { seconds: 12 }).catch(() => null)
      if (found) return
    }
    throw new Error('nobody came to fight')
  }

  async fight(seconds) {
    const end = Date.now() + seconds * 1000
    const before = this.state.game.enemies_defeated
    await this.player.fight(state => over(end)() || (state.hero && !state.enemies.some(isAlive)), { seconds: seconds + 5 })
    await this.up()
    await this.rest()
    return Math.max(0, (this.state.game?.enemies_defeated ?? before) - before)
  }
}

/** By touch alone, several fingers at once, as whoever holds the phone. The display shows the buttons for fingers meanwhile. */
class Touch extends Keys {
  constructor(player) {
    super(byTouch(player))
  }
}

export const MOVERS = { keys: Keys, touch: Touch }
