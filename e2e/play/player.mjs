// Somebody who plays: looks at the state, decides, and uses keys and pointer like a person. It waits for what happens in the game and
// never for a time, so it plays on a slow machine as well.
import { setTimeout as sleep } from 'node:timers/promises'
import {
  along, angleOf, brief, failureOf, flatDistance, heading, isHigh, minus, nearestLadder, nearestOnHisLevel, nextVine, plus, times, turnBetween, turned,
  viewAngle,
} from './helpers.mjs'

/** Pause between two looks at the game. The game itself renews its state every three frames. */
const LOOK_EVERY_MS = 60
/** After so many pictures every click has had its effect, and the game has told about it: it does so with every third one. */
export const SEEN_FRAMES = 10
/** So long a hero may stand within reach of a vine before he takes hold of it. */
const GRABS_MS = 3000
/**
 * Nobody leaps to a vine whose place is farther away than this (`reach` in assets/data/hero.ron is 7), however often somebody clicks on it. But he
 * may only have to get around the trunk of his platform first, and that can take many tries.
 */
const LEAP = { metres: 7.5, tries: 12 }
/** The part of the canvas in which nothing of the interface covers the forest. */
const FREE = { left: 0.06, right: 0.94, top: 0.14, bottom: 0.8 }
/** Pages fly in for a moment before everything on them stands where it stays. */
const SETTLED_MS = 700
/** An enemy who is nearer than this and has seen the hero ends his journey (`alone` in assets/data/hero.ron is 20). */
const NEAR_ENEMY = 22
/** So many vines, ladders and ways over the ground may lead from one end of the forest to the other. */
const LEGS = 40
/** How far the camera turns when the right button drags the forest by one pixel (assets/data/camera.ron), in degrees. */
const DEGREES_PER_PIXEL = (0.005 * 180) / Math.PI

export class Player {
  /** `patience` multiplies every limit. */
  constructor(driver, texts, patience = 1) {
    Object.assign(this, { driver, texts, patience, state: null, notes: [], held: new Set() })
    /** Which way the camera turns when the right button drags to the right: 1 or -1. Found out by trying. */
    this.dragSense = 1
  }

  note(text) {
    this.notes.push(text)
  }

  /** The present state, or the last one if there is no new one. A game that cannot go on is an error. */
  async look() {
    const state = await this.driver.state()
    const failure = failureOf(state)
    if (state?.screen || failure !== null) this.state = state
    if (failure !== null) throw new Error(`the game has stopped: ${failure}`)
    return this.state
  }

  /** Looks until `isTrue(state)`, and does `meanwhile(state)` after every look in vain. Returns the state that was waited for. */
  async until(what, isTrue, { seconds = 20, meanwhile = () => {} } = {}) {
    const end = Date.now() + seconds * 1000 * this.patience
    for (;;) {
      const state = await this.look()
      if (state && isTrue(state)) return state
      if (Date.now() > end) throw new Error(`waited ${Math.round(seconds * this.patience)} s in vain for ${what}. Now: ${brief(state)}`)
      if (state) await meanwhile(state)
      await sleep(LOOK_EVERY_MS)
    }
  }

  // Keys and pointer

  async hold(key) {
    if (!this.held.has(key)) {
      this.held.add(key)
      await this.driver.key(key, true)
    }
  }

  async release(key) {
    if (this.held.delete(key)) await this.driver.key(key, false)
  }

  async press(key, milliseconds = 50) {
    await this.hold(key)
    await sleep(milliseconds)
    await this.release(key)
  }

  async pointAt([x, y]) {
    await this.driver.pointer(x, y)
  }

  /** Holds the primary button down, or lets it go. */
  async run(isDown) {
    if (isDown !== this.held.has('pointer')) {
      this.held[isDown ? 'add' : 'delete']('pointer')
      await this.driver.button('left', isDown)
    }
  }

  /** The engine takes a click only if the pointer was there one frame earlier, however long a frame takes on a busy computer. */
  async click(at) {
    await this.run(false)
    await this.pointAt(at)
    await this.frames(2)
    await this.run(true)
    await this.frames(2)
    await this.run(false)
  }

