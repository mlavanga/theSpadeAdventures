// What somebody does who has nothing but fingers: the usual steps of e2e/play/steps.mjs, played by touch, and everything that only fingers do.
// Every step does something and waits until the game shows its effect. `picture(name)` in the second argument takes a picture in between,
// for whoever looks at the pages afterwards.
//
//   screen       where the game has to be before it; otherwise the step is not tried
//   needsApp     only in the app: the home key, the back key
//   hasCurtain   at its end the hero appears elsewhere, and the game stays dark for a moment
//   word         a text of assets/i18n/it that the game has only if it can do this. Older ones are played as well
//
// The next one: an entry in TRIAL.
import { setTimeout as sleep } from 'node:timers/promises'
import { angleOf, brief, flatDistance, heading, lostBetween, plus, times, turnBetween, turned } from '../play/helpers.mjs'
import { STEPS, nearestEnemy } from '../play/steps.mjs'
import { SEEN_FRAMES, scaleOf } from '../play/touch.mjs'

const isIn = (screen, phase) => state => state.screen === screen && (!phase || state.phase === phase)
export const isRunning = state => state.screen === 'InGame' && state.phase === 'Running' && Boolean(state.hero)
const isPaused = isIn('InGame', 'Paused')
const usual = (name, more = {}) => ({ ...STEPS.find(step => step.name === name), ...more })
/** Pages fly in and out for a moment. */
const SETTLED_MS = 700

/** Opens a page with a key, that is with its button, or with an entry of the pause. Its way back may be called like an entry of the pause. */
async function open(player, how, title) {
  const isOpen = state => state.phase === 'Paused' && Boolean(player.find(state, title)) && !player.find(state, 'pausa-salva')
  if (how.startsWith('Key')) await player.pressUntil(how, `the page ${title}`, isOpen)
  else await player.choose(how, `the page ${title}`, isOpen)
  await sleep(SETTLED_MS)
  return player.look()
}

/** Back to the pause, or to the forest, one page after the other. */
const back = (player, what, isTrue) => player.pressUntil('Escape', what, isTrue)
const isPause = player => state => state.phase === 'Paused' && Boolean(player.find(state, 'pausa-riprendi')) && Boolean(player.find(state, 'pausa-salva'))

/** Everything on a page that does not scroll has to be on the screen, or somebody cannot read or press it. */
export function isWhole(player, names) {
  const [width, height] = player.state.size
  const hidden = names.filter(name => {
    const found = player.find(player.state, name)
    if (!found) return true
    const reach = found.size.map(length => length / 2)
    return found.at.some((at, axis) => at - reach[axis] < 0 || at + reach[axis] > [width, height][axis])
  })
  if (hidden.length) throw new Error(`not whole on a screen of ${width.toFixed(1)} x ${height.toFixed(1)}: ${hidden.map(name => player.label(name)).join(', ')}`)
}

/** How large half a metre of the hero is in the picture, in logical pixels: whoever comes closer sees him larger, and perhaps not all of him. */
async function sizeOfHero(player) {
  const { at } = player.state.hero
  const [low, high] = await player.driver.send({ project: plus(at, [0, 1, 0]) }, { project: plus(at, [0, 1.5, 0]) })
  if (!low.at || !high.at) throw new Error('the hero is not in the picture')
  return Math.abs(low.at[1] - high.at[1])
}

/**
 * Where every text of a page was and where it is now. Many say the same, such as the question marks of the map: they keep their order, so each one is
 * compared with itself.
 */
export function movesOf(before, after) {
  const [old, now] = [before, after].map(({ texts }) => Map.groupBy(texts, ({ text }) => text))
  return [...old].flatMap(([text, were]) => {
    const are = now.get(text)
    return are?.length === were.length ? were.map(({ at }, i) => ({ text, from: at, to: are[i].at, by: Math.hypot(are[i].at[0] - at[0], are[i].at[1] - at[1]) })) : []
  })
}

