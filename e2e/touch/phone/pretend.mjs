// A phone and a game that are none, for the tests: they answer as the real ones do, in no time. The game knows only its pages and where its hero
// stands; whatever a test wants to go wrong, it does with `end()`, or by changing `answers` or `refusals`.
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { Phone } from './adb.mjs'

const BUTTONS = {
  Title: ['titolo', 'titolo-tocca'],
  MainMenu: ['menu-continua', 'menu-nuova', 'menu-opzioni'],
  Question: ['domanda-nuova', 'domanda-nuova-si'],
  CharacterSelect: ['eroe-ambra', 'eroe-zeno'],
  Trial: ['prova-titolo', 'difficolta-facile'],
  Paused: ['pausa-titolo', 'pausa-riprendi', 'pausa-salva', 'pausa-scheda', 'pausa-mappa', 'menu-opzioni', 'menu-comandi'],
  Map: ['mappa-titolo'], Sheet: ['scheda-titolo'], Controls: ['comandi-titolo'], Options: ['opzioni-titolo', 'opzioni-immagine', 'opzione-qualita', 'opzione-ritmo'],
}
const LEVELS = ['auto', 'basso', 'medio', 'alto']

/** What Android remembers of a game that it has ended because somebody asked for it. */
const ENDED = 'reason=10 (USER REQUESTED) subreason=24 (KILL BACKGROUND) status=0 description=kill state=empty'

/** As much of a picture as somebody reads who only wants to know whether there is something to see on it: width, height, and how long it is. */
export function pngOf(width, height, bytes) {
  const png = Buffer.alloc(bytes)
  png.writeUInt32BE(width, 16)
  png.writeUInt32BE(height, 20)
  return png
}
const THE_GAME = pngOf(240, 108, 3000)

/** A database is no text: whoever takes it for one loses some of these. */
const BYTES = Buffer.from([0, 13, 10, 255, 128, 10])

/** A database with this game in it. */
export const databaseOf = game => Buffer.concat([BYTES, Buffer.from(JSON.stringify(game))])

export class PretendPhone {
  /** `texts`: in the language of its owner, who may have chosen another one than Italian: `language`. */
  constructor(texts) {
    Object.assign(this, {
      texts, serial: 'pretend', isEmulator: false, sockets: new Set(), asked: [], settings: { stay_on_while_plugged_in: '0' },
      quality: 'auto', isSmooth: true, language: null, installed: [], isRunning: false, answers: {}, page: 'Title', back: [], exit: '',
      /** The options with which pictures were counted, one entry for each time. */
      counts: [],
      /** What lies in the folder of the app: every file with its bytes, and the folders in it. */
      disk: new Map(), folders: [],
      /** What `adb install` says about an app that the phone does not take. */
      refusals: {},
      /** What the next pictures of the screen show instead of the game. */
      early: [],
      pause: 1, isGivenUp: false, say: () => {},
    })
  }

  /** The game that is saved, or null. */
  get saved() {
    const bytes = this.disk.get('files/thespade.db')
    return bytes ? JSON.parse(bytes.subarray(BYTES.length)) : null
  }

  set saved(game) {
    this.disk.set('files/thespade.db', databaseOf(game))
  }

  async open(port = 0) {
    this.server = createServer(socket => {
      if (!this.isRunning) return socket.destroy()
      this.sockets.add(socket)
      let rest = ''
      socket.on('error', () => {})
      socket.on('close', () => this.sockets.delete(socket))
      socket.on('data', data => {
        const lines = (rest + data).split('\n')
        rest = lines.pop()
        for (const line of lines) socket.write(`${JSON.stringify({ ok: true, ...this.obey(JSON.parse(line)) })}\n`)
      })
    })
    await new Promise(done => this.server.listen(port, '127.0.0.1', done))
    return this
  }

  close() {
    this.end()
    this.server.close()
  }

  // What a test may do

  /** The process ends, and Android remembers why. */
  end(why = 'reason=5 (CRASH NATIVE) subreason=0 (UNKNOWN) status=11 importance=100 description=null state=empty') {
    this.exit = `ApplicationExitInfo #0: pid=77 ${why}\n`
    this.isRunning = false
    for (const socket of this.sockets) socket.destroy()
  }

  // What adb does