  /** Waits for so many more frames, but not for ever: if the game stands still, whoever waits for its answer finds out. */
  async frames(count, seconds = 1.5) {
    const end = Date.now() + seconds * 1000 * this.patience
    const before = (await this.look())?.frame ?? 0
    do await sleep(20)
    while (((await this.look())?.frame ?? 0) < before + count && Date.now() < end)
  }

  async letGoOfEverything() {
    await this.run(false)
    for (const key of [...this.held]) await this.release(key)
  }

  /** Presses a key again and again until it has an effect: during a transition the game may overlook one, as it would a person's. */
  async pressUntil(key, what, isTrue, { seconds = 20 } = {}) {
    const isTime = this.nowAndThen()
    return this.until(what, isTrue, { seconds, meanwhile: async state => { if (isTime(state)) await this.press(key) } })
  }

  /** Says when to try something again: after a moment, in which the game must have had the frames to answer. */
  nowAndThen({ milliseconds = 1500, frames = 30 } = {}) {
    let last = null
    return ({ frame }) => {
      // After a restart the game counts from 0 again.
      const isWaiting = last && (Date.now() - last.time < milliseconds || (frame >= last.frame && frame < last.frame + frames))
      if (!isWaiting) last = { time: Date.now(), frame }
      return !isWaiting
    }
  }

  // The interface

  label(name) {
    const label = this.texts[name]
    if (!label) throw new Error(`the game has no text ${name}`)
    return label
  }

  find(state, name) {
    const label = this.label(name)
    return state.texts.find(({ text }) => text === label) ?? null
  }

  /**
   * Clicks on a button until it has an effect. `isTrue(state, isClicked)`: what the game may also do by itself counts only after the click.
   */
  async choose(name, what, isTrue, { seconds = 20 } = {}) {
    const isTime = this.nowAndThen()
    let isClicked = false
    return this.until(what, state => isTrue(state, isClicked), {
      seconds,
      meanwhile: async state => {
        const button = this.find(state, name)
        if (!button || !isTime(state)) return
        await this.click(button.at)
        isClicked = true
      },
    })
  }

  /** Opens a page with its key, or with an entry of the page that is shown, and waits until it stands still. */
  async openPage(how, title) {
    // The entry of a page may be called like the page itself.
    const isOpen = state => state.phase === 'Paused' && Boolean(this.find(state, title)) && !this.find(state, 'pausa-salva')
    if (this.texts[how]) await this.choose(how, `the page ${title}`, isOpen)
    else await this.pressUntil(how, `the page ${title}`, isOpen)
    await sleep(SETTLED_MS)
    return this.look()
  }

  /** Back to the forest, one page after the other. */
  async closePages(limit) {
    return this.pressUntil('Escape', 'the forest', state => state.phase === 'Running', limit)
  }

  // The village

  /** Goes to somebody with clicks on her, and asks her with Enter to talk. */
  async meet(who) {
    const isWithHer = state => state.action?.toLowerCase() === `talk(${who})`
    const [isTime, isEnter] = [this.nowAndThen({ milliseconds: 3500 }), this.nowAndThen({ milliseconds: 900, frames: 10 })]
    return this.until(`${who} to speak`, state => state.phase === 'Talking', {
      seconds: 60,
      meanwhile: async state => {
        if (isWithHer(state)) {
          if (isEnter(state)) await this.press('Enter')
          return
        }
        if (state.hero.way.startsWith('Vine')) return this.dismount()
        if (!isTime(state)) return
        const person = state.people.find(({ id }) => id.toLowerCase() === who)
        if (!person) throw new Error(`${who} is not in the village, only ${state.people.map(({ id }) => id).join(', ') || 'nobody'}`)
        const at = await this.turnTo(plus(person.at, [0, 1.1, 0]))
        if (at) await this.click(at)
        // Something of the interface covers her, or she stands behind the camera. On the way that changes; whoever does not get there tries again.
        else await this.runTo(person.at, { near: 3, seconds: 8, isEnough: isWithHer }).catch(() => {})
      },
    })
  }

