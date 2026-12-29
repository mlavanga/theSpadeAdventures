// The game from the title to the end, step by step (plan section 9 B, exit criterion 2). Each step does something and waits until the
// game shows its effect; whatever does not happen ends the step with a message that says what was missing.
//
// The next step: an entry here. `screen` says where the game has to be before it; otherwise the step is not tried.
//   isExtra      only on the way to the ending (--ending)
//   needsServer  only where another device can save as well
//   needs        something that not every driver can do (e2e/play/drivers.mjs)
//
// In its second argument a step finds the hero that was asked for, `picture(name)` for a picture in between, and `placeOf(name)`, the middle
// of a place of the forest.
import { setTimeout as sleep } from 'node:timers/promises'
import {
  DONE, brief, failureOf, flatDistance, foundPlaces, isNewer, lostBetween, nearestLadder, nearestOnHisLevel, nextVine, plus, taskOf, times,
} from './helpers.mjs'
import { roundFrom, textsIn, wordsLeft } from './language.mjs'
import { SEEN_FRAMES } from './player.mjs'

const isIn = (screen, phase) => state => state.screen === screen && (!phase || state.phase === phase)
const isRunning = isIn('InGame', 'Running')
/** So often somebody who falls may try again. */
const FIGHTS = 4

/**
 * What the guardians ask for and a script can do in a minute: whom to defeat, how many of them, and how many vines in a row. The enemies come
 * by a test hook, because the dice of the forest decide who attacks whom, and where.
 */
const QUESTS = {
  toro: { quest: 'campana', title: 'incarico-campana', gift: 'dono-nodo', enemy: 'troll_di_fango', count: 2, vines: 0 },
  ambra: { quest: 'rami', title: 'incarico-rami', gift: 'dono-piuma', enemy: 'ragno_tessitore', count: 3, vines: 3 },
}
/** The quests that stay open. Whoever is played asks nobody for anything. */
const OTHERS = { iara: ['acque', 'incarico-acque'], zeno: ['ferri', 'incarico-ferri'] }
/** Whom the hero meets in the village: the one whose quest he finishes, and the one whose quest he only takes on. */
const guardiansOf = hero => ({ first: hero === 'toro' ? 'ambra' : 'toro', second: hero === 'iara' ? 'zeno' : 'iara' })

/** The parts of the forest. The map writes their names, but does not count them among the places that can be found. */
const ZONES = ['villaggio', 'fangaia', 'cantiere', 'tana', 'ceiba'].map(name => `luogo-${name}`)

/** One lord of the three: his arena, his bit in the saved game, and the level with which the hero comes. */
const LORD = { kind: 'mapinguari', arena: 'luogo-radura', bit: 1, level: 14 }
/** The arena without the wood around it, and how far outside of it the hero begins, in metres. */
const ARENA = { radius: 18, before: 22 }
/**
 * When the graphics card was taken away, the hero has to stand at most so many metres beside his place again, at most so many seconds later. That
 * place is farther `away` from the one where the game was stored last.
 */
