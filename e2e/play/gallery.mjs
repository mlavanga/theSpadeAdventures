// Every hero with both weapons and both powers against an enemy, and pictures of the moments that count. A browser needs a tenth of a second
// for a picture, so the test hooks slow the game down until it is taken.
//
// Another list of steps, like STEPS: see there. The pictures are called <hero>-<deed>-1.png and so on.
import { join } from 'node:path'
import { plus } from './helpers.mjs'
import { STEPS, nearestEnemy } from './steps.mjs'

const HEROES = ['ambra', 'toro', 'iara', 'zeno']
const DEEDS = [
  { name: 'arma-1', about: 'the first weapon', weapon: 'Digit1', key: 'Enter', deed: 'Attack' },
  { name: 'arma-2', about: 'the second weapon', weapon: 'Digit2', key: 'Enter', deed: 'Attack' },
  { name: 'potere-1', about: 'the first power', key: 'Tab', deed: 'Cast' },
  { name: 'potere-2', about: 'the second power', key: 'ShiftLeft', deed: 'Cast' },
]
/** Metres to the enemy at the beginning: for a blow, for a power, and for what reaches farther. The leap ends before the enemy. */
const NEAR = { Attack: 3, Cast: 6 }
const FAR = { 'ambra-arma-1': 9, 'iara-arma-1': 9, 'zeno-arma-2': 9, 'ambra-potere-2': 14 }
/** Milliseconds of the game in one frame while pictures are taken, and between two pictures. A power takes longer than a blow. */
const SLOW = 4
const PAUSE = { Attack: 110, Cast: 170 }
const PICTURES = 6
/** Seconds after which nothing is left of the first power. Otherwise it would hide the second one. */
const FADING = 6
/**
 * Frames after which a new game is seen in full light. If the one before has ended far away, the forest has to be built again: the curtain waits up to
 * 2.5 seconds for that and opens in half a second (crates/ui/src/curtain.rs).
 */
const CURTAIN = 200
/** So many places around an enemy are tried, until one of them has a free view. */
const SIDES = 12

const isRunning = ({ screen, phase }) => screen === 'InGame' && phase === 'Running'
const isAlive = state => state.hero?.life[0] > 0

/** Puts the hero before an enemy: nothing between them, the enemy in the middle of the picture, and no seed that Enter would take instead. */
export async function meet(player, reach) {
  const { places } = player.state
  const isReady = state => isRunning(state) && isAlive(state) && state.hero.is_on_ground
  for (const seed of [...places.seeds.keys(), ...places.seeds.keys()]) {
    if (player.state.phase === 'Fallen') await player.getUp()
    if (!(nearestEnemy(player.state)?.distance < 25)) {
      // The guards of a seed wait for whoever comes.
      await player.appearAt(places.seeds[seed])
      const met = await player.until('an enemy', state => nearestEnemy(state)?.distance < 25, { seconds: 12 }).catch(() => null)
      if (!met) continue
    }
    for (let side = 0; side < SIDES; side++) {
      const enemy = nearestEnemy(player.state)
      if (!enemy || player.state.phase === 'Fallen') break
      const angle = side * 2 * Math.PI / SIDES
      await player.driver.send({ teleport: plus(enemy.at, [Math.sin(angle) * reach, 0.5, Math.cos(angle) * reach]) })
      const from = player.state.frame
      const state = await player.until('the hero before the enemy', state => isReady(state) && state.frame > from + 20, { seconds: 5 }).catch(() => null)
      const met = state && nearestEnemy(state)
      if (!met || state.target === null || state.action !== 'Attack' || met.distance > reach + 1.5) continue
      const [at] = await player.placesOf([plus(met.at, [0, 0.8, 0])])
      if (at && Math.abs(at[0] / state.size[0] - 0.5) < 0.2) return
    }
  }
  throw new Error('no enemy came near')
}

async function show(player, { folder, hero }, { name, weapon, key, deed }) {
  const { driver } = player
  if (weapon) await player.pressUntil(weapon, `the weapon ${name}`, state => state.hero?.weapon === Number(weapon.at(-1)) - 1)
  const index = key === 'Tab' ? 0 : 1
  if (deed === 'Cast') {
    await player.until('enough energy', ({ hero }) => hero && hero.recharge[index] <= 0 && hero.energy[0] >= hero.energy[1] * 0.6, { seconds: 60 })
  }
  await meet(player, FAR[`${hero}-${name}`] ?? NEAR[deed])
  await driver.send({ slow: SLOW })
  try {
    const begun = await player.pressUntil(key, `${hero} to use ${name}`, state => state.hero?.deed.startsWith(deed))
    let next = begun.frame
    for (let picture = 1; picture <= PICTURES; picture++) {
      await driver.picture(join(folder, `${hero}-${name}-${picture}.png`))
      next += PAUSE[deed] / SLOW
      if (picture < PICTURES) await player.until('the next moment', ({ frame }) => frame >= next)
    }
  } finally {
    await driver.send({ slow: 0 })
  }
  if (key === 'Tab') {
    const left = player.state.hero?.recharge[0]
    await player.until('the end of the first power', state => !isAlive(state) || state.hero.recharge[0] <= Math.max(0, left - FADING))
  }
}

const toTheMenu = {
  about: 'back to the menu',
  async play(player) {
    if (player.state.screen === 'InGame') {
      if (player.state.phase === 'Fallen') await player.getUp()
      await player.pressUntil('Escape', 'the pause', ({ phase }) => phase === 'Paused')
      await player.choose('pausa-menu', 'the menu', ({ screen }) => screen === 'MainMenu')
    }
  },
}

export const GALLERY = HEROES.flatMap(hero => [
  {
    name: hero, about: `${hero} in the forest`,
    async play(player, context) {
      const step = name => STEPS.find(step => step.name === name)
      if (player.state?.screen === 'InGame') await toTheMenu.play(player)
      else {
        await step('title').play(player)
        await step('menu').play(player)
      }
      await player.choose('menu-nuova', 'the choice of the hero', state => state.screen === 'CharacterSelect' || player.find(state, 'domanda-nuova'))
      if (player.state.screen !== 'CharacterSelect') {
        await player.choose('domanda-nuova-si', 'the choice of the hero', ({ screen }) => screen === 'CharacterSelect')
      }
      const { frame } = await step('hero').play(player, { ...context, hero })
      await player.until('the curtain to open', state => state.frame > frame + CURTAIN)
    },
  },
  ...DEEDS.map(deed => ({
    name: `${hero}-${deed.name}`, about: `${hero}: ${deed.about}`, screen: state => state.screen === 'InGame' && state.hero?.id === hero,
    play: (player, context) => show(player, { ...context, hero }, deed),
  })),
])
