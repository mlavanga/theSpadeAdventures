// A step of the trial must not say "ok" if nothing has happened, nor fail if the game is right: once "save", "map" and "sheet" did. Each of them
// plays here with a game that does what it should, and with one that does not. No browser and no phone takes part.
//   node --test e2e/touch/review.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { Fingers, SCREENS, padsOf } from '../play/touch.mjs'
import { TRIAL } from './steps.mjs'

const TEXTS = {
  'mappa-titolo': 'La mappa', 'scheda-titolo': 'Il tuo eroe', 'pausa-titolo': 'Pausa', 'pausa-salva': 'Salva', 'pausa-riprendi': 'Riprendi',
  'aiuto-riprendi': 'Riprendi', 'aiuto-indietro': 'Indietro', 'aiuto-salta': 'Salta',
}
const HERE = [218, 2.1, 31.3]
const isNear = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]) < 30

/**
 * A game on the screen of a phone. `follows(fingers)` says whether a page follows so many fingers, `saved` is what it has saved before. If it `isSlow`
 * it draws three pictures between two looks, and only with every other look it has read what the fingers did. `firm`: the last place where the hero
 * stood, which is what it saves; `hero`: what else is different with him. `itself`: how many looks after the pause has opened it saves by itself.
 * `isBroken`: "Salva" does nothing.
 */
class Game {
  constructor({ title = '', names = [], follows = () => true, saved = null, isSlow = false, firm = HERE, hero = {}, itself = Infinity, isBroken = false } = {}) {
    Object.assign(this, { title, names, follows, saved, isSlow, firm, hero, itself, isBroken, size: SCREENS.phone.size, frame: 0, page: null, taps: 0, fingers: new Map(), unread: [] })
  }

  async state() {
    this.frame += this.isSlow ? 3 : 30
    if (this.frame % 2 === 0) for (const touch of this.unread.splice(0)) this.read(...touch)
    if (this.page === 'pause' && this.itself-- === 0) this.save()
    const word = (text, at) => ({ text, at: [...at], size: [90, 20] })
    const page = [word(this.title, [250, 37]), ...this.names.map(({ text, at }) => word(text, at))]
    const pause = [word('Pausa', [247, 59]), word('Riprendi', [102, 136]), word('Salva', [294, 136])]
    return {
      screen: 'InGame', phase: this.page ? 'Paused' : 'Running', frame: this.frame, size: this.size, vines: [], enemies: [],
      texts: { page, pause }[this.page] ?? [], saving: 'Idle', saved: this.saved, game: { sap: 0, level: 2, seeds_found: 0 },
      hero: { at: HERE, way: 'Free', deed: 'None', weapon: 0, is_on_ground: true, height: 0, recharge: [0, 0], life: [100, 100], ...this.hero },
    }
  }

  async send() { return [] }

  save() {
    this.saved = { level: 2, seeds_found: 0, place: this.firm, seconds_played: 162 }
  }

  async touch(...touch) {
    if (this.isSlow) this.unread.push(touch)
    else this.read(...touch)
  }

  read(id, phase, x, y) {
    if (phase === 'end') return this.fingers.delete(id)
    if (phase === 'start') {
      const { KeyM, KeyC, Escape } = padsOf(this.size)
      if (!this.page) this.page = [KeyM, KeyC].some(({ at }) => isNear([x, y], at)) ? 'page' : isNear([x, y], Escape.at) ? 'pause' : null
      else if (this.page === 'page' && isNear([x, y], [70, 37])) this.page = null
      else if (this.page === 'pause' && isNear([x, y], [294, 136])) {
        this.taps++
        if (!this.isBroken) this.save()
      }
    } else if (this.follows(this.fingers.size)) {
      // One finger moves the page, two enlarge it around the other one.
      const [fromX, fromY] = this.fingers.get(id)
      const other = [...this.fingers].find(([key]) => key !== id)?.[1]
      const grows = other ? Math.hypot(x - other[0], y - other[1]) / Math.hypot(fromX - other[0], fromY - other[1]) : 1
      for (const name of this.names) {
        name.at = other ? name.at.map((value, axis) => other[axis] + (value - other[axis]) * grows) : [name.at[0] + x - fromX, name.at[1] + y - fromY]
      }
    }
    this.fingers.set(id, [x, y])
  }
}