/** How many times as far apart as before the texts are that have moved: the middle one of all pairs. 1 if they have only moved together. */
export function growthOf(moves) {
  const far = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1])
  const pairs = moves.flatMap((one, i) => moves.slice(i + 1).map(other => [far(one.from, other.from), far(one.to, other.to)]))
  // A name with a bright edge is written several times at nearly the same place.
  const ratios = pairs.filter(([before]) => before > 40).map(([before, after]) => after / before).sort((a, b) => a - b)
  return ratios[Math.floor(ratios.length / 2)] ?? 1
}

/** The page when it has done what the fingers wanted. For the few pictures that takes, a busy computer or the virtual phone may need seconds. */
async function settled(player) {
  await sleep(400)
  let last = await player.look()
  return player.until('the page to stand still', state => {
    if (movesOf(last, state).some(({ by }) => by > 0.5)) last = state
    return state.frame >= last.frame + SEEN_FRAMES
  }, { seconds: 15 })
}

/** Whether the game was saved after `before`: what it has saved then knows of more time that was played. */
const isNewer = (saved, before) => Boolean(saved) && (!before || saved.seconds_played > before.seconds_played)

export const TRIAL = [
  usual('title', { about: 'the game loads and says that one may tap' }),
  usual('menu', {
    about: 'a tap anywhere leads to the menu, wakes the sound and fills the screen',
    async play(player, context) {
      await usual('menu').play(player, context)
      await sleep(SETTLED_MS)
      await player.look()
      isWhole(player, ['menu-nuova', 'menu-opzioni', 'menu-superpoteri', 'menu-comandi', 'menu-riconoscimenti'])
      // Only a browser has to be asked for it.
      if ((await player.driver.gestures?.())?.isFull === false) throw new Error('the tap has not filled the screen')
      return player.state
    },
  }),
  usual('new-game', { about: 'a tap on "Nuova partita" leads to the heroes' }),
  usual('hero', { about: 'a hero, "Scegli" and "Facile", each with a tap', hasCurtain: true }),
  {
    name: 'look', about: 'one finger turns the view, two bring it closer and away again', screen: isRunning,
    async play(player) {
      const before = await player.view()
      await player.drag(260)
      const after = await player.view()
      const turn = Math.abs(turnBetween(before ?? 0, after ?? 0))
      if (before === null || after === null || turn < 40) throw new Error(`the finger turned the view by ${turn.toFixed(0)} degrees and not by about 75`)
      const [width, height] = player.state.size
      // Right of the part that belongs to the stick, also on a small phone with the fingers wide apart
      const middle = [width * 0.72, height * 0.3]
      const start = await sizeOfHero(player)
      await player.pinch(middle, 60, 260)
      await sleep(600)
      await player.frames(4)
      const close = await sizeOfHero(player)
      await player.pinch(middle, 260, 60)
      await sleep(600)
      await player.frames(4)
      const far = await sizeOfHero(player)
      const sizes = `half a metre is ${start.toFixed(0)} pixels, after parting two fingers ${close.toFixed(0)}, after closing them ${far.toFixed(0)}`
      if (!(close > start * 1.1 && far < close * 0.9)) throw new Error(sizes)
      player.note(`turned by ${turn.toFixed(0)} degrees; ${sizes}`)
      return player.look()
    },
  },
  usual('run', { about: 'the thumb leads the hero, and the forest can be heard' }),
  {
    name: 'tap', about: 'one tap on a place far ahead sends the hero there, without a finger on the glass', screen: isRunning,
    async play(player) {
      for (let tries = 0; tries < 4; tries++) {
        const from = player.state.hero.at
        const view = await player.view()
        const ahead = turned([0, 0, 1], view ?? 0)
        // As far as the picture allows, and never behind a button
        const goals = [14, 11, 8].flatMap(far => [0, 15, -15, 30, -30].map(angle => plus(from, times(turned(ahead, angle), far))))
        const places = await player.placesOf(goals)
        const found = places.findIndex(Boolean)
        if (found < 0) { await player.drag(300); continue }
        await player.tap(places[found])
        // On a slow device a second may be a single picture, so both have to pass.
        let stood = { at: from, since: Date.now(), frame: player.state.frame }
        const state = await player.until('the hero to run and to stand again', ({ hero, frame }) => {
          if (flatDistance(hero.at, stood.at) > 0.05) stood = { at: hero.at, since: Date.now(), frame }
          return Date.now() - stood.since > 1500 && frame > stood.frame + 12
        }, { seconds: 20 })
        const [wanted, gone] = [goals[found], state.hero.at].map(place => ({ far: flatDistance(from, place), angle: angleOf(heading(from, place)) }))
        const aside = Math.abs(turnBetween(wanted.angle, gone.angle))
        // How far exactly depends on the ground there, which nobody knows here: a finger points at a slope or at a root.
        const isThere = gone.far > 0.55 * wanted.far && aside < 25
        player.note(`a tap about ${wanted.far.toFixed(0)} m ahead led him ${gone.far.toFixed(1)} m, ${aside.toFixed(0)} degrees beside it`)
        if (isThere) return state
        // A trunk or a stone was in front of that place. Another direction then
        await player.drag(300)
      }
      throw new Error('no tap has led him where it pointed')
    },
  },
  {
    name: 'weapon', about: 'a tap takes the second weapon, the big button strikes with it, a tap brings the first one back', screen: isRunning,
    async play(player, { picture }) {
      const first = player.state.hero.weapon
      const other = ['Digit1', 'Digit2'][1 - first]
      await player.pressUntil(other, 'the second weapon in his hands', state => state.hero.weapon !== first)
      // Beside Mirta or below a vine the big button means something else.
      const from = player.state.hero.at
      const canStrike = state => state.action === 'Attack'
      for (const angle of [0, 90, 180, 270]) {
        if (canStrike(player.state)) break
        await player.runTo(plus(from, times(turned([0, 0, 1], angle), 7)), { near: 1.5, seconds: 8, isEnough: canStrike }).catch(() => {})
      }
      if (!canStrike(player.state)) throw new Error(`the big button strikes nowhere around here: it does ${player.state.action}`)
      await player.pressUntil('Enter', 'a blow with the second weapon', state => /Windup|Attack/.test(state.hero.deed ?? ''))
      await picture('second-weapon')
      return player.pressUntil(['Digit1', 'Digit2'][first], 'the first weapon again', state => state.hero.weapon === first)
    },
  },
  {
    name: 'dodge', about: 'one thumb leads, the other one makes him roll', screen: isRunning,
    async play(player) {
      const from = player.state.hero.at
      const direction = turned([0, 0, 1], (await player.view()) ?? 0)
      const isTime = player.nowAndThen({ milliseconds: 1100, frames: 8 })
      const state = await player.until('a roll', state => state.hero.way === 'Dash' || state.hero.deed === 'Dodge', {
        seconds: 25,
        meanwhile: async state => {
          await player.pointAhead(turned(direction, flatDistance(from, state.hero.at) > 6 ? 180 : 0))
          await player.run(true)
          if (isTime(state)) await player.press('Space')
        },
      })
      await player.run(false)
      return state
    },
  },
  {
    name: 'talk', about: 'a tap on Mirta leads to her, and taps on the answers begin the first quest', screen: isRunning,
    async play(player, { picture }) {
      const mirta = player.state.people?.find(({ id }) => id.toLowerCase() === 'mirta')
      if (!mirta) throw new Error('Mirta is not in the village')
      const lesson = ({ game }) => game.errands.find(({ name }) => name === 'passi')?.step ?? -1
      const before = lesson(player.state)
      if (flatDistance(player.state.hero.at, mirta.at) > 60) await player.appearAt(mirta.at)
      await player.runTo(mirta.at, { near: 7, seconds: 60 })
      const isTime = player.nowAndThen({ milliseconds: 4000 })
      await player.until('Mirta to speak', isIn('InGame', 'Talking'), {
        seconds: 40,
        meanwhile: async state => {
          if (!isTime(state)) return
          const at = await player.turnTo(plus(mirta.at, [0, 1.1, 0]))
          if (at) await player.tap(at)
          else await player.runTo(mirta.at, { near: 3, seconds: 8 }).catch(() => {})
        },
      })
      await sleep(SETTLED_MS)
      await picture('talk')
      const isAnswer = player.nowAndThen({ milliseconds: 900, frames: 10 })
      const state = await player.until('the end of the talk', isRunning, {
        seconds: 60,
        meanwhile: async state => {
          if (state.phase === 'Talking' && isAnswer(state)) await player.tap(answerOf(player, state))
        },
      })
      if (lesson(state) <= before) throw new Error('Mirta has not begun her lesson')
      player.note(`the lesson goes on with step ${lesson(state)}`)
      return state
    },
  },
  {
    ...usual('climb'), about: 'a tap on a ladder leads up to a platform',
    async play(player, context) {
      const state = await usual('climb').play(player, context)
      if (!player.isHigh(state)) throw new Error(`the hero is not on a platform. Now: ${brief(state)}`)
      return state
    },
  },
  usual('swing', { about: 'four vines in a row: a tap onto each, the thumb pushes, the big button lets go' }),
  {
    name: 'flask', about: 'an altar fills the flasks, and the button with the drop heals', screen: isRunning,
    async play(player, { picture }) {
      const altar = player.state.places.altars.toSorted((a, b) => flatDistance(a, player.state.hero.at) - flatDistance(b, player.state.hero.at))[0]
      if (flatDistance(altar, player.state.hero.at) > 40 || player.isHigh()) await player.appearAt(altar)
      await player.runTo(altar, { near: 2.2, seconds: 60, isEnough: state => state.game.sap > 0 })
      const full = await player.until('flasks from the altar', state => state.game.sap > 0, { seconds: 20 })
      const [, whole] = full.hero.life
      // The altar heals as long as he stands there.
      const away = plus(altar, times(heading(altar, player.state.places.start), 12))
      await player.runTo(away, { near: 3, seconds: 20, isEnough: state => flatDistance(state.hero.at, altar) > 8 }).catch(() => {})
      await player.driver.send({ hurt: Math.round(whole * 0.6) })
      const hurt = await player.until('the hero to be hurt', state => state.hero.life[0] < whole * 0.7, { seconds: 10 })
      await sleep(300)
      await picture('flask-ready')
      const { sap } = hurt.game
      await player.pressUntil('KeyH', 'a flask less', state => state.game.sap < sap)
      const state = await player.until('the life to come back', state => state.hero.life[0] > hurt.hero.life[0] + whole * 0.25, { seconds: 15 })
      player.note(`life ${hurt.hero.life[0].toFixed(0)} to ${state.hero.life[0].toFixed(0)}, flasks ${sap} to ${state.game.sap}`)
      return state
    },
  },
  {
    ...usual('fight'), about: 'the guards of an ancient seed are defeated, with both superpowers',
    async play(player, context) {
      player.powers.clear()
      const [seed] = player.state.places.seeds.toSorted((a, b) => flatDistance(a, player.state.hero.at) - flatDistance(b, player.state.hero.at))
      // On the virtual phone running there takes five minutes, and he has run before.
      if (player.driver.home) await player.appearAt(seed)
      await usual('fight').play(player, context)
      // A short fight may be over before the second one is ready.
      for (const [index, key] of ['Tab', 'ShiftLeft'].entries()) {
        if (player.powers.has(index)) continue
        player.note(`power ${index + 1} only after the fight`)
        await player.pressUntil(key, `superpower ${index + 1}`, state => state.hero.recharge[index] > 0, { seconds: 30 })
      }
      if (nearestEnemy(player.state)?.distance < 12) player.note('somebody is still there')
      return player.look()
    },
  },
  usual('seed', { about: 'an ancient seed is found and taken with the big button' }),
  {
    name: 'map', about: 'its button opens the map; two fingers enlarge it, and one moves it', screen: isRunning,
    async play(player, { picture }) {
      const whole = await open(player, 'KeyM', 'mappa-titolo')
      await picture('map')
      const [width, height] = whole.size
      const middle = [width * 0.6, height * 0.5]
      // First two of them: on a tablet the whole map has room, and there is nothing that one finger could move.
      await player.pinch(middle, 80, 260)
      const larger = await settled(player)
      await picture('map-closer')
      const growth = growthOf(movesOf(whole, larger).filter(({ by }) => by > 8))
      if (growth < 1.5) throw new Error(`two fingers that part have made the map ${growth.toFixed(1)} times as large`)
      // One that lifts where it came to rest moves the map by its own way. The first pixels do not count, and at the rim of the map it ends.
      const [across, down] = [-90, 60]
      await player.swipe(middle, [middle[0] + across, middle[1] + down], { milliseconds: 350, rest: 200 })
      const moves = movesOf(larger, await settled(player))
      const along = ({ from, to }) => ((to[0] - from[0]) * across + (to[1] - from[1]) * down) / Math.hypot(across, down)
      const shifted = moves.filter(move => along(move) > 40)
      if (!shifted.length) throw new Error('the map does not follow one finger')
      const way = along(shifted[Math.floor(shifted.length / 2)])
      player.note(`two fingers make it ${growth.toFixed(1)} times as large; one moves ${shifted.length} names by ${way.toFixed(0)} of ${Math.hypot(across, down).toFixed(0)} pixels`)
      return back(player, 'the forest', isRunning)
    },
  },
  {
    name: 'sheet', about: 'its button opens hero and quests, and a finger brings into sight what lies below the edge', screen: isRunning,
    async play(player, { picture }) {
      const first = await open(player, 'KeyC', 'scheda-titolo')
      await picture('sheet')
      const [width, height] = first.size
      const hidden = state => state.texts.filter(({ at, size }) => at[1] + size[1] / 2 > height).map(({ text }) => text)
      const count = hidden(first).length
      for (let swipes = 0; hidden(player.state).length; swipes++) {
        const before = player.state
        await player.swipe([width * 0.5, height * 0.75], [width * 0.5, height * 0.3], { milliseconds: 300, rest: 150 })
        await settled(player)
        const rolled = movesOf(before, player.state).filter(({ from, to }) => from[1] - to[1] > 10)
        const left = hidden(player.state)
        if (left.length && (!rolled.length || swipes > 10)) {
          throw new Error(`${left.length} texts of the page stay below the edge, such as "${left[0].slice(0, 40)}": it ${rolled.length ? 'has no end' : 'does not follow the finger'}`)
        }
      }
      if (count) await picture('sheet-below')
      player.note(count ? `${count} texts lay below the edge, and a finger brought all of them into sight` : 'everything fits on one page')
      return back(player, 'the forest', isRunning)
    },
  },
  {
    name: 'options', about: 'in the pause: a row changes with a tap, a scale follows the finger', screen: isRunning,
    async play(player, { picture }) {
      await player.pressUntil('Escape', 'the pause', isPause(player))
      await sleep(SETTLED_MS)
      await picture('pause')
      await player.look()
      isWhole(player, ['pausa-titolo', 'pausa-riprendi', 'pausa-salva', 'pausa-scheda', 'pausa-mappa', 'menu-opzioni', 'menu-superpoteri', 'menu-comandi', 'pausa-menu'])
      await open(player, 'menu-opzioni', 'opzioni-titolo')
      await picture('options')
      // Since the options have sections, these rows are in the one for the picture.
      if (player.find(player.state, 'opzioni-immagine')) {
        await player.choose('opzioni-immagine', 'the section for the picture', state => player.find(state, 'opzione-ritmo'))
        await sleep(SETTLED_MS)
        await player.look()
        await picture('options-picture')
      }
      const { is_smooth, camera_shake } = player.state.settings
      await player.choose('opzione-ritmo', 'the other pace', state => state.settings.is_smooth !== is_smooth)
      await player.choose('opzione-ritmo', 'the pace as before', state => state.settings.is_smooth === is_smooth)
      await slide(player, 'opzione-scossa', state => state.settings.camera_shake, 0.2)
      await picture('options-changed')
      await slide(player, 'opzione-scossa', state => state.settings.camera_shake, camera_shake)
      await back(player, 'the pause again', isPause(player))
      for (const [entry, title, file] of [['menu-superpoteri', 'superpoteri-titolo', 'powers'], ['menu-comandi', 'comandi-titolo', 'controls']]) {
        await open(player, entry, title)
        await picture(file)
        await back(player, 'the pause again', isPause(player))
      }
      return back(player, 'the forest', isRunning)
    },
  },
  {
    name: 'journey', about: 'a tap on the compass and one on the map send him far away; a thumb stops him', screen: isRunning, word: 'tocco-viaggio',
    async play(player, { picture }) {
      await player.appearAt(player.state.places.start)
      const [width] = player.state.size
      /** Sends him off with a tap, sees him go so many metres without a finger on the glass, and stops him. */
      const go = async (what, metres, tap) => {
        const from = player.state.hero.at
        const isTime = player.nowAndThen({ milliseconds: 3000 })
        await player.until(`the hero on his way after a tap on ${what}`, state => isRunning(state) && flatDistance(state.hero.at, from) > metres, {
          seconds: 40, meanwhile: async state => { if (flatDistance(state.hero?.at ?? from, from) < 1 && isTime(state)) await tap() },
        })
        await picture(what)
        await player.pointAhead(turned([0, 0, 1], (await player.view()) ?? 0))
        await player.run(true)
        await sleep(400)
        await player.run(false)
        // The way over the map leads from vine to vine. Then he hangs there and waits.
        if ((await player.look()).hero.way.startsWith('Vine')) await player.dismount()
        const { at } = (await stand(player)).hero
        await sleep(2000)
        const after = await player.look()
        if (flatDistance(at, after.hero.at) > 1) throw new Error(`the thumb has not stopped him on his way from ${what}`)
        player.note(`${what}: on his way, and the thumb stops him`)
      }
      // In a new game the golden marker shows Mirta, who stands nearby.
      await go('compass', 8, () => player.tap([width / 2, 36 * scaleOf(player.state.size)]))
      await go('map', 20, async () => {
        const state = await open(player, 'KeyM', 'mappa-titolo')
        await player.tap([state.size[0] * 0.6, state.size[1] * 0.3])
      })
      return player.look()
    },
  },
  {
    name: 'home-key', about: 'the home key pauses and saves; whoever comes back finds the same place', screen: isRunning, needsApp: true,
    async play(player, { picture }) {
      const { driver } = player
      const before = await stand(player)
      await driver.home()
      await waitFor('the home screen in front of the game', async () => !await driver.isInFront())
      await sleep(3000)
      if (!await driver.isAlive()) throw new Error('the game does not live in the background')
      // It may still answer there, but it must not draw what nobody sees.
      const frames = [(await driver.state())?.frame, (await sleep(3000), await driver.state())?.frame]
      const drawn = frames.includes(undefined) ? 0 : frames[1] - frames[0]
      if (drawn > 1) throw new Error(`the game goes on drawing behind the home screen: ${drawn} pictures in 3 s`)
      await driver.comeBack()
      await waitFor('the game in front again', () => driver.isInFront())
      const state = await player.until('the pause after coming back', state => isPaused(state) && state.frame > (frames[1] ?? 0) + 3, { seconds: 30 })
      await sleep(SETTLED_MS)
      await picture('home-and-back')
      const metres = flatDistance(before.hero.at, state.hero.at)
      if (metres > 2) throw new Error(`the hero stands ${metres.toFixed(1)} m away from where he was`)
      if (!isNewer(state.saved, before.saved)) throw new Error('the home key has not saved the game')
      return player.choose('pausa-riprendi', 'the game to go on', isRunning)
    },
  },
  {
    name: 'back-key', about: 'the back key opens the pause and closes it, and closes a page', screen: isRunning, needsApp: true,
    async play(player) {
      const press = (what, isTrue) => {
        const isTime = player.nowAndThen({ milliseconds: 2500 })
        return player.until(what, isTrue, { seconds: 30, meanwhile: async state => { if (isTime(state)) await player.driver.pressBack() } })
      }
      await press('the pause', isPause(player))
      await open(player, 'pausa-mappa', 'mappa-titolo')
      await press('the pause instead of the map', isPause(player))
      return press('the game to go on', isRunning)
    },
  },
  usual('save', {
    about: 'a tap on "Salva" in the pause saves the game as it is at this moment',
    async play(player) {
      await player.pressUntil('Escape', 'the pause', isPause(player))
      // The game also saves by itself, perhaps right now and at this place. Nobody may take that for the answer to the tap, so it has to be over.
      const isAnnounced = state => Boolean(player.find(state, 'salvataggio-fatto'))
      let quiet = null
      const { saved: before } = await player.until('the pause without news of a saved game', state => {
        quiet = state.saving === 'Busy' || isAnnounced(state) ? null : quiet ?? state.frame
        return quiet !== null && state.frame >= quiet + SEEN_FRAMES
      })
      const state = await player.choose('pausa-salva', 'a saved game after the tap on "Salva"', (state, isTapped) =>
        isTapped && state.saving === 'Idle' && Boolean(state.saved) && (isNewer(state.saved, before) || isAnnounced(state)))
      // Whoever hangs on a vine begins again where he last stood on firm ground.
      const lost = lostBetween(state.saved, state.hero, state.game).filter(what => state.hero.is_on_ground || !what.startsWith('place'))
      if (lost.length || !state.saved.place) throw new Error(`"Salva" has not saved the game that is played: ${lost.join('; ') || 'no place'}`)
      player.saved = state.saved
      return state
    },
  }),
  usual('continue', { about: 'after the end of the process "Continua" brings back place, level and seeds', hasCurtain: true }),
  {
    name: 'defeat', about: 'whoever is defeated gets up at the altar with a tap', screen: isRunning, hasCurtain: true,
    async play(player, { picture }) {
      await player.driver.send({ hurt: 100_000 })
      await player.until('the defeat', isIn('InGame', 'Fallen'), { seconds: 20 })
      await player.until('its page', state => player.find(state, 'caduta-avanti'), { seconds: 20 })
      await sleep(SETTLED_MS)
      await picture('defeat')
      const state = await player.choose('caduta-avanti', 'the hero on his feet again', isRunning, { seconds: 30 })
      const { altars, start } = state.places
      const metres = Math.min(...[...altars, start].map(place => flatDistance(place, state.hero.at)))
      if (metres > 10) throw new Error(`the nearest altar is ${metres.toFixed(0)} m away from where he got up`)
      return state
    },
  },
]