const BACK = { metres: 8, seconds: 20, away: 20 }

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
    name: 'villaggio', about: 'Mirta teaches the first steps, and a guardian gives thanks for a quest that is done', screen: isRunning,
    async play(player, { hero, picture }) {
      const lesson = async (task, what) => player.until(what, state => taskOf(state, 'passi') === task)
      await player.meet('mirta')
      await picture('mirta')
      await player.hear(['risposta-salgo'])
      await lesson(1, 'Mirta to send him up a ladder')
      await player.climb(nearestLadder(player.state))
      await lesson(2, 'the platform to count')
      // Not far away: 45 m from the village the lesson is over.
      const { vines, places, hero: up } = player.state
      const vine = nextVine(vines, up.at, places.start, new Set())
      if (!vine) throw new Error('no vine hangs at the platform of the first ladder')
      if (!await player.swing(vine, { isHidden: true })) throw new Error(`nobody reaches vine ${vine.index} from the platform of the first ladder`)
      await lesson(3, 'the vine to count')
      await player.pressUntil('Tab', 'the first superpower to count', state => taskOf(state, 'passi') === 4, { seconds: 30 })
      await player.pressUntil('ShiftLeft', 'the second superpower to count', state => taskOf(state, 'passi') === 5, { seconds: 30 })
      await picture('lesson')
      await toPerson(player, 'mirta')
      await player.meet('mirta')
      await player.hear()
      await lesson(DONE, 'the end of the lesson')
      if (player.state.game.sap < 3) throw new Error(`Mirta has given ${player.state.game.sap} flasks and not 3`)

      const { first, second } = guardiansOf(hero)
      const { quest, enemy, count, vines: chain } = QUESTS[first]
      await player.meet(first)
      await picture(first)
      await player.hear(['risposta-accetto'])
      await player.until(`the quest ${quest}`, state => taskOf(state, quest) === 0)
      // Out of the village, on the way that the compass shows, and down to the ground: from a platform he strikes nobody below, and falls.
      const from = player.state.hero.at
      const isBelow = ({ hero }) => hero.is_on_ground && hero.height < 1 && flatDistance(hero.at, from) > 30
      await player.journey('the ground on the way to the enemies', () => player.press('KeyG'), isBelow)
      await defeat(player, enemy, count, state => taskOf(state, quest) > 0)
      await picture('enemies')
      if (chain > 0) {
        await player.travel(nearestLadder(player.state).tip, { near: 6 })
        await player.climb(nearestLadder(player.state))
        await player.swings(chain)
      }
      await toPerson(player, first)
      await player.meet(first)
      await player.hear()
      await player.until('the thanks for the quest', state => taskOf(state, quest) === DONE)

      const [other] = OTHERS[second]
      await player.meet(second)
      await player.hear(['risposta-accetto'])
      return player.until(`the quest ${other}`, state => taskOf(state, other) === 0)
    },
  },
  {
    name: 'run', about: 'the hero runs after the pointer', screen: isRunning,
    async play(player) {
      const start = player.state.hero.at
      const { tip } = nearestLadder(player.state)
      // To the nearest place beside the ladder, from where the way up is free. He may stand there already: then to the next one.
      const [beside] = [[8, 4], [-8, 4], [8, -4], [-8, -4]].map(([x, z]) => plus(tip, [x, 0, z]))
        .filter(place => flatDistance(place, start) > 8).sort((a, b) => flatDistance(a, start) - flatDistance(b, start))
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
    play: player => player.swings(4),
  },
  {
    name: 'fight', about: 'the guards of an ancient seed are defeated', screen: isRunning,
    async play(player) {
      const place = player.state.places.seeds[nearestSeed(player.state)]
      const isQuiet = state => !(nearestOnHisLevel(state)?.distance < 20) && !state.hero.way.startsWith('Vine')
      for (let fight = 0; fight < 2 * FIGHTS; fight++) {
        await player.travel(place, { near: 14, isEnough: state => nearestOnHisLevel(state)?.distance < 12 })
        const { hero: { at: from }, game: { enemies_defeated: before } } = player.state
        const isOnTheWay = flatDistance(from, place) > 40
        let hasFallen = false
        await player.fight(state => {
          hasFallen ||= state.phase === 'Fallen'
          // At the seed somebody waits, even if he is not to be seen yet. On the way there it is an ambush, which only has to be over. Whoever
          // falls wakes up at the last altar, perhaps far from the enemies, and has to go back to them.
          const isOver = isQuiet(state) && (state.game.enemies_defeated > before || isOnTheWay || hasFallen)
          return state.phase === 'Running' && (isOver || flatDistance(state.hero.at, from) > 40)
        })
        const { hero, game } = player.state
        if (game.enemies_defeated > before && flatDistance(hero.at, place) < 40) {
          player.note(`${game.enemies_defeated - before} enemies defeated`)
          return player.state
        }
      }
      throw new Error(`the guards have not been defeated in ${2 * FIGHTS} fights. Now: ${brief(player.state)}`)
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
    name: 'scheda', about: 'C shows hero, quests and gifts, and a click on a quest leads the compass there', screen: isRunning,
    async play(player, { hero, picture }) {
      const { first, second } = guardiansOf(hero)
      const [quest, title] = OTHERS[second]
      await player.openPage('KeyC', 'scheda-titolo')
      await picture('page')
      const missing = ['scheda-incarichi', 'scheda-doni', 'incarico-semi', title, QUESTS[first].gift].filter(name => !player.find(player.state, name))
      if (missing.length) throw new Error(`the page does not show ${missing.map(name => player.label(name)).join(', ')}`)
      const isFollowed = name => state => (state.game.follows ?? 'semi') === name
      for (const [name, label] of [['semi', 'incarico-semi'], [quest, title], ['semi', 'incarico-semi']]) {
        await player.choose(label, `the compass to show ${label}`, isFollowed(name))
      }
      return player.closePages()
    },
  },
  {
    name: 'mappa', about: 'M shows the map with everything that was found', screen: isRunning,
    async play(player, { picture }) {
      const state = await player.openPage('KeyM', 'mappa-titolo')
      await picture('page')
      const count = foundPlaces(state, player.label('mappa-trovati'))
      const found = state.game.places_found.filter(name => !ZONES.includes(name))
      if (!count || count.found !== found.length || count.all <= count.found) {
        throw new Error(`the map says ${count?.found} places of ${count?.all}, and the game knows ${found.join(', ') || 'none'}`)
      }
      const missing = ['mappa-tu', 'mappa-meta', 'mappa-altare', 'mappa-persone', 'mappa-ignoto', 'luogo-villaggio'].filter(name => !player.find(state, name))
      if (missing.length) throw new Error(`the map does not show ${missing.map(name => player.label(name)).join(', ')}`)
      player.note(`${count.found} places of ${count.all}`)
      return player.closePages()
    },
  },
  {
    name: 'viaggio', about: 'a click on the map sends the hero to the other end of the way, and he gets there by himself', screen: isRunning,
    async play(player, { picture }) {
      const { start } = player.state.places
      const from = player.state.hero.at
      // Home, or if he is there, to a place that nobody has found yet.
      const isHome = flatDistance(from, start) < 80
      const setOut = async () => {
        if (player.state.phase === 'Running') await player.openPage('KeyM', 'mappa-titolo')
        const { state } = player
        // The sheet lies on the right side. The sign in the legend, on the left one, is no place.
        const middle = [state.size[0] * 0.63, state.size[1] * 0.45]
        const away = ({ at }) => Math.hypot(at[0] - middle[0], at[1] - middle[1])
        const signs = state.texts.filter(({ text, at }) => text === player.label('mappa-ignoto-segno') && at[0] > state.size[0] * 0.42)
        const sign = isHome ? signs.toSorted((a, b) => away(a) - away(b))[0] : player.find(state, 'luogo-villaggio')
        if (!sign) throw new Error('the map does not show where to go')
        await player.click(sign.at)
      }
      const began = Date.now()
      let longest = 0
      const isThere = state => {
        longest = Math.max(longest, state.journey ?? 0)
        const metres = flatDistance(state.hero.at, from)
        return state.phase === 'Running' && state.journey === null && state.hero.is_on_ground && metres > 60 && (isHome || flatDistance(state.hero.at, start) < 70)
      }
      const isOnHisWay = state => typeof state.journey === 'number' && flatDistance(state.hero.at, from) > 15
      await player.journey('the hero on his way', setOut, state => isOnHisWay(state) || isThere(state), { seconds: 90 })
      await picture('way')
      const state = await player.journey('the end of the journey', setOut, isThere)
      player.note(`${flatDistance(from, state.hero.at).toFixed(0)} m as the crow flies in ${Math.round((Date.now() - began) / 1000)} s; the way was ${Math.round(longest)} m long`)
      return state
    },
  },
  {
    name: 'tasti', about: 'the Linfa gets another key, is drunk with it, and gets its own one back', screen: isRunning,
    async play(player, { picture }) {
      const keyOf = ({ settings }) => settings.keys.cura?.code ?? 'KeyH'
      const change = async (code, isPictured) => {
        await player.pressUntil('Escape', 'the pause', state => state.phase === 'Paused' && player.find(state, 'pausa-salva'))
        await player.openPage('menu-opzioni', 'opzioni-titolo')
        await player.choose('opzioni-tasti', 'the section of the keys', state => player.find(state, 'tasti-cura'))
        await player.choose('tasti-cura', 'the page to wait for a key', state => player.find(state, 'tasti-attesa'))
        if (isPictured) await picture('waits')
        await player.press(code)
        await player.until(`${code} for the Linfa`, state => keyOf(state) === code)
        if (isPictured) await picture('changed')
        return player.closePages()
      }
      await change('KeyJ', true)
      const { sap, bosses_defeated } = player.state.game
      if (sap < 1) player.note(`nothing to drink, so J was not tried (${bosses_defeated} lords)`)
      else {
        await player.driver.send({ hurt: Math.round(player.state.hero.life[1] * 0.4) })
        await player.until('a wound', ({ hero }) => hero.life[0] < hero.life[1] * 0.8, { seconds: 10 })
        await player.pressUntil('KeyJ', 'a flask less', ({ game }) => game.sap < sap)
      }
      return change('KeyH', false)
    },
  },
  {
    name: 'lingua', about: 'a click on the language changes every word at once, on the page and in the forest, once around all of them', screen: isRunning,
    async play(player, { language, picture }) {
      for (const next of roundFrom(language)) {
        await player.pressUntil('Escape', 'the pause', state => state.phase === 'Paused' && player.find(state, 'pausa-salva'))
        await player.openPage('menu-opzioni', 'opzioni-titolo')
        await player.choose('opzioni-lingua', 'the section of the language', state => player.find(state, 'opzione-lingua-nota'))
        // The line below its name belongs to the row as well. In English section and row have the same name.
        await player.choose('opzione-lingua-nota', `the options to say ${next}`, state => state.settings.language === next)
        const before = player.texts
        player.texts = textsIn(next)
        for (const place of ['page', 'forest']) {
          if (place === 'forest') await player.closePages()
          await player.frames(SEEN_FRAMES)
          await picture(`${next}-${place}`)
          const { texts } = await player.look()
          const left = wordsLeft(texts, before, player.texts)
          if (left.length) throw new Error(`the ${place} still says ${left.join(', ')} after the change to ${next}`)
          if (place === 'page' && !player.find(player.state, 'opzioni-titolo')) throw new Error(`the page has no title in ${next}`)
        }
      }
      return player.state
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
      const lost = lostBetween(state.saved, state.hero, state.game).filter(what => state.hero.is_on_ground || !what.startsWith('place:'))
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
    name: 'signore', about: 'a lord of the forest falls in his arena, and the game keeps it by itself', screen: isRunning,
    async play(player, { placeOf, picture }) {
      const { driver } = player
      const arena = placeOf(LORD.arena)
      const isFallen = ({ game }) => Boolean(game.bosses_defeated & LORD.bit)
      const isAwake = ({ enemies }) => enemies.some(({ kind, life, distance }) => kind === LORD.kind && life[0] > 0 && distance < ARENA.radius)
      if (isFallen(player.state)) throw new Error('he has fallen already')
      await driver.send({ level: LORD.level })
      player.note(`level ${LORD.level} and the place before the arena by the test hooks`)
      for (let tries = 0; tries < FIGHTS && !isFallen(player.state); tries++) {
        // From the side of the great tree, where the way comes from
        const out = times(arena, (Math.hypot(...arena) - ARENA.radius - ARENA.before) / Math.hypot(...arena))
        await player.land(out)
        await player.turnTo(plus([arena[0], player.state.hero.at[1], arena[2]], [0, 2, 0]))
        if (!tries) await picture('before')
        await player.runTo(arena, { near: 6, seconds: 60, isEnough: state => isAwake(state) || state.phase !== 'Running' })
        await player.until('the lord to wake up', state => isAwake(state) || state.phase !== 'Running', { seconds: 15 })
        if (!tries) await picture('awake')
        const began = Date.now()
        // Whoever falls gets up at an altar, far away from here.
        await player.fight(state => isFallen(state) || (state.phase === 'Running' && flatDistance(state.hero.at, arena) > 70), { seconds: 240 })
        player.note(`${isFallen(player.state) ? 'he fell' : 'the hero fell'} after ${Math.round((Date.now() - began) / 1000)} s`)
      }
      if (!isFallen(player.state)) throw new Error(`the lord has won ${FIGHTS} fights`)
      const state = await player.until('the victory in the saved game', ({ saved, saving }) => saving === 'Idle' && Boolean((saved?.bosses_defeated ?? 0) & LORD.bit))
      await picture('fallen')
      return state
    },
  },
  {
    name: 'ripresa', about: 'the graphics card is taken away; soon the hero stands at the same place again', screen: isRunning, needs: 'loseGraphics',
    async play(player, { picture }) {
      const { driver } = player
      // The game stores itself every ten seconds. Only far away from the place that was stored last one sees that the page stores it once more
      // before it goes, so he runs until that is so.
      const isAway = ({ hero, saved }) => Boolean(saved?.place) && flatDistance(hero.at, saved.place) > BACK.away
      const ways = [[30, 0, 0], [-30, 0, 0], [0, 0, 30], [0, 0, -30]]
      let before = null
      for (const way of [...ways, ...ways, ...ways]) {
        await player.runTo(plus(player.state.hero.at, way), { near: 3, seconds: 20 }).catch(() => {})
        await player.until('the hero to stand', ({ hero }) => hero.is_on_ground && Math.hypot(...hero.velocity) < 0.1)
        // The game notes twice a second where he stands on firm ground.
        await sleep(700)
        before = await player.look()
        if (isAway(before)) break
      }
      if (!isAway(before)) throw new Error(`no way leads ${BACK.away} m away from the place where the game was stored`)
      await driver.loseGraphics()
      const began = Date.now()
      const seconds = () => (Date.now() - began) / 1000
      player.state = null
      const isTime = player.nowAndThen()
      let reason = null
      for (;;) {
        // `look` would call it a failure, which it is, but not the end.
        const state = await driver.state()
        const failure = failureOf(state)
        if (seconds() > 90 * player.patience) throw new Error(`the game has not come back within ${Math.round(seconds())} s. Now: ${brief(state)}`)
        if (failure !== null && reason === null) {
          reason = failure
          await sleep(300)
          await picture('stopped')
        }
        if (failure === null && state?.screen) {
          player.state = state
          if (isRunning(state) && state.hero && state.frame < before.frame + 1) break
          if (state.screen === 'MainMenu' && player.find(state, 'menu-continua')) {
            if (isTime(state)) await player.click(player.find(state, 'menu-continua').at)
          } else if (state.screen === 'Title' && isTime(state)) await player.press('Enter')
        } else if (failure !== null && isTime({ frame: Math.round(seconds() * 60) })) {
          // "Ricarica" has the keyboard.
          await player.press('Enter')
        }
        await sleep(60)
      }
      const [later, { hero, game }] = [seconds(), player.state]
      const metres = flatDistance(hero.at, before.hero.at)
      player.note(`the page said "${reason}"; ${metres.toFixed(1)} m beside the old place after ${later.toFixed(1)} s`)
      if (metres > BACK.metres) throw new Error(`the hero stands ${metres.toFixed(1)} m away from where he was`)
      const lost = ['level', 'seeds_found', 'bosses_defeated'].filter(what => game[what] !== before.game[what])
      if (lost.length) throw new Error(`lost: ${lost.join(', ')}`)
      if (later > BACK.seconds * player.patience) throw new Error(`it took ${later.toFixed(1)} s and not ${BACK.seconds * player.patience}`)
      return player.state
    },
  },
  {
    name: 'ending', about: 'all seeds, then the heart of the forest burns again', screen: isRunning, isExtra: true,
    async play(player, { picture }) {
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
      await player.pressUntil('Enter', 'the ending', isIn('InGame', 'Won'), { seconds: 40 })
      await picture('light')
      // First the light climbs the tree. The page with the last words comes after it.
      return player.until('the last page', state => player.find(state, 'fine-titolo'), { seconds: 40 })
    },
  },
]

/** To somebody of the village, on the way that the compass shows. */
const toPerson = (player, who) => player.journey(`the way back to ${who}`, () => player.press('KeyG'), ({ hero, people, journey }) => {
  const person = people.find(({ id }) => id.toLowerCase() === who)
  return journey === null && hero.is_on_ground && Boolean(person) && flatDistance(person.at, hero.at) < 6
}, { seconds: 150 })

/** Fights so many enemies of a kind, one after the other. They come by a test hook. */
async function defeat(player, kind, count, isEnough) {
  for (let number = 0; number < 3 * count && !isEnough(player.state); number++) {
    if (player.state.hero.way.startsWith('Vine')) await player.dismount()
    if (!nearestEnemy(player.state)) {
      await player.driver.send({ summon: [kind, 9] })
      await player.until('an enemy', state => nearestEnemy(state), { seconds: 10 })
    }
    const before = player.state.game.enemies_defeated
    await player.fight(state => state.phase === 'Running' && !state.hero.way.startsWith('Vine') && (state.game.enemies_defeated > before || !nearestEnemy(state)))
  }
  return player.until(`${count} enemies to count for the quest`, isEnough, { seconds: 5 })
}

const hasSeed = ({ game }, seed) => Boolean(game.seeds_found & (1 << seed))
export const nearestEnemy = ({ enemies }) => enemies.find(({ life }) => life[0] > 0) ?? null

/** The nearest seed that has not been found yet. */
function nearestSeed(state) {
  const open = state.places.seeds.map((_, seed) => seed).filter(seed => !hasSeed(state, seed))
  if (!open.length) throw new Error('no seed is left')
  return open.sort((a, b) => flatDistance(state.places.seeds[a], state.hero.at) - flatDistance(state.places.seeds[b], state.hero.at))[0]
}
