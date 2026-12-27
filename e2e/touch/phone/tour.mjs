// One hour with a phone: what the steps share. It keeps the clock, starts and ends the game, counts pictures and writes down what it finds.
import { createWriteStream, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { flatDistance, isOfOneColour, plus } from '../../play/helpers.mjs'
import { ACTIVITY, APP } from './adb.mjs'
import { Game } from './game.mjs'
import { GameOver, Hand } from './hand.mjs'
import { Keeper, wayBack } from './keeper.mjs'
import { MOVERS } from './movers.mjs'
import {
  batteryOf, chipOf, complaintsOf, exitsOf, heatOf, lineOf, memoryOf, propertiesOf, ratesOf, rowOf, screenOf, shownOf,
} from './reads.mjs'
import { paceOf, reportOf, restOf } from './report.mjs'
import { isIn, isRunning } from './steps.mjs'

/** Lines of other programs that say something about the game. */
const ABOUT_US = /thespade/i
/** A picture is taken so often at most, until it shows the game. The curtain of the game stays shut for up to three seconds (crates/ui/src/curtain.rs). */
const PICTURE_TRIES = 9
/** Not when it is black, and not when it stands upright: then the phone still shows what was there before. */
const showsTheGame = png => png !== null && !isOfOneColour(png) && png.readUInt32BE(16) > png.readUInt32BE(20)
/** Drivers say the same thing for every picture: after so many times it is not written down any more. */
const OFTEN = 40

export class Tour {
  /** `tempo` shortens every pause; only tests are in a hurry. */
  constructor({ phone, folder, texts, rows, minutes, mover, hero, patience = 1, say = () => {}, tempo = 1 }) {
    Object.assign(this, { phone, folder, texts, rows, minutes, hero, patience, say, tempo, activity: ACTIVITY })
    this.began = Date.now()
    this.game = new Game(phone)
    this.hand = new Hand(phone, this.game, texts, { patience, tempo })
    this.keeper = new Keeper(phone)
    this.mover = new (typeof mover === 'string' ? MOVERS[mover] : mover)(this.hand)
    this.found = {
      started: new Date().toLocaleString('sv-SE'), seconds: 0, device: {}, app: {}, starts: [], paces: [], memory: [], heat: [], rest: null,
      proven: [], failed: [], ends: [], complaints: [], pictures: [], steps: [], after: [],
    }
    this.pids = new Set()
    this.lines = []
    this.series = []
    this.step = null
    /** A process that this script has ended itself is no crash. */
    this.isEnding = false
    /** The game does not start, or must not go on: nothing else can be tried. */
    this.isHopeless = false
    /** What the script changes on the phone, and what it was before. */
    this.settings = []
    this.isInstalled = false
    /** Whether the installation ended without a word from Android, so that nobody knows which app is there. */
    this.isUnclear = false
    /** From then on the saved game in the app is one of this script. */
    this.hasPlayed = false
    /** Whether the game has found a saved one before. If not, there were options at most. */
    this.hadGame = false
    this.stopping = new AbortController()
  }

  get isStopped() {
    return this.stopping.signal.aborted
  }

  get seconds() {
    return (Date.now() - this.began) / 1000
  }

  /** Seconds that are left for steps. */
  get left() {
    return this.minutes * 60 - this.seconds
  }

  pause(milliseconds) {
    return sleep(milliseconds * this.tempo, undefined, { signal: this.stopping.signal })
  }

  proves(text) {
    if (!this.found.proven.includes(text)) this.found.proven.push(text)
  }

  // The log

  listen() {
    const file = createWriteStream(join(this.folder, 'log.txt'))
    const times = new Map()
    this.log = this.phone.follow(text => {
      const line = lineOf(text)
      if (!line) return
      const born = /Start proc (\d+):thespade\.adventures/.exec(line.text)
      if (born) this.pids.add(Number(born[1]))
      const isOwn = this.pids.has(line.pid)
      // The rest of what the phone tells is nobody's business.
      if (!isOwn && !(ABOUT_US.test(line.text) && !/reported as REPLACED|AconfigFlags/.test(text))) return
      const kind = `${line.tag} ${line.text.replace(/0x[0-9a-f]+|\d+/gi, '#').slice(0, 60)}`
      const often = (times.get(kind) ?? 0) + 1
      times.set(kind, often)
      if (often <= OFTEN) file.write(`${line.time} ${line.pid} ${line.level} ${line.tag}: ${line.text}\n`)
      if (often === OFTEN) file.write(`${line.time} (more of these are left out)\n`)
      if (isOwn || /died|kill|crash|ANR/i.test(line.text)) this.lines.push(line)
    })
    this.log.file = file
  }

  // The beginning and the end

  /**
   * Everything from the first installation to the report, which it returns. `copy`: a folder with a saved game, which goes to the phone instead of all
   * steps. `isChosen`: somebody has named the steps, so none of them is an extra.
   */
  async run({ app, player = null, steps, copy = null, isChosen = false }) {
    const { phone } = this
    try {
      await this.prepare(app)
      if (copy && !this.isStopped) await this.keeper.bring(copy)
      for (const step of copy ? [] : steps) {
        if (this.isHopeless || this.isStopped) break
        if (!isChosen && step.isExtra && this.left < step.seconds * 1.5) continue
        if (this.left < step.seconds * (phone.isEmulator ? 0.5 : 0.8)) {
          this.leaveOut(step)
          continue
        }
        await phone.unlock(5)
        await this.play(step)
      }
      if (!copy && !this.isHopeless && !this.isStopped) await this.finish()
    } catch (error) {
      if (!this.isStopped) this.fail(this.step ?? 'beginning', error.message)
    }
    await this.giveBack(player)
    await this.close()
    return this.write()
  }

  /** Ends `run` before its time: whatever goes on finds the game gone, nothing new begins, and everything is put back. */
  stop() {
    this.isEnding = true
    this.stopping.abort()
    this.phone.giveUp()
    this.game.close()
  }

  /** Changes a setting of the phone for as long as the script runs. */
  async set(table, name, value) {
    const before = await this.phone.shell(`settings get ${table} ${name}`)
    if (before === value) return
    this.settings.push({ table, name, before })
    await this.phone.shell(`settings put ${table} ${name} ${value}`)
  }

  async prepare(app) {
    const { phone, found } = this
    found.isShared = phone.isEmulator
    this.listen()
    // At the cable the screen stays on, and Android does not explain in front of the game how to leave the full screen.
    await this.set('global', 'stay_on_while_plugged_in', '15')
    await this.set('secure', 'immersive_mode_confirmations', 'confirmed')
    await this.describe()
    found.app['app for tests'] = `${app}, ${new Date(statSync(app).mtimeMs).toLocaleString('sv-SE')}`
    await this.measureHeat('at the beginning')
    this.say(`[${this.clock()}] ${found.device.name}; installing ${app}`)
    await phone.install(app).catch(error => {
      this.isUnclear = error.fault === 'install'
      throw error
    })
    this.isInstalled = true
    await this.keepGame()
  }

  /** After the last step: the options as a new player finds them, the hero at the beginning of the forest, and the last numbers. */
  async finish() {
    this.hand.end = Date.now() + 60_000 * Math.min(2, this.patience)
    try {
      await this.asNew()
      const { places } = this.hand.state
      if (places && !this.keeper.isKept) {
        await this.mover.rest()
        await this.game.send({ teleport: plus(places.start, [0, 0.5, 0]) })
        await this.stand()
        await this.save()
      }
    } catch (error) { if (!this.isStopped) this.fail('end', error.message) }
    await this.measureHeat('at the end')
    await this.measureMemory('at the end')
  }

  /** "Salva" in the pause, and waits until it is done. */
  async save() {
    const { hand } = this
    await this.toForest()
    await hand.back('the pause', isIn('InGame', 'Paused'))
    const { hero } = hand.state
    await hand.choose('pausa-salva', 'the saved game', ({ saved, saving }) =>
      saving === 'Idle' && saved?.place && flatDistance(saved.place, hero.at) < 1)
  }

  /** The saved game, the app for players if there is one, and the settings. */
  async giveBack(player) {
    const { phone, found } = this
    if (this.isUnclear) {
      found.after.push('Nothing was played: the saved game on the phone is as it was.')
      if (player) found.after.push(`Should the app for tests be there all the same, this puts the one for players over it:\nadb install -r ${player}`)
    } else if (!this.isInstalled) found.after.push('Nothing was installed: the app on the phone and its saved game are as they were.')
    else {
      // The cable may be out. Then this says so and waits, but not if somebody is in a hurry.
      if (!this.isStopped) await phone.unlock(5).catch(() => {})
      await this.end('force-stop')
      if (!await this.giveBackGame()) found.after.push('The app for tests stays on the phone: only that one lets a saved game in.')
      else if (player) await this.installPlayers(player)
    }
    const kept = []
    for (const { table, name, before } of this.settings) {
      // Between quotes, because a setting may be there and empty.
      await phone.shell(before === 'null' ? `settings delete ${table} ${name}` : `settings put ${table} ${name} '${before}'`)
      const now = await phone.shell(`settings get ${table} ${name}`)
      if (now !== before) kept.push(`${name} is "${now}" and was "${before}"`)
    }
    if (kept.length) this.fail('end', `NOT as it was on the phone: ${kept.join(', ')}`)
    else if (this.settings.length) found.after.push(`Settings of the phone are as they were: ${this.settings.map(({ name, before }) => `${name} "${before}"`).join(', ')}.`)
  }

  /** The app for players over the one for tests, in which the saved game lies by then. Whoever stops the script does not want to wait for that. */
  async installPlayers(player) {
    const { phone, found, keeper } = this
    if (!this.isStopped) this.say(`[${this.clock()}] the app for players over the one for tests`)
    const problem = await phone.install(player, 5, true).then(() => null, error => error.message)
    if (!problem) {
      found.after.push('The app for players is on the phone.')
      await this.showPlayers().catch(() => {})
    } else if (this.isStopped) {
      found.after.push(`The app for tests is still on the phone. This puts the one for players there:\nadb install -r ${player}`)
    } else {
      this.fail('end', `the app for players is NOT on the phone: ${problem}`)
      if (keeper.copy) found.after.push(`Should the saved game ever be missing on the phone, this puts the copy back:\n${wayBack(keeper.copy)}`)
    }
  }

  /** Opens the app for players, so that the owner can begin at once. It says nothing about itself, so a picture has to show its title. */
  async showPlayers() {
    const { phone, found } = this
    await phone.shell(`am start -n ${ACTIVITY}`)
    await this.pause(Math.min(30, 4 + 2 * (found.starts.at(-1)?.seconds ?? 8)) * 1000)
    if (await phone.pid()) {
      found.after.push('It is open on the screen.')
      await this.picture('app-for-players').catch(() => {})
    } else found.after.push('It does NOT start: look at the end of log.txt.')
  }

  // The device

  async describe() {
    const { phone, found } = this
    const [properties, screen, display, surface, saving, vulkan] = await Promise.all([
      phone.shell('getprop'), phone.shell('wm size; wm density'), phone.shell('dumpsys display'), phone.shell('dumpsys SurfaceFlinger', { seconds: 40 }),
      phone.shell('settings get global low_power'), phone.shell('cmd gpu vkjson'),
    ])
    // Whatever somebody wants to know about the chip when the phone is gone again
    if (vulkan.startsWith('{')) writeFileSync(join(this.folder, 'vulkan.json'), vulkan)
    const of = propertiesOf(properties)
    const { size, own, density } = screenOf(screen)
    const rates = ratesOf(display)
    const name = [of['ro.product.manufacturer'], of['ro.product.model']].filter(Boolean).join(' ')
    found.device = {
      name: phone.isEmulator ? `${name} (emulator)` : name,
      Android: `${of['ro.build.version.release']} (API ${of['ro.build.version.sdk']}), patches of ${of['ro.build.version.security_patch'] ?? '-'}`,
      processor: [of['ro.soc.manufacturer'], of['ro.soc.model'], of['ro.product.cpu.abilist']].filter(Boolean).join(' '),
      graphics: chipOf(surface),
      screen: size && `${size.join(' x ')}${own && own.join() !== size.join() ? ` (has ${own.join(' x ')})` : ''}, density ${density / 160} (${density}), ` +
        `${rates.now ?? '-'} pictures a second now, offers ${rates.offered.join(', ') || '-'}`,
      'power saving': saving === '1' ? 'ON: it makes everything slower' : null,
    }
  }

  async measureHeat(when) {
    const text = await this.phone.shell('dumpsys battery; echo; echo ===; dumpsys thermalservice', { seconds: 15 })
    const [battery, thermal = ''] = text.split('===')
    const { celsius, level } = batteryOf(battery)
    this.found.heat.push({ when, at: this.seconds, celsius, level, ...heatOf(thermal) })
  }

  async measureMemory(when) {
    const memory = memoryOf(await this.phone.shell(`dumpsys meminfo ${APP}`, { seconds: 20 }))
    if (memory.total) this.found.memory.push({ when, at: this.seconds, ...memory })
  }

  // The saved game

  /** As soon as the app for tests is there, and before it has been started. */
  async keepGame() {
    const { keeper } = this
    await keeper.keep(this.folder).catch(error => {
      throw new Error(`there is a saved game on the phone, and no whole copy of it can be made (${error.message}): nothing is played, so that it stays as it is`)
    })
    if (keeper.isKept) this.say(`    What is saved on the phone goes back at the end. Until then a copy of it lies in ${keeper.copy}`)
  }

  /** At the first title: what the game finds there must not be played over if nobody has a copy of it. */
  async compareGame() {
    const { keeper, game } = this
    let { saved } = this.hand.state
    // The title may come before the game has read everything. That matters only if the phone has not said what there is.
    for (let tries = 0; !saved && !keeper.isSure && tries < 10; tries++) {
      await this.pause(1000)
      saved = (await game.state()).saved
    }
    if (saved && !keeper.isKept) {
      this.isHopeless = true
      throw new Error('the game finds a saved game of which nobody has a copy: nothing is played, so that it stays as it is')
    }
    Object.assign(this, { hasPlayed: true, hadGame: Boolean(saved) })
  }

  /** What was saved before goes back to its place. If there was nothing, the game of this script stays. False: it has to go back, and does not. */
  async giveBackGame() {
    const { keeper, found } = this
    const { copy } = keeper
    let isBack = true
    if (keeper.isKept) {
      isBack = await keeper.giveBack()
      const says = `What was saved on the phone before is back${this.hadGame ? ': Continua goes on with it' : ''}.`
      if (isBack) found.after.push(`${says}${copy ? ` A copy of it lies in ${copy}` : ''}`)
      else this.fail('end', 'the saved game that was on the phone before is NOT back; the end of this report says how it gets there')
      if (!isBack && copy) found.after.push(`A copy of the saved game lies in ${copy}. Plug the phone in, unlock it, and this puts everything back:\n${wayBack(copy)}`)
    } else if (this.hasPlayed) found.after.push('The saved game is the one that this script has played: Continua goes on with it.')
    else found.after.push('No saved game on the phone was changed.')
    if (keeper.isKept ? !isBack && !copy : keeper.isOlder) {
      found.after.push('What was put aside, now or by an earlier run, still waits inside the app: do not remove that. Start this script again, and it goes back.')
    }
    for (const other of keeper.others) found.after.push(`Another game lay on the phone as well. This puts that one there instead:\n${wayBack(other)}`)
    return isBack
  }

  // The game

  /** Starts the game and waits for its title. */
  async start(what) {
    const { phone, game, hand, found } = this
    if (this.isStopped) throw new Error('the script was stopped')
    game.close()
    hand.frame = null
    hand.state = null
    this.isEnding = false
    const began = Date.now()
    await phone.shell(`am start -n ${ACTIVITY}`, { seconds: 20 })
    // A phone takes a few seconds; the emulator on a busy laptop more than a minute.
    const end = began + 60_000 * this.patience
    for (;;) {
      if (this.isStopped) throw new Error('the script was stopped')
      try {
        if (!game.isOpen) await game.open()
        const state = await game.state()
        if (state.failure) throw Object.assign(new Error(`the game has stopped: ${state.failure}`), { isFinal: true })
        hand.state = state
        if (state.is_ready && state.screen !== 'Loading') break
      } catch (error) { if (error.isFinal) throw error }
      if (Date.now() > end) throw new Error(`no title within ${Math.round((Date.now() - began) / 1000)} s${await phone.pid() ? '' : ': the game is not running'}`)
      await sleep(100)
    }
    const seconds = (Date.now() - began) / 1000
    const pid = await phone.pid()
    if (pid) this.pids.add(pid)
    if (what) found.starts.push({ what, seconds })
    if (!this.hasPlayed) await this.compareGame()
    return seconds
  }

  /** Ends the game as the system does it (`kill`, in the background) or at once (`force-stop`). */
  async end(how) {
    this.isEnding = true
    this.game.close()
    await this.phone.shell(`am ${how} ${APP}`)
    for (let tries = 0; tries < 20 && await this.phone.pid(); tries++) await sleep(300)
    if (await this.phone.pid()) await this.phone.shell(`am force-stop ${APP}`)
  }

  async toMenu() {
    const { hand } = this
    await hand.look()
    const isTime = hand.nowAndThen({ milliseconds: 2000, frames: 5 })
    await hand.until('the menu', isIn('MainMenu'), {
      seconds: 40,
      meanwhile: async state => {
        if (!isTime(state)) return
        if (state.screen === 'Title') await hand.tap([state.size[0] / 2, state.size[1] / 2])
        else await hand.pressBack()
      },
    })
    await this.pause(400)
    await hand.look()
  }

  async chooseHero() {
    const { hand, hero } = this
    const isChosen = state =>
      state.texts.filter(({ text }) => text === hand.label(`eroe-${hero}`)).length > (hand.find(state, 'prova-titolo') ? 0 : 1)
    await hand.choose(`eroe-${hero}`, `${hero} to be chosen`, isChosen)
    const isTime = hand.nowAndThen({ milliseconds: 2500, frames: 5 })
    await hand.until('the forest', isRunning, {
      seconds: 60,
      meanwhile: async state => {
        if (!isTime(state) || state.screen !== 'CharacterSelect') return
        const button = ['difficolta-facile', 'aiuto-scegli', 'aiuto-conferma'].map(name => hand.find(state, name)).find(Boolean)
        if (button) await hand.tap(button.at)
      },
    })
  }

  /** Into the forest, wherever the game is. */
  async toForest() {
    const { hand } = this
    await hand.look()
    const isTime = hand.nowAndThen({ milliseconds: 1500, frames: 5 })
    if (isRunning(hand.state)) return
    await hand.until('the forest', isRunning, {
      seconds: 60,
      meanwhile: async state => {
        if (!isTime(state)) return
        if (state.screen === 'Title') return hand.tap([state.size[0] / 2, state.size[1] / 2])
        if (state.screen === 'MainMenu') {
          const button = hand.find(state, 'menu-continua') ?? hand.find(state, 'menu-nuova')
          return button ? hand.tap(button.at) : hand.pressBack()
        }
        if (state.screen === 'CharacterSelect') return this.chooseHero()
        if (state.phase === 'Fallen') {
          const button = hand.find(state, 'caduta-avanti')
          return button && hand.tap(button.at)
        }
        const button = state.phase === 'Paused' && hand.find(state, 'pausa-riprendi')
        // The back key closes whatever page is open, and a talk.
        return button ? hand.tap(button.at) : hand.pressBack()
      },
    })
  }

  /** The hero on his feet, so that his place can be compared later. */
  async stand() {
    const { hand } = this
    await this.mover.rest()
    if (hand.state.hero.way.startsWith('Vine')) await hand.dismount()
    let last = null
    return hand.until('the hero to stand', ({ hero }) => {
      const isStill = hero && hero.is_on_ground && last && Math.hypot(...hero.velocity) < 0.2
      last = hero
      return isStill
    }, { seconds: 15 })
  }

  /** Touches a row of the options for the picture until it is right, with a finger, as a player does. */
  async setOption(row, what, isRight) {
    const { hand } = this
    if (isRight(hand.state.settings)) return
    await this.toForest()
    await hand.back('the pause', isIn('InGame', 'Paused'))
    await hand.choose('menu-opzioni', 'the options', state => hand.find(state, 'opzioni-immagine'))
    await hand.choose('opzioni-immagine', 'the options of the picture', state => hand.find(state, row))
    await hand.choose(row, what, state => isRight(state.settings))
    await this.toForest()
  }

  setLevel(level) {
    return this.setOption('opzione-qualita', `the quality ${level}`, ({ quality }) => quality === level)
  }

  /**
   * Into the forest, with the options for the picture as a new player finds them: they decide what the numbers mean. What the owner had chosen comes
   * back at the end, together with his saved game.
   */
  async asNew() {
    await this.toForest()
    await this.setLevel('auto')
    await this.setOption('opzione-ritmo', '60 pictures a second', ({ is_smooth }) => is_smooth)
  }

  /**
   * Counts the pictures while something happens. `halfway`: a picture of the screen in the middle, which is not counted, like whatever `again`
   * does before the second half.
   */
  async count(level, what, seconds, happens, { halfway, again } = {}) {
    const { hand, game, found } = this
    const parts = halfway ? [seconds / 2, seconds / 2] : [seconds]
    await this.phone.shell('dumpsys SurfaceFlinger --timestats -clear -enable', { seconds: 5 })
    const times = []
    const busy = []
    const notes = []
    for (const [i, part] of parts.entries()) {
      await game.send({ frames: true }, { measure: part - 0.5 })
      const watch = this.watch()
      try { notes.push(await happens(part)) } finally {
        watch.stop()
        const [{ frames }] = await game.send({ frames: false }).catch(() => [{ frames: [] }])
        // The first one began before anybody counted.
        times.push(...frames.slice(1))
      }
      const { measured } = await game.state()
      if (measured?.spent) busy.push(measured.spent)
      if (halfway && i === 0) {
        await hand.showButtons()
        await this.picture(halfway)
        await again?.()
      }
    }
    const shown = halfway ? null : shownOf(await this.phone.shell('dumpsys SurfaceFlinger --timestats -dump -maxlayers 12', { seconds: 5 }), APP)
    if (times.length < 20) throw new Error(`only ${times.length} pictures were drawn in ${seconds} s`)
    const { pixels, reach } = hand.state
    const note = notes.filter(Boolean).join(' + ')
    // Everything that the thread of the game does for a picture; the renderer has a thread of its own.
    const work = busy.map(({ before, steps, update, post }) => before + steps + update + post)
    const pace = {
      level, what, ...paceOf(times), pixels, row: rowOf(reach, this.rows), note,
      busy: work.length ? Number((work.reduce((a, b) => a + b, 0) / work.length).toFixed(1)) : null,
      render: busy.length ? Number((busy.reduce((sum, { render }) => sum + render, 0) / busy.length).toFixed(1)) : null, at: Math.round(this.seconds),
      shown,
    }
    found.paces.push(pace)
    if (level === 'Automatica') found.rest = restOf(this.series)
    this.say(`    ${level}, ${what}: ${pace.rate} pictures a second, 95 % below ${pace.p95} ms, longest ${Math.round(pace.longest)} ms, ${pixels?.join('x')}${note ? `, ${note}` : ''}`)
    return pace
  }

  /** Looks once a second what Automatica does. */
  watch() {
    const look = async () => {
      const state = await this.game.state().catch(() => null)
      if (state?.settings.quality === 'auto') this.series.push({ at: Math.round(this.seconds), pixels: state.pixels, row: rowOf(state.reach, this.rows) })
      if (state?.screen) this.hand.state = state
    }
    const timer = setInterval(look, 1000)
    return { stop: () => clearInterval(timer) }
  }

  /** The screen as it is, but only while the game is in front: everything else on it is private. */
  async picture(name) {
    let png = null
    for (let tries = 0; tries < PICTURE_TRIES && !showsTheGame(png); tries++) {
      if (tries) await this.pause(500)
      const focus = /mCurrentFocus=(.*)/.exec(await this.phone.shell('dumpsys window | grep -m1 mCurrentFocus='))?.[1] ?? 'nothing'
      if (!focus.includes(APP)) throw new Error(`no picture, because something else is in front of the game: ${focus.replace(/^Window\{\S+ u\d+ /, '').replace(/\}$/, '')}`)
      png = await this.phone.picture()
    }
    const file = `${String(this.found.pictures.length + 1).padStart(2, '0')}-${name}.png`
    writeFileSync(join(this.folder, file), png)
    this.found.pictures.push(file)
  }

  // The steps

  /** Plays one step, and once more if the game ended meanwhile. Whatever goes wrong is written down, and the next step has its turn. */
  async play(step) {
    const { hand, found } = this
    const entry = { step: step.name, about: step.about, result: 'done', seconds: 0 }
    found.steps.push(entry)
    this.step = step.name
    const began = Date.now()
    this.say(`[${this.clock()}] ${step.name}: ${step.about}`)
    for (let tries = 0; tries < 2; tries++) {
      // Twice as long as usual, and at least a minute: then the others want to have their turn. Two minutes after its time everything ends.
      hand.end = Math.min(Date.now() + Math.max(60, step.seconds * 2) * 1000 * Math.min(2, this.patience), this.began + (this.minutes + 2) * 60_000)
      try {
        await step.play(this)
        break
      } catch (error) {
        if (this.isStopped) { entry.result = 'stopped'; break }
        const why = await this.whyGone(error)
        if (why) {
          this.say(`    the game has ended: ${why}`)
          found.ends.push({ step: step.name, why })
          // A new process, and the same game with Continua.
          const isBack = await this.start().then(() => true, problem => { this.fail(step.name, problem.message); return false })
          if (isBack && tries === 0) continue
        }
        this.fail(step.name, error.message)
        entry.result = 'failed'
        await this.picture(`trouble-${step.name.replaceAll(' ', '-')}`).catch(problem => this.say(`    ${problem.message}`))
        if (!this.game.isOpen) await this.revive()
        break
      } finally {
        await this.mover.rest().catch(() => {})
      }
    }
    entry.seconds = Math.round((Date.now() - began) / 1000)
    if (step.name === 'new game') await this.measureMemory('in the forest')
    if (!this.isHalfway && this.seconds > Math.min(300, this.minutes * 30)) {
      this.isHalfway = true
      await this.measureHeat('halfway')
      await this.measureMemory('halfway')
    }
  }

  /** The game did not come up: once more, and if that is in vain too, whatever the system knows about it. */
  async revive() {
    await this.end('force-stop')
    if (await this.start().then(() => true, () => false)) return
    this.isHopeless = true
    this.fail(this.step, 'the game does not start, not at the second attempt either: log.txt and crash.txt say why')
    const crash = (await this.phone.shell('logcat -b crash -d -v threadtime -t 2000')).split('\n')
      .filter(text => ABOUT_US.test(text) || this.pids.has(lineOf(text)?.pid))
    writeFileSync(join(this.folder, 'crash.txt'), crash.join('\n'))
  }

  leaveOut(step) {
    this.say(`[${this.clock()}] ${step.name}: left out, there is no time for it`)
    this.found.steps.push({ step: step.name, about: step.about, result: 'left out', seconds: 0 })
    this.fail(step.name, 'no time was left for it')
  }

  fail(step, reason) {
    this.say(`    NO: ${reason}`)
    this.found.failed.push({ step, reason })
  }

  /** Why the game is not there any more, or null if it is. */
  async whyGone(error) {
    if (!(error instanceof GameOver) && this.game.isOpen) return null
    if (this.isEnding) return null
    if (await this.phone.pid()) {
      // The way through adb may have been cut while the game lives.
      if (await this.game.open().then(() => true, () => false)) return null
      return 'it lives but does not answer any more'
    }
    const [exit] = exitsOf(await this.phone.shell(`dumpsys activity exit-info ${APP}`))
    return exit ? `${exit.reason.toLowerCase()}${exit.more && exit.more !== 'UNKNOWN' ? `, ${exit.more.toLowerCase()}` : ''}${exit.description && exit.description !== 'null' ? ` (${exit.description})` : ''}` : 'nobody knows why'
  }

  clock() {
    const seconds = Math.round(this.seconds)
    return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
  }

  write() {
    const { found } = this
    found.seconds = this.seconds
    found.complaints = complaintsOf(this.lines)
    const report = reportOf(found)
    writeFileSync(join(this.folder, 'run.json'), JSON.stringify({ ...found, series: this.series }, null, 1))
    writeFileSync(join(this.folder, 'report.txt'), report)
    return report
  }

  async close() {
    this.log?.stop()
    this.log?.file.end()
    await this.game.forget()
  }
}
