// A phone and a game that are none, for the tests: they answer as the real ones do, in no time. The game knows only its pages and where its hero
// stands; whatever a test wants to go wrong, it does with `end()`, `lose()` or by changing `answers`.
import { createServer } from 'node:net'

const BUTTONS = {
  Title: ['titolo', 'titolo-tocca'],
  MainMenu: ['menu-continua', 'menu-nuova', 'menu-opzioni'],
  Question: ['domanda-nuova', 'domanda-nuova-si'],
  CharacterSelect: ['eroe-ambra', 'eroe-zeno'],
  Trial: ['prova-titolo', 'difficolta-facile'],
  Paused: ['pausa-titolo', 'pausa-riprendi', 'pausa-salva', 'pausa-scheda', 'pausa-mappa', 'menu-opzioni', 'menu-comandi'],
  Map: ['mappa-titolo'], Sheet: ['scheda-titolo'], Controls: ['comandi-titolo'], Options: ['opzioni-titolo', 'opzioni-immagine', 'opzione-qualita'],
}
const LEVELS = ['auto', 'basso', 'medio', 'alto']

export class PretendPhone {
  constructor(texts) {
    Object.assign(this, {
      texts, serial: 'pretend', isEmulator: false, sockets: new Set(), asked: [], saved: null, kept: null, settings: { stay_on_while_plugged_in: '0' },
      quality: 'auto', installed: [], isRunning: false, answers: {}, page: 'Title', back: [], counting: null, exit: '',
    })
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

  async adb(words) {
    this.asked.push(words.join(' '))
    return { ok: true, out: words[0] === 'forward' && words[1] !== '--remove' ? `${this.server.address().port}\n` : '', error: '' }
  }

  async shell(command) {
    this.asked.push(command)
    for (const [part, answer] of Object.entries(this.answers)) if (command.includes(part)) return typeof answer === 'function' ? answer(command) : answer
    const tap = /input tap (\d+) (\d+)/.exec(command)
    if (tap) this.touch(Number(tap[1]), Number(tap[2]))
    else if (command.includes('input swipe')) this.hero[2] -= 5
    else if (command.includes('keyevent 4')) this.goBack()
    else if (command.includes('keyevent 3')) { if (this.page === 'Running') this.page = 'Paused'; this.save() } else if (command.includes('am start')) this.start()
    else if (/am (kill|force-stop)/.test(command)) this.end('reason=10 (USER REQUESTED) subreason=24 (KILL BACKGROUND) status=0 description=kill state=empty')
    else if (command.includes('mCurrentFocus')) return `mCurrentFocus=Window{1 u0 ${this.isRunning ? 'thespade.adventures/android.app.NativeActivity' : 'com.launcher/Home'}}`
    else if (command.includes('exit-info')) return this.exit
    else if (command.includes('settings get')) return this.settings[command.split(' ').at(-1)] ?? 'null'
    else if (command.includes('settings put')) this.settings[command.split(' ').at(-2)] = command.split(' ').at(-1).replace(/^'(.*)'$/, '$1')
    else if (command.includes('settings delete')) delete this.settings[command.split(' ').at(-1)]
    else if (command.includes('mkdir kept')) { if (this.saved && !this.kept) this.kept = this.saved } else if (command.includes('cp kept')) { this.saved = this.kept; this.kept = null } else if (command.includes('rm -r kept')) this.kept = null
    else if (command.includes('ls kept')) return this.kept ? 'thespade.db' : ''
    else if (command.includes('dumpsys battery')) return '  level: 80\n  temperature: 300\n===\nThermal Status: 0\n'
    else if (command.includes('meminfo')) return '   TOTAL PSS:   512000 '
    return ''
  }

  async install(app) { this.installed.push(app); this.end() }

  async unlock() {}

  async frame() { return this.isRunning ? [100, 0, 1700, 800] : null }

  async pid() { return this.isRunning ? 77 : null }

  async picture() { return Buffer.from('a picture') }

  follow(onLine) { this.tell = onLine; return { stop() {} } }

  // What the game does

  start() {
    if (this.isRunning) return
    Object.assign(this, { isRunning: true, page: 'Title', drawn: 0, hero: this.saved?.place ?? [0, 0, 100], id: this.saved?.hero ?? 'zeno', back: [], chosen: 'ambra' })
  }

  save() {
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
      texts.push({ text: this.texts[`eroe-${this.chosen}`], at: [700, 20], size: [200, 28] }, { text: 'Scegli', at: [400, 200], size: [200, 28] })
    }
    return {
      is_ready: true, failure: null, frame: this.drawn, screen: { Question: 'MainMenu', Trial: 'CharacterSelect' }[this.page] ?? (isInGame ? 'InGame' : this.page),
      phase: isInGame ? (this.page === 'Running' ? 'Running' : 'Paused') : null, loading: 1, size: [800, 400], action: 'Attack', enemies: [], vines: [],
      hero: isInGame ? { id: this.id, at: this.hero, way: 'Free', is_on_ground: true, velocity: [0, 0, 0], life: [100, 100], height: 0 } : null,
      places: isInGame ? { start: [0, 0, 100], seeds: [[50, 0, 0]], altars: [], heart: [0, 0, 0] } : null,
      game: { seeds_found: 0, enemies_defeated: 0 }, saved: this.saved, saving: 'Idle', settings: { quality: this.quality }, reach: 1, pixels: [1600, 800], texts,
    }
  }

  obey(order) {
    if (order.state) return { state: this.state() }
    if (order.teleport) this.hero = [...order.teleport]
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