/** Drags the scale of an option to a value from 0 to 1: a finger goes down in its middle and moves until the value is right. */
async function slide(player, row, valueOf, wanted) {
  if (!player.isInSight(player.find(player.state, row).at)) {
    await player.bringIntoSight(player.find(player.state, row).at)
    await sleep(300)
    await player.look()
  }
  const { state } = player
  // The scales stand below the words that say which pace is chosen.
  const middle = (player.find(state, 'opzione-fluidita') ?? player.find(state, 'opzione-nitidezza')).at[0]
  const y = player.find(state, row).at[1]
  const before = valueOf(state)
  await player.down('slide', [middle, y])
  for (let x = middle, tries = 0; tries < 40; tries++) {
    await sleep(60)
    const value = valueOf(await player.look())
    if (Math.abs(value - wanted) < 0.06) break
    x += Math.sign(wanted - value) * 10
    await player.slide('slide', [x, y])
  }
  await player.lift('slide')
  await sleep(200)
  const value = valueOf(await player.look())
  if (Math.abs(value - wanted) > 0.06) throw new Error(`the scale of ${row} went from ${before} to ${value} and not to ${wanted}`)
  return player.state
}

/** For what the game itself does not know. */
async function waitFor(what, isTrue, seconds = 30) {
  const end = Date.now() + seconds * 1000
  while (!await isTrue()) {
    if (Date.now() > end) throw new Error(`waited ${seconds} s in vain for ${what}`)
    await sleep(300)
  }
}

/** Waits until the hero stands on the ground. */
const stand = player => player.until('the hero to stand', ({ hero }) => hero?.is_on_ground && Math.hypot(...hero.velocity) < 0.2, { seconds: 20 })

/** Where to tap in a talk: on the answer that begins the lesson, or else on "Avanti". Whoever has only one answer may tap anywhere. */
function answerOf(player, state) {
  const [width, height] = state.size
  return ['risposta-salgo', 'risposta-avanti'].map(name => player.find(state, name)?.at).find(Boolean) ?? [width / 2, height * 0.8]
}
