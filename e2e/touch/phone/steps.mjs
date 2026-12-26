// What the script does with the phone, the most important first. A step is left out when there is no time for it any more.
//
//   name, about     for the report
//   seconds         what it usually takes on a phone; whoever has less time left does not begin it
//   play(tour)      does it, and writes what it finds into `tour.found` (report.mjs reads that)
//
// The next one: an entry here. Every step begins wherever the one before has left the game: `tour.toForest()` gets it into the forest from
// anywhere.
import { flatDistance } from '../../play/helpers.mjs'

export const isIn = (screen, phase) => state => state.screen === screen && (!phase || state.phase === phase)
export const isRunning = state => state.screen === 'InGame' && state.phase === 'Running' && Boolean(state.hero)
const isPaused = isIn('InGame', 'Paused')

/** The levels of the options, in the order in which the row goes through them, and their names there. */
const LEVELS = [['basso', 'Bassa'], ['medio', 'Media'], ['alto', 'Alta']]

export const STEPS = [
  {
    name: 'first start', about: 'seconds from the tap on the icon to the title, for the first time after installing', seconds: 25,
    async play(tour) {
      await tour.start('first')
      await tour.picture('title')
    },
  },
  {
    name: 'new game', about: 'menu, choice of the hero, the forest', seconds: 25,
    async play(tour) {
      const { hand } = tour
      await tour.toMenu()
      await hand.choose('menu-nuova', 'the choice of the hero', state =>
        state.screen === 'CharacterSelect' || Boolean(hand.find(state, 'domanda-nuova')))
      if (hand.find(hand.state, 'domanda-nuova')) await hand.choose('domanda-nuova-si', 'the choice of the hero', isIn('CharacterSelect'))
      await tour.pause(1500)
      await tour.picture('heroes')
      await tour.chooseHero()
      await tour.pause(3000)
      await tour.picture('forest')
    },
  },
  {
    name: 'standing', about: 'pictures per second at Automatica while nothing happens', seconds: 25,
    async play(tour) {
      await tour.toForest()
      // Shaders, sounds and the first journey of Automatica
      await tour.pause(4000)
      await tour.count('Automatica', 'standing', 12, seconds => tour.pause(seconds * 1000))
    },
  },
  {
    name: 'running', about: 'the same while the hero runs through new parts of the forest', seconds: 35,
    async play(tour) {
      await tour.toForest()
      await tour.count('Automatica', 'running', 25, seconds => tour.mover.run(seconds).then(metres => `${metres} m`))
    },
  },
  {
    name: 'swinging', about: 'the same from vine to vine', seconds: 55,
    async play(tour) {
      await tour.toForest()
      await tour.mover.toVines()
      await tour.count('Automatica', 'swinging', 25, seconds => tour.mover.swing(seconds).then(vines => `${vines} vines`))
    },
  },
  {
    name: 'fighting', about: 'the same in a fight', seconds: 50,
    async play(tour) {
      await tour.toForest()
      await tour.mover.toEnemies()
      await tour.count('Automatica', 'fighting', 25, seconds => tour.mover.fight(seconds).then(enemies => `${enemies} defeated`),
        { halfway: 'fight', again: () => tour.mover.toEnemies() })
    },
  },
  {
    name: 'home and back', about: 'the home key pauses and saves; coming back finds the same place', seconds: 25,
    async play(tour) {
      const { hand } = tour
      await tour.toForest()
      const before = await tour.stand()
      await hand.home()
      await tour.pause(4000)
      if (!await tour.phone.pid()) throw new Error('the game does not live in the background')
      await tour.phone.shell(`am start -n ${tour.activity}`)
      hand.frame = null
      const state = await hand.until('the pause after coming back', isPaused, { seconds: 20 })
      await tour.picture('pause')
      const metres = flatDistance(before.hero.at, state.hero.at)
      if (metres > 2) throw new Error(`the hero stands ${metres.toFixed(1)} m away from where he was`)
      await hand.choose('pausa-riprendi', 'the game to go on', isRunning)
      tour.proves('home key and back: paused, the same place, and Riprendi goes on')
    },
  },
  {
    name: 'thumb', about: 'a real finger drags the stick, and the hero runs', seconds: 12,
    async play(tour) {
      const { hand } = tour
      await tour.toForest()
      const before = await tour.stand()
      const [width, height] = before.size
      const from = [width * 0.2, height * 0.72]
      let far = 0
      // Forward, and if a trunk stands there, to one side.
      for (const to of [[0, -60], [60, 0], [-60, 0]]) {
        await hand.swipe(from, [from[0] + to[0], from[1] + to[1]], 1500)
        await hand.look()
        far = Math.max(far, flatDistance(before.hero.at, hand.state.hero.at))
        if (far > 1.5) break
      }
      if (far <= 1.5) throw new Error(`the hero moved only ${far.toFixed(1)} m`)
      tour.proves(`a finger on the left part of the screen makes the hero run (${far.toFixed(0)} m)${hand.isForbidden ? '; the phone allows no touches by cable, so the test hooks made them' : ''}`)
    },
  },
  {
    name: 'back key', about: 'the back key opens the pause and closes it', seconds: 10,
    async play(tour) {
      const { hand } = tour
      await tour.toForest()
      await hand.back('the pause after the back key', isPaused)
      await tour.pause(1000)
      await hand.back('the game to go on after the back key', isRunning)
      tour.proves('back key: opens the pause and closes it')
    },
  },
  {
    name: 'ended', about: 'Android ends the app in the background; Continua brings the same game back. With the second time to the title', seconds: 45,
    async play(tour) {
      const { hand } = tour
      await tour.toForest()
      const before = await tour.stand()
      await hand.home()
      await tour.pause(3000)
      await tour.end('kill')
      await tour.start('second')
      await tour.toMenu()
      await hand.choose('menu-continua', 'the forest', isRunning, { seconds: 40 })
      const metres = flatDistance(before.hero.at, hand.state.hero.at)
      if (metres > 3) throw new Error(`Continua puts the hero ${metres.toFixed(1)} m away from where he was`)
      if (hand.state.hero.id !== before.hero.id) throw new Error(`Continua brings ${hand.state.hero.id} instead of ${before.hero.id}`)
      tour.proves('end of the process: Continua brings the same hero back to the same place')
    },
  },
  ...LEVELS.map(([level, name]) => ({
    name: `level ${name}`, about: `pictures per second at ${name}, standing, running and swinging`, seconds: 45,
    async play(tour) {
      await tour.setLevel(level)
      await tour.toForest()
      await tour.pause(1500)
      await tour.count(name, 'standing', 8, seconds => tour.pause(seconds * 1000))
      await tour.count(name, 'running', 15, seconds => tour.mover.run(seconds).then(metres => `${metres} m`))
      await tour.picture(`forest-${level}`)
    },
  })),
  {
    name: 'map', about: 'the map', seconds: 12,
    async play(tour) {
      const { hand } = tour
      await tour.toForest()
      await hand.back('the pause', isPaused)
      await hand.choose('pausa-mappa', 'the map', state => hand.find(state, 'mappa-titolo'))
      await tour.pause(1000)
      await tour.picture('map')
      await tour.toForest()
    },
  },
  {
    name: 'sheet', about: 'hero and quests, options, controls', seconds: 20, isExtra: true,
    async play(tour) {
      const { hand } = tour
      for (const [button, title, file] of [['pausa-scheda', 'scheda-titolo', 'sheet'], ['menu-opzioni', 'opzioni-titolo', 'options'], ['menu-comandi', 'comandi-titolo', 'controls']]) {
        await tour.toForest()
        await hand.back('the pause', isPaused)
        await hand.choose(button, file, state => hand.find(state, title) && !hand.find(state, 'pausa-riprendi'))
        await tour.pause(700)
        await tour.picture(file)
      }
      await tour.toForest()
    },
  },
  {
    name: 'on and on', about: 'plays on until the time is over: does heat make it slower?', seconds: 60, isExtra: true,
    async play(tour) {
      await tour.setLevel('auto')
      const part = Math.max(30, Math.min(60, (tour.left - 15) / 4))
      for (let i = 0; i < 4 && tour.left > part + 10; i++) {
        await tour.toForest()
        if (i % 2 === 0) {
          await tour.mover.toVines()
          await tour.count('Automatica', 'swinging', part, seconds => tour.mover.swing(seconds).then(vines => `${vines} vines, after ${tour.clock()}`))
        } else {
          await tour.count('Automatica', 'running', part, seconds => tour.mover.run(seconds).then(metres => `${metres} m, after ${tour.clock()}`))
        }
        await tour.measureHeat('while playing on')
      }
    },
  },
]