  /** Listens until the talk is over. Wherever one of these answers can be chosen it is, otherwise Enter goes on. */
  async hear(answers = []) {
    const isTime = this.nowAndThen({ milliseconds: 800, frames: 12 })
    return this.until('the end of the talk', state => state.phase !== 'Talking', {
      seconds: 60,
      meanwhile: async state => {
        if (!isTime(state)) return
        const answer = answers.map(name => this.find(state, name)).find(Boolean)
        if (answer) await this.click(answer.at)
        else await this.press('Enter')
      },
    })
  }

  // The forest

  /** Where points of the forest are on the canvas; null for those that are out of the picture or behind the interface. */
  async placesOf(points) {
    const answers = await this.driver.send(...points.map(point => ({ project: point })))
    const [width, height] = this.state.size
    return answers.map(({ at }) => {
      if (!at) return null
      const [x, y] = [at[0] / width, at[1] / height]
      return x > FREE.left && x < FREE.right && y > FREE.top && y < FREE.bottom ? at : null
    })
  }

  /** Points at the ground ahead in a direction, or as near to that direction as the picture allows. */
  async pointAhead(direction, distance = 7) {
    const angles = [0, 12, -12, 25, -25, 40, -40, 60, -60, 80, -80, 100, -100, 125, -125, 150, -150, 180]
    const feet = this.state.hero.at
    const places = await this.placesOf(angles.map(angle => plus(feet, times(turned(direction, angle), distance))))
    const found = places.findIndex(Boolean)
    if (found >= 0) await this.pointAt(places[found])
    return found >= 0 ? angles[found] : null
  }

  /** The direction in which the camera looks, as an angle like `angleOf`. */
  async view() {
    const angles = Array.from({ length: 24 }, (_, i) => i * 15)
    const feet = this.state.hero.at
    const points = angles.map(angle => plus(feet, plus(times(turned([0, 0, 1], angle), 12), [0, 1.5, 0])))
    const answers = await this.driver.send(...points.map(point => ({ project: point })))
    return viewAngle(answers.map(({ at }, i) => ({ angle: angles[i], x: at ? at[0] / this.state.size[0] : null })))
  }

  /** Drags with the right button by some pixels, without a click, which would be a dodge. */
  async drag(pixels) {
    const [width, height] = this.state.size
    const start = [width * 0.5 - pixels / 2, height * 0.35]
    await this.pointAt(start)
    await this.driver.button('right', true)
    for (let step = 1; step <= 8; step++) await this.pointAt([start[0] + (pixels * step) / 8, start[1]])
    await sleep(LOOK_EVERY_MS)
    await this.driver.button('right', false)
    await sleep(120)
    await this.look()
  }

  /** Turns the camera until a point lies before the hero, and returns its place on the canvas, or null if something covers it there. */
  async turnTo(point) {
    for (let tries = 0; tries < 6; tries++) {
      const wanted = angleOf(heading(this.state.hero.at, point))
      const before = await this.view()
      if (before === null) break
      const turn = turnBetween(before, wanted)
      if (Math.abs(turn) < 10) break
      const pixels = Math.max(-420, Math.min(420, (turn / DEGREES_PER_PIXEL) * this.dragSense))
      await this.drag(pixels)
      const after = await this.view()
      if (after !== null && Math.abs(turnBetween(after, wanted)) > Math.abs(turn) + 5) this.dragSense *= -1
    }
    return (await this.placesOf([point]))[0]
  }

  /**
   * Runs with the button held down until the hero is near a place on the map. If something stands in the way, it passes beside it. If a vine
   * takes him along, he lets go of it at the end of its swing. `isEnough` ends the run earlier.
   */
  async runTo(goal, { near = 1.5, seconds = 60, isEnough = () => false } = {}) {
    let stand = { at: this.state.hero.at, since: Date.now(), detours: 0 }
    let detour = { angle: 50, until: 0 }
    const state = await this.until(`the hero to reach ${goal.map(value => Math.round(value))}`,
      state => !state.hero || flatDistance(state.hero.at, goal) < near || isEnough(state), {
        seconds,
        meanwhile: async ({ hero }) => {
          if (hero.way.startsWith('Vine')) {
            await this.run(false)
            return this.dismount()
          }
          const now = Date.now()
          if (flatDistance(hero.at, stand.at) > 0.5) stand = { at: hero.at, since: now, detours: 0 }
          else if (now - stand.since > 700 * this.patience) {
            detour = { angle: detour.angle > 0 ? -detour.angle - 10 : -detour.angle + 10, until: now + 1000 }
            stand = { at: hero.at, since: now, detours: stand.detours + 1 }
            // Held down, the button leads to the rim of a platform and no farther. A new click gets him down, or onto a vine.
            await this.run(false)
          }
          const direction = turned(heading(hero.at, goal), now < detour.until ? detour.angle : 0)
          await this.pointAhead(direction, Math.min(7, Math.max(1, flatDistance(hero.at, goal))))
          await this.run(true)
        },
      })
    await this.run(false)
    return state
  }