async function play(name, game, patience = 1) {
  const player = new Fingers(game, TEXTS, patience)
  await player.look()
  await TRIAL.find(step => step.name === name).play(player, { picture: async () => {} })
  return player
}

test('save: the step passes if "Salva" saves', async () => {
  const game = new Game()
  await play('save', game)
  assert.equal(game.taps, 1)
})

// In all three runs in the emulator "save" passed within 0.5 to 1.6 s without a tap on "Salva": the home key had saved at the same place before.
test('save: "Salva" is tapped, also if the game has saved by itself at this place before', async () => {
  const game = new Game({ saved: { level: 2, seeds_found: 0, place: HERE, seconds_played: 130 } })
  await play('save', game)
  assert.equal(game.taps, 1, 'the step has passed, but nobody has tapped on "Salva"')
})

// In Chrome at the size of the phone it waited 10 s for a saved game that nobody had asked for.
test('save: "Salva" is tapped, also if the game has saved by itself elsewhere before', async () => {
  const game = new Game({ saved: { level: 2, seeds_found: 0, place: [223.4, 2.5, 40.9], seconds_played: 130 } })
  await play('save', game)
  assert.equal(game.taps, 1)
})

test('save: what the game saves by itself when the pause opens is no answer to the tap', async () => {
  const before = { level: 2, seeds_found: 0, place: HERE, seconds_played: 130 }
  for (const itself of [0, 1, 2]) {
    const game = new Game({ saved: before, itself, isSlow: true, isBroken: true })
    await assert.rejects(play('save', game, 0.1), /Salva/, `it saves by itself at look ${itself}`)
    assert.ok(game.taps > 0)
  }
})

test('save: the place has to be right too, but whoever hangs on a vine begins again where he last stood', async () => {
  const firm = [223.4, 2.5, 40.9]
  await assert.rejects(play('save', new Game({ firm })), /place/)
  await play('save', new Game({ firm, hero: { way: 'Vine(3)', is_on_ground: false } }))
})

const map = (follows, isSlow) =>
  new Game({ title: 'La mappa', names: [{ text: 'Il Villaggio', at: [500, 200] }, { text: 'Il Cantiere', at: [600, 150] }], follows, isSlow })

test('map: the step passes if one finger moves it and two enlarge it', () => play('map', map(() => true)))

test('map: the step notices that two fingers do nothing', () => assert.rejects(play('map', map(fingers => fingers === 1))))

test('map: the step notices that one finger does nothing', () => assert.rejects(play('map', map(fingers => fingers === 2))))

/** The page of the hero, which goes on below the edge of the screen. */
const sheet = (follows, isSlow) => new Game({
  title: 'Il tuo eroe', follows, isSlow,
  names: [['Le sue armi', 250], ['Lame Gemelle', 380], ['I suoi superpoteri', 470], ['Balzo del Giaguaro', 560]].map(([text, y]) => ({ text, at: [300, y] })),
})

test('sheet: the step passes if the page follows the finger', () => play('sheet', sheet(() => true)))

test('sheet: the step notices that a page which goes on below the edge does not follow the finger', () => assert.rejects(play('sheet', sheet(() => false))))

// On the virtual phone, with two pictures a second, the step looked half a second after the fingers and saw the map as it had been before.
test('map and sheet: a slow game gets the pictures that it needs to follow', async () => {
  await play('map', map(() => true, true))
  await play('sheet', sheet(() => true, true))
  await assert.rejects(play('map', map(fingers => fingers === 1, true)), /two fingers/)
  await assert.rejects(play('sheet', sheet(() => false, true)), /does not follow the finger/)
})
