// Films of the game: what no single picture shows, such as how somebody runs, swings, dodges and falls, how the forest changes when one
// comes nearer, and every page of the menu. The test hooks slow the game down meanwhile, because a browser needs a tenth of a second for a
// picture.
//
// Another list of steps, like STEPS: see there. Every film is a folder of numbered pictures and, if ImageMagick is installed, one sheet with
// all of them.
import { execFile } from 'node:child_process'
import { mkdirSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { promisify } from 'node:util'
import { angleOf, flatDistance, heading, nextVine, plus, times, turned } from './helpers.mjs'
import { meet } from './gallery.mjs'
import { STEPS, nearestEnemy } from './steps.mjs'

/** Milliseconds of the game in one frame while a film is made. */
const SLOW = 8
/** Seconds within which somebody who walks through the forest has to be attacked. */
const AMBUSH = 260

const isIn = (screen, phase) => state => state.screen === screen && (!phase || state.phase === phase)
const isRunning = isIn('InGame', 'Running')
const step = name => STEPS.find(step => step.name === name)

/** Takes a picture for every `every` milliseconds of the game while `work` goes on, but not more than `most`. */
async function film(player, { folder }, name, work, { every = 100, most = 48 } = {}) {
  const { driver } = player
  const place = join(folder, name)
  mkdirSync(place, { recursive: true })
  await driver.send({ slow: SLOW })
  let isOver = false
  const turn = async () => {
    for (let picture = 1, next = 0; picture <= most && !isOver;) {
      const frame = (await driver.state())?.frame ?? 0
      if (frame < next) await sleep(5)
      else {
        next = frame + every / SLOW
        await driver.picture(join(place, `${String(picture++).padStart(3, '0')}.jpg`))
      }
    }
  }
  const camera = turn().then(() => null, error => error)
  try {
    await work()
  } finally {
    isOver = true
    const broken = await camera
    await driver.send({ slow: 0 })
    if (broken) throw broken
    const pictures = readdirSync(place).sort().map(file => join(place, file))
    player.note(`${pictures.length} pictures`)
    const sheet = ['montage', ...pictures, '-tile', '6x', '-geometry', '640x360+3+3', join(folder, `${name}.jpg`)]
    await promisify(execFile)('magick', sheet).catch(() => player.note('no sheet: ImageMagick is missing'))
  }
}

/** So many seconds of the game. */
async function letPass(player, seconds) {
  const { frame } = await player.look()
  await player.until(`${seconds} s of the game`, state => state.frame > frame + (seconds * 1000) / SLOW, { seconds: 60 })
}

/** A new place, with nobody near and the start of the game long over. */
async function stand(player, at) {
  if (player.state.phase === 'Fallen') await player.getUp()
  await player.driver.send({ teleport: plus(at, [0, 0.5, 0]) })
  await player.until('the hero on his feet', state => state.hero?.is_on_ground && flatDistance(state.hero.at, at) < 6)
}

/** The fight with the guards of a seed, from close by. */
async function duel(player, context, name, seed, { reach = 4, seconds = 6 } = {}) {
  await player.appearAt(player.state.places.seeds[seed])
  await meet(player, reach)
  await film(player, context, name, async () => {
    const { frame } = player.state
    const isOver = state => state.frame > frame + (seconds * 1000) / SLOW || state.phase !== 'Running' || !nearestEnemy(state)
    await player.fight(isOver, { seconds: 120 })
  })
}

export const FILMS = [
  {
    name: 'pages', about: 'every page of the menu',
    async play(player, { folder }) {
      const place = join(folder, 'pages')
      mkdirSync(place, { recursive: true })
      await step('title').play(player)
      await step('menu').play(player)
      const pages = { opzioni: 'menu-opzioni', superpoteri: 'menu-superpoteri', comandi: 'menu-comandi', riconoscimenti: 'menu-riconoscimenti' }
      for (const [name, button] of Object.entries(pages)) {
        await player.choose(button, name, state => state.screen === 'MainMenu' && !player.find(state, 'menu-nuova'))
        await sleep(600)
        await player.driver.picture(join(place, `${name}.jpg`))
        for (const part of name === 'opzioni' ? ['immagine', 'suono', 'tasti', 'lingua'] : []) {
          await player.click(player.find(await player.look(), `opzioni-${part}`).at)
          await sleep(600)
          await player.driver.picture(join(place, `${name}-${part}.jpg`))
        }
        await player.pressUntil('Escape', 'the menu', state => player.find(state, 'menu-nuova'))
      }
      await step('new-game').play(player)
      await sleep(600)
      await player.driver.picture(join(place, 'eroi.jpg'))
      await player.pressUntil('Enter', 'the difficulty', state => player.find(state, 'prova-titolo'))
      await sleep(600)
      await player.driver.picture(join(place, 'prova.jpg'))
      await player.pressUntil('Escape', 'the heroes', state => !player.find(state, 'prova-titolo'))
      await player.pressUntil('Escape', 'the menu', isIn('MainMenu'))
    },
  },
  {
    name: 'corsa', about: 'the hero runs past trunks and turns round', screen: isIn('MainMenu'),
    async play(player, context) {
      for (const name of ['new-game', 'hero']) await step(name).play(player, context)
      const start = player.state.hero.at
      await film(player, context, 'corsa', async () => {
        await player.runTo(plus(start, [9, 0, -16]), { near: 2 })
        await player.runTo(plus(start, [-4, 0, -4]), { near: 2 })
      })
    },
  },
  {
    name: 'scala', about: 'up the first ladder', screen: isRunning,
    async play(player, context) {
      await film(player, context, 'scala', () => step('climb').play(player), { every: 200 })
    },
  },
  {
    name: 'giro', about: 'one full turn on the first platform', screen: isRunning,
    async play(player, context) {
      const { at } = player.state.hero
      await film(player, context, 'giro', async () => {
        const from = angleOf(heading(at, player.state.places.heart))
        for (let turn = 0; turn < 360; turn += 45) {
          await player.turnTo(plus(at, times(turned([0, 0, 1], from + turn), 20)))
          await letPass(player, 0.4)
        }
      }, { every: 400 })
    },
  },
  {
    name: 'volo', about: 'from vine to vine: the click, the leap, the swing, the flight', screen: isRunning,
    async play(player, context) {
      const used = new Set()
      await film(player, context, 'volo', async () => {
        for (let swings = 0; swings < 2; swings++) {
          const { hero, vines, places } = player.state
          const vine = nextVine(vines, hero.at, places.seeds[1], used)
          if (!vine) throw new Error('no vine is near')
          used.add(vine.index)
          // One that hangs too far away does not count.
          if (!await player.swing(vine, { isHidden: swings > 0 })) swings--
        }
        await letPass(player, 0.6)
      }, { most: 96 })
    },
  },
  {
    name: 'cammino', about: 'the forest while somebody comes nearer', screen: isRunning,
    async play(player, context) {
      const goal = player.state.places.seeds[0]
      const { start } = player.state.places
      await stand(player, plus(start, times(heading(start, goal), 25)))
      const isMet = state => nearestEnemy(state)?.distance < 14
      await film(player, context, 'cammino', () => player.runTo(goal, { near: 10, seconds: 200, isEnough: isMet }), { every: 350 })
    },
  },
  {
    name: 'troll', about: 'a fight with a troll of mud', screen: isRunning,
    play: (player, context) => duel(player, context, 'troll', 0),
  },
  {
    name: 'caduta', about: 'the hero falls and comes back at the altar', screen: isIn('InGame'),
    async play(player, context) {
      await film(player, context, 'caduta', async () => {
        await letPass(player, 0.3)
        await player.driver.send({ hurt: 5000 })
        await player.until('the end of the fight', isIn('InGame', 'Fallen'), { seconds: 60 })
        await letPass(player, 2.5)
        await player.getUp()
        await letPass(player, 1.5)
      }, { every: 150 })
    },
  },
  {
    name: 'drone', about: 'a fight with the sawing drones', screen: isRunning,
    play: (player, context) => duel(player, context, 'drone', 1),
  },
  {
    name: 'ragno', about: 'a fight with the weaving spiders', screen: isRunning,
    play: (player, context) => duel(player, context, 'ragno', 2),
  },
  {
    name: 'agguato', about: 'enemies attack out of nowhere', screen: isRunning,
    async play(player, context) {
      const { start, heart } = player.state.places
      // Half way between the village and the heart, and to and fro. No seed is near, whose guards would come as well.
      const [a, b] = [0.4, 0.65].map(share => heart.map((value, i) => value + (start[i] - value) * share))
      await stand(player, plus(a, [0, 3, 0]))
      const isAttacked = state => Boolean(player.find(state, 'avviso-imboscata'))
      const end = Date.now() + AMBUSH * 1000 * player.patience
      while (!isAttacked(player.state)) {
        if (Date.now() > end) throw new Error(`nobody has attacked within ${AMBUSH} s`)
        for (const goal of [b, a]) await player.runTo(goal, { near: 3, seconds: 40, isEnough: isAttacked })
      }
      await film(player, context, 'agguato', async () => {
        // Look round for whoever comes, let him come near, and fight.
        await player.turnTo(nearestEnemy(player.state).at)
        const later = (state, seconds) => state.frame + (seconds * 1000) / SLOW
        const [waits, isNear] = [later(player.state, 10), state => !(nearestEnemy(state)?.distance > 7)]
        const { frame } = await player.until('somebody near', state => isNear(state) || state.frame > waits, { seconds: 120 })
        const ends = later({ frame }, 4)
        await player.fight(state => state.frame > ends || !nearestEnemy(state), { seconds: 120 })
      }, { every: 250, most: 60 })
    },
  },
  {
    name: 'finale', about: 'the heart of the forest burns again', screen: isRunning,
    async play(player, context) {
      const { seeds, heart } = player.state.places
      for (let seed = 0; seed < seeds.length; seed++) {
        await player.appearAt(seeds[seed])
        await player.fight(state => !(nearestEnemy(state)?.distance < 20), { seconds: 180 })
        await player.takeSeed(seed)
      }
      await player.appearAt(heart)
      await player.fight(state => !(nearestEnemy(state)?.distance < 20))
      await player.runTo(heart, { near: 4, seconds: 40, isEnough: state => state.action === 'Rekindle' })
      await film(player, context, 'finale', async () => {
        await player.pressUntil('Enter', 'the ending', isIn('InGame', 'Won'), { seconds: 120 })
        await letPass(player, 2)
      }, { every: 250 })
    },
  },
]