  /**
   * Gets onto a vine with clicks on it. If a trunk hides it, the hero first steps beside the trunk, to one side and then to the other;
   * after a swing the trunk of the new platform always does.
   *
   * That a click has had no effect is a question of pictures and not only of time: a slow game says for a second or two that the hero still
   * stands where he was, and a second click beside a ladder sends him away from it. So nobody clicks beside a vine that Enter offers: he is
   * about to take hold of it, or Enter does it.
   *
   * Some vines nobody reaches from this platform: the hero runs to the rim for them and stands there. Returns whether it was another one.
   */
  async getOnto(vine, isThere, what, { isHidden = false } = {}) {
    const isOffered = ({ action }) => action === `Grab(${vine.index})`
    let tries = isHidden ? 1 : 0
    /** Where he was when he was seen on his way or got an order, and how long that counts */
    let last = { at: this.state.hero.at, time: 0, frame: -Infinity, wait: 0 }
    let isSent = false
    const isTooFar = ({ hero }) => tries >= LEAP.tries && !vine.is_ladder && hero.is_on_ground && flatDistance(vine.anchor, hero.at) > LEAP.metres
    const state = await this.until(what, state => isThere(state) || isTooFar(state), {
      // Long enough for several tries at two pictures a second
      seconds: 90,
      meanwhile: async ({ hero, frame, ...state }) => {
        const now = Date.now()
        if (flatDistance(hero.at, last.at) > 0.3) last = { at: hero.at, time: now, frame, wait: 400 }
        const isWaiting = now < last.time + last.wait || frame < last.frame + SEEN_FRAMES
        if (isWaiting || !hero.is_on_ground) return
        const step = tries % 4
        const isAside = step % 2 === 1
        if (isOffered(state) && (isSent || isAside)) {
          if (isSent && now < last.time + GRABS_MS * this.patience) return
          this.note(`Enter led him onto vine ${vine.index}`)
          await this.press('Enter')
        } else {
          tries++
          const target = isAside
            ? plus(hero.at, times(turned(heading(hero.at, vine.anchor), step === 1 ? 55 : -55), 2.4))
            : plus(vine.tip, [0, 1, 0])
          const at = isAside ? (await this.placesOf([target]))[0] : await this.turnTo(target)
          if (at) await this.click(at)
          isSent = Boolean(at) && !isAside
        }
        last = { at: this.state.hero.at, time: Date.now(), frame: this.state.frame, wait: 900 * this.patience }
      },
    })
    return isThere(state)
  }

  /** Up a ladder to its platform. If something has brought him down again he begins once more. */
  async climb(ladder) {
    const isStopped = ({ phase }) => phase !== 'Running'
    const isOn = ({ hero }) => hero.way.startsWith(`Climb(${ladder.index}`)
    const isUp = ({ hero }) => hero.is_on_ground && hero.at[1] > (ladder.tip[1] + ladder.anchor[1]) / 2
    for (let tries = 1; ; tries++) {
      await this.getOnto(ladder, state => isStopped(state) || isOn(state) || isUp(state), 'the hero on the ladder')
      const state = await this.until('the hero on the platform', state => isStopped(state) || (state.hero.is_on_ground && !isOn(state)), { seconds: 25 })
      // Whoever has sent him up looks after him if he has been defeated.
      if (isStopped(state) || isUp(state)) return state
      if (tries === 3) throw new Error(`the hero came down ladder ${ladder.index} ${tries} times. Now: ${brief(state)}`)
      this.note(`came down ladder ${ladder.index} and begins once more`)
    }
  }