  async adb(words, { input } = {}) {
    this.asked.push(words.join(' '))
    const [what, ...rest] = words
    let out = ''
    if (what === 'forward' && rest[0] !== '--remove') out = `${this.server.address().port}\n`
    if (what === 'exec-out' || what === 'shell') out = this.answerTo(rest.join(' ')) ?? this.inApp(rest.join(' '), input)
    if (what === 'install') {
      const refusal = this.refusals[rest.at(-1)]
      if (refusal) return { ok: false, out: '', error: refusal }
      this.installed.push(rest.at(-1))
      this.end()
      out = 'Success\n'
    }
    return { ok: true, out, error: '' }
  }

  /** What a test wants to be the answer, or undefined. */
  answerTo(command) {
    const answer = Object.entries(this.answers).find(([part]) => command.includes(part))?.[1]
    return typeof answer === 'function' ? answer(command) : answer
  }

  /**
   * A command that `run-as` brings into the folder of the app. A real shell obeys it in a real folder: so a wrong quotation mark is noticed here,
   * and not on the phone of somebody who has saved a game.
   */
  inApp(command, input) {
    const folder = mkdtempSync(join(tmpdir(), 'thespade-app-'))
    const data = join(folder, 'data')
    try {
      mkdirSync(data)
      writeFileSync(join(folder, 'run-as'), '#!/bin/sh\nshift\nexec "$@"\n', { mode: 0o755 })
      writeFileSync(join(folder, 'am'), '#!/bin/sh\n', { mode: 0o755 })
      for (const name of [...this.folders, ...[...this.disk.keys()].map(dirname)]) mkdirSync(join(data, name), { recursive: true })
      for (const [name, bytes] of this.disk) writeFileSync(join(data, name), bytes)
      const { stdout } = spawnSync('sh', ['-c', command], { cwd: data, input, env: { ...process.env, PATH: `${folder}:${process.env.PATH}` } })
      const names = readdirSync(data, { recursive: true })
      const isFolder = name => statSync(join(data, name)).isDirectory()
      this.folders = names.filter(isFolder)
      this.disk = new Map(names.filter(name => !isFolder(name)).map(name => [name, readFileSync(join(data, name))]))
      return stdout ?? Buffer.alloc(0)
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
  }

  async shell(command) {
    this.asked.push(command)
    const answer = this.answerTo(command)
    if (answer !== undefined) return answer
    if (command.includes('run-as ')) {
      if (command.startsWith('am force-stop')) this.end(ENDED)
      return this.inApp(command).toString().trim()
    }
    const tap = /input tap (\d+) (\d+)/.exec(command)
    if (tap) this.touch(Number(tap[1]), Number(tap[2]))
    else if (command.includes('input swipe')) this.hero[2] -= 5
    else if (command.includes('keyevent 4')) this.goBack()
    else if (command.includes('keyevent 3')) { if (this.page === 'Running') this.page = 'Paused'; this.save() } else if (command.includes('am start')) this.start()
    else if (/am (kill|force-stop)/.test(command)) this.end(ENDED)
    else if (command.includes('mCurrentFocus')) return `mCurrentFocus=Window{1 u0 ${this.isRunning ? 'thespade.adventures/android.app.NativeActivity' : 'com.launcher/Home'}}`
    else if (command.includes('exit-info')) return this.exit
    else if (command.includes('settings get')) return this.settings[command.split(' ').at(-1)] ?? 'null'
    else if (command.includes('settings put')) this.settings[command.split(' ').at(-2)] = command.split(' ').at(-1).replace(/^'(.*)'$/, '$1')
    else if (command.includes('settings delete')) delete this.settings[command.split(' ').at(-1)]
    else if (command.includes('dumpsys battery')) return '  level: 80\n  temperature: 300\n===\nThermal Status: 0\n'
    else if (command.includes('meminfo')) return '   TOTAL PSS:   512000 '
    return ''
  }

  // It installs and waits as the real one does.
  install(...all) { return Phone.prototype.install.apply(this, all) }

  settle(...all) { return Phone.prototype.settle.apply(this, all) }

  giveUp() { this.isGivenUp = true }

  async unlock() {}

  async frame() { return this.isRunning ? [100, 0, 1700, 800] : null }

  async pid() { return this.isRunning ? 77 : null }

  async picture() { return this.early.shift() ?? THE_GAME }

  follow(onLine) { this.tell = onLine; return { stop() {} } }

  // What the game does

  start() {
    if (this.isRunning) return
    Object.assign(this, { isRunning: true, page: 'Title', drawn: 0, hero: this.saved?.place ?? [0, 0, 100], id: this.saved?.hero ?? 'zeno', back: [], chosen: 'ambra' })
  }

  /** The one before becomes the backup copy. */
  save() {
    if (this.saved) this.disk.set('files/thespade.backup.db', this.disk.get('files/thespade.db'))
    this.saved = { hero: this.id, place: [...this.hero] }
  }

  /** The window is 800 x 400 points in 1600 x 800 pixels, beside a hole of 100 pixels. Every button has a line of its own. */
  touch(x, y) {
    const button = (BUTTONS[this.page] ?? [])[Math.round(((y / 2) - 20) / 30)]
    if (x < 100 || !this.isRunning) return
    const go = page => { this.page = page }
    if (this.page === 'Title') go('MainMenu')
    else if (button === 'menu-nuova') go(this.saved ? 'Question' : 'CharacterSelect')
    else if (button === 'menu-continua' && this.saved) { this.hero = [...this.saved.place]; go('Running') } else if (button === 'domanda-nuova-si') go('CharacterSelect')
    else if (button?.startsWith('eroe-')) this.chosen = button.slice(5)
    else if (this.page === 'CharacterSelect') go('Trial')
    else if (button === 'difficolta-facile') { this.id = this.chosen; go('Running'); this.save() } else if (button === 'pausa-riprendi') go('Running')
    else if (button === 'pausa-salva') this.save()
    else if (button === 'opzione-qualita') this.quality = LEVELS[(LEVELS.indexOf(this.quality) + 1) % LEVELS.length]
    else if (button === 'opzione-ritmo') this.isSmooth = !this.isSmooth
    else if (this.page === 'Paused' && button) go({ 'pausa-mappa': 'Map', 'pausa-scheda': 'Sheet', 'menu-opzioni': 'Options', 'menu-comandi': 'Controls' }[button] ?? 'Paused')
  }

  goBack() {
    this.page = { Running: 'Paused', Paused: 'Running', Map: 'Paused', Sheet: 'Paused', Options: 'Paused', Controls: 'Paused', Question: 'MainMenu', Trial: 'CharacterSelect', CharacterSelect: 'MainMenu' }[this.page] ?? this.page
  }

  state() {
    this.drawn += 30
    const isInGame = !['Title', 'MainMenu', 'Question', 'CharacterSelect', 'Trial'].includes(this.page)
    const texts = (BUTTONS[this.page] ?? []).map((name, i) => ({ text: this.texts[name], at: [400, 20 + i * 30], size: [200, 28] }))
    // The page beside the list names the one that is chosen once more.
    if (this.page === 'CharacterSelect') {
      texts.push({ text: this.texts[`eroe-${this.chosen}`], at: [700, 20], size: [200, 28] }, { text: this.texts['aiuto-scegli'], at: [400, 200], size: [200, 28] })
    }
    return {
      is_ready: true, failure: null, frame: this.drawn, screen: { Question: 'MainMenu', Trial: 'CharacterSelect' }[this.page] ?? (isInGame ? 'InGame' : this.page),
      phase: isInGame ? (this.page === 'Running' ? 'Running' : 'Paused') : null, loading: 1, size: [800, 400], action: 'Attack', enemies: [], vines: [],
      hero: isInGame ? { id: this.id, at: this.hero, way: 'Free', is_on_ground: true, velocity: [0, 0, 0], life: [100, 100], height: 0 } : null,
      places: isInGame ? { start: [0, 0, 100], seeds: [[50, 0, 0]], altars: [], heart: [0, 0, 0] } : null,
      game: { seeds_found: 0, enemies_defeated: 0 }, saved: this.saved, saving: 'Idle', settings: { quality: this.quality, is_smooth: this.isSmooth, language: this.language }, reach: 1, pixels: [1600, 800], texts,
    }
  }

  obey(order) {
    if (order.state) return { state: this.state() }
    if (order.teleport) this.hero = [...order.teleport]
    if (order.frames) this.counts.push(`${this.quality} ${this.isSmooth ? 'smooth' : 'sharp'}`)
    if (order.frames !== undefined) return { frames: Array(100).fill(16.7) }
    return {}
  }
}

/** Moves nobody, but takes its time. */
export class PretendMover {
  constructor(player) { this.player = player }
  async rest() {}
  async run() { return 10 }
  async toVines() {}
  async swing() { return 2 }
  async toEnemies() {}
  async fight() { return 1 }
}