  /**
   * From one platform to the next: onto the vine, and off it at the far end. Ends on the ground if somebody pushes the hero down. Null if the
   * vine hangs too far away from this platform.
   */
  async swing(vine, options) {
    const from = this.state.hero.at
    const isOn = ({ hero }) => hero.way === `Vine(${vine.index})`
    const isFallen = ({ hero, phase }) => phase !== 'Running' || (hero.is_on_ground && hero.at[1] < vine.tip[1] - 6)
    if (!await this.getOnto(vine, state => isOn(state) || isFallen(state), `the hero on vine ${vine.index}`, options)) {
      this.note(`vine ${vine.index} hangs too far away`)
      return null
    }
    return isOn(this.state) ? this.dismount(heading(from, vine.anchor)) : this.state
  }

  /**
   * From platform to platform over so many vines, without the ground in between. Whoever gets down to the ground, perhaps because a ladder hung
   * before the vine he meant, climbs up again and begins to count anew.
   */
  async swings(count) {
    for (let tries = 1; ; tries++) {
      const used = await this.swingsInARow(count)
      if (used.length === count) {
        this.note(`vines ${used.join(', ')} without touching the ground`)
        return this.state
      }
      if (tries === 3) throw new Error(`the hero came down to the ground ${tries} times, now after ${used.length} vines (${used.join(', ')})`)
      this.note(`came down to the ground after ${used.length} vines and begins once more`)
      await this.climb(nearestLadder(this.state))
    }
  }

  /** So many vines, or those before the one that led to the ground. */
  async swingsInARow(count) {
    const level = this.state.hero.at[1]
    const [used, tooFar] = [[], []]
    while (used.length < count) {
      const { hero, vines, places } = this.state
      // Towards the highest seed, the one on the platforms, so that the way goes on.
      const goal = places.seeds.toSorted((a, b) => b[1] - a[1])[0]
      const vine = nextVine(vines, hero.at, goal, new Set([...used, ...tooFar]))
      if (!vine) throw new Error(`no further vine near ${hero.at.map(value => value.toFixed(1))} after ${used.length} vines`)
      const landed = await this.swing(vine, { isHidden: used.length > 0 })
      if (!landed) {
        tooFar.push(vine.index)
        continue
      }
      if (landed.hero.at[1] < level - 5) break
      used.push(vine.index)
    }
    return used
  }

  /**
   * Lets go of a vine at the end of its swing, where the next platform is. Without a direction, at either end. A flight may lead to
   * another vine, which the hero catches by himself on the easiest level: then he gets off that one too.
   */
  async dismount(direction = null) {
    const { way } = this.state.hero
    const isTime = this.nowAndThen({ milliseconds: 400, frames: 6 })
    return this.until('the hero on his feet', ({ hero, phase }) => phase !== 'Running' || hero.is_on_ground, {
      seconds: 35,
      meanwhile: async state => {
        const { hero, vines } = state
        const vine = vines.find(({ index }) => hero.way === `Vine(${index})`)
        if (!vine) return
        const ahead = direction && hero.way === way ? direction : heading(vine.anchor, vine.tip)
        const isAtTheEnd = along(minus(vine.tip, vine.anchor), ahead) > 3 && along(hero.velocity, ahead) > 2
        if (isAtTheEnd && isTime(state)) await this.press('Enter')
        else await this.pointAhead(ahead, 9)
      },
    })
  }

  /** On a platform, where the ground is far below. */
  isHigh(state = this.state) {
    return isHigh(state)
  }

  /**
   * To a place, however far away it is: on the platforms from vine to vine as long as they lead nearer, otherwise over the ground, and up
   * the ladder if the place is on a platform. Whoever is defeated on the way goes on from the altar.
   */
  async travel(goal, { near = 1.5, isEnough = () => false } = {}) {
    const used = new Set()
    for (let legs = 0; legs < LEGS; legs++) {
      if (this.state.phase === 'Fallen') await this.getUp()
      if (this.state.hero.way.startsWith('Vine')) await this.dismount()
      const { hero, vines } = this.state
      const [distance, isAbove] = [flatDistance(hero.at, goal), goal[1] > hero.at[1] + 4]
      if ((distance < near && !isAbove) || isEnough(this.state)) return this.state
      const isUp = this.isHigh() && hero.is_on_ground
      let vine = isUp ? nextVine(vines, hero.at, goal, used) : null
      if (isUp && !vine) {
        // He may have come back with a vine instead of getting off it: then once more.
        used.clear()
        vine = nextVine(vines, hero.at, goal, used)
      }
      const ladder = isAbove && vines.find(({ is_ladder, anchor }) => is_ladder && flatDistance(anchor, goal) < 6)
      if (vine && distance > 5 && flatDistance(vine.anchor, goal) < distance) {
        used.add(vine.index)
        await this.swing(vine, { isHidden: true })
      } else if (ladder && distance < 14) {
        await this.climb(ladder)
      } else {
        await this.runTo(goal, {
          near: isAbove ? 10 : near, seconds: 90, isEnough: state => state.phase !== 'Running' || isEnough(state),
        })
      }
    }
    throw new Error(`no way to ${goal.map(value => Math.round(value))}. Now: ${brief(this.state)}`)
  }

  /**
   * A long way that he goes by himself. `setOut` sends him, with a key or with a click on a page. Whoever attacks him ends the journey: then he
   * fights and sets out again, and after a defeat as well. If the game says three times that no way begins, that is a defect of the game: a
   * player would not get on either.
   */
  async journey(what, setOut, isThere, { seconds = 300 } = {}) {
    const isTime = this.nowAndThen({ milliseconds: 2500 })
    const isAttacked = state => nearestOnHisLevel(state)?.distance < NEAR_ENEMY
    let refused = 0
    return this.until(what, state => Boolean(state.hero) && isThere(state), {
      seconds,
      meanwhile: async state => {
        if (typeof state.journey === 'number') return
        if (state.phase === 'Fallen') return this.getUp()
        // Where the journey has ended he may still hang on a vine.
        if (state.phase === 'Running' && state.hero.way.startsWith('Vine')) return this.dismount()
        if (state.phase === 'Running' && isAttacked(state)) {
          return this.fight(state => isThere(state) || (state.phase === 'Running' && !state.hero.way.startsWith('Vine') && !isAttacked(state)))
        }
        if (!isTime(state)) return
        if (state.phase === 'Running' && this.find(state, 'viaggio-fermo') && ++refused === 3) {
          throw new Error(`no way begins at ${state.hero.at.map(value => value.toFixed(1)).join(' ')}. Now: ${brief(state)}`)
        }
        await setOut(state)
      },
    })
  }

  /**
   * Down from a platform, more or less towards a place: for an enemy the hero leaps off none, but he does for a click on the ground. The first
   * clicks may still hit the platform before him and bring him nearer to its rim, so they all go in one direction. If a trunk stands there, the
   * next ones go in another.
   */
  async leapDown(towards, isEnough = () => false) {
    const [FAR, CLICKS, SIDES] = [30, 6, [0, 90, -90, 180]]
    const isTime = this.nowAndThen({ milliseconds: 1200, frames: 40 })
    const ahead = heading(this.state.hero.at, towards)
    let tries = 0
    return this.until('the hero on the ground', state => state.phase !== 'Running' || !this.isHigh(state) || isEnough(state), {
      seconds: 60,
      meanwhile: async state => {
        if (state.hero.way.startsWith('Vine')) return this.dismount()
        if (!isTime(state)) return
        const { at, height } = state.hero
        const [x, , z] = plus(at, times(turned(ahead, SIDES[Math.floor(tries++ / CLICKS) % SIDES.length]), FAR))
        const point = await this.turnTo([x, at[1] - height, z])
        if (point) await this.click(point)
      },
    })
  }

  /** After a defeat: from the last altar. */
  async getUp() {
    this.note('fell in the fight')
    return this.choose('caduta-avanti', 'the hero on his feet again', state => state.phase === 'Running', { seconds: 30 })
  }

  /** Strikes with Enter, with both powers when they are ready, and steps aside when a blow comes. */
  async fight(isOver, { seconds = 90 } = {}) {
    let next = 0
    let power = 0
    let near = Date.now()
    const state = await this.until('the end of the fight', isOver, {
      seconds,
      meanwhile: async state => {
        if (state.phase === 'Fallen') return this.getUp()
        const { hero, enemies } = state
        // Enter took hold of a vine that came along.
        if (hero?.way.startsWith('Vine')) return this.dismount()
        const enemy = enemies.find(({ life }) => life[0] > 0)
        if (!enemy || !hero) return this.run(false)
        // From a platform nobody runs after somebody who flies. But guards on the ground may never notice him up there, so he leaps down to them.
        if (enemy.distance < 12) near = Date.now()
        const isWaiting = this.isHigh(state) && Date.now() < near + 10_000
        const isClose = enemy.distance < 3 || isWaiting
        if (this.isHigh(state) && !isWaiting) return this.leapDown(enemy.at, isOver)
        const pointed = await this.placesOf([plus(enemy.at, [0, 0.8, 0])])
        if (pointed[0]) await this.pointAt(pointed[0])
        else await this.pointAhead(heading(hero.at, enemy.at), Math.min(6, Math.max(1, enemy.distance)))
        await this.run(!isClose)
        if (Date.now() < next) return
        next = Date.now() + 300
        if (enemy.distance < 3.5 && !this.isHigh(state) && enemy.deed.startsWith('Windup')) return this.press('Space')
        const ready = [0, 1].find(index => hero.recharge[index] <= 0 && hero.energy[0] > 30)
        if (enemy.distance < 8 && ready !== undefined && Date.now() > power) {
          power = Date.now() + 3000
          return this.press(['Tab', 'ShiftLeft'][ready])
        }
        if (state.action === 'Attack' && enemy.distance < 14) await this.press('Enter')
      },
    })
    await this.letGoOfEverything()
    return state
  }

  /** Goes to a seed and takes it, and fights whoever comes in between. */
  async takeSeed(seed) {
    const place = this.state.places.seeds[seed]
    const isTaken = state => Boolean(state.game.seeds_found & (1 << seed))
    const isAttacked = state => nearestOnHisLevel(state)?.distance < 9
    const isOffered = state => state.action === `TakeSeed(${seed})`
    return this.until(`seed ${seed} in the hand`, isTaken, {
      // The fight before it may have ended 170 m away.
      seconds: 150,
      meanwhile: async state => {
        if (isOffered(state)) return this.press('Enter')
        if (state.phase === 'Running' && isAttacked(state)) {
          return this.fight(state => isTaken(state) || (!state.hero.way.startsWith('Vine') && !isAttacked(state)))
        }
        await this.travel(place, { near: 1.2, isEnough: state => isOffered(state) || isAttacked(state) })
      },
    })
  }

  /** The test hooks put the hero on the ground at a place on the map, whose height nobody knows here. */
  async land([x, , z]) {
    const isThere = ({ hero, phase }) => phase === 'Running' && hero.is_on_ground && flatDistance(hero.at, [x, 0, z]) < 6
    // Above the ground everywhere in the forest, and below the platforms. The second leap is a short one, so that nobody is hurt by it.
    await this.driver.send({ teleport: [x, 14, z] })
    const { hero } = await this.until('the ground below him', ({ hero }) => hero.height < 1 && flatDistance(hero.at, [x, 0, z]) < 8, { seconds: 15 })
    await this.driver.send({ teleport: [x, hero.at[1] + 0.5, z] })
    return this.until('the hero on the ground', isThere, { seconds: 15 })
  }

  /** The test hooks bring the hero near a place, because the way there would take minutes. Only for the way to the ending. */
  async appearAt([x, y, z]) {
    this.note(`brought to ${x.toFixed(0)} ${z.toFixed(0)} by the test hooks`)
    const [answer] = await this.driver.send({ teleport: [x + 6, y + 0.5, z + 6] })
    if (!answer.ok) throw new Error(`teleport failed: ${answer.error}`)
    return this.until('the hero on the ground', state => state.hero.is_on_ground && flatDistance(state.hero.at, [x, y, z]) < 20)
  }
}
