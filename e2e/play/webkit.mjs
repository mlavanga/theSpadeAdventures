// The engine of Safari, as far as Linux has it: GNOME's WebKit from the runtime of an installed snap. It runs in a sandbox, so nothing is
// installed for it and nothing on this computer changes. It is a relative of Safari, not Safari itself.
//
// This browser takes no orders from outside. So the page comes through a small server in between, which puts a script into it. The script
// fetches the orders and makes the events of keys and pointer itself. The game cannot tell them from real ones, but the browser can: it
// does not count them as a wish of the player, and has to be told that sound may start without one.
import { execFile, spawn } from 'node:child_process'
import { existsSync, mkdtempSync, readdirSync, rmSync } from 'node:fs'
import { createServer, request as ask } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'

/** Longest time for one answer of the page. */
const ANSWER_MS = 60_000
const RUNTIMES = { gnome: 'gnome-46-2404', system: 'core24', graphics: 'mesa-2404' }
const LIB = '/usr/lib/x86_64-linux-gnu'

/** The command that opens the browser without touching this computer: its own `/usr`, and a home folder that is deleted afterwards. */
function command(address, { width, height }, home) {
  const snaps = ['/var/lib/snapd/snap', '/snap'].find(existsSync)
  const [gnome, system, graphics] = Object.values(RUNTIMES).map(name => {
    const folder = join(snaps ?? '/snap', name)
    const newest = existsSync(folder) && readdirSync(folder).filter(entry => /^\d+$/.test(entry)).sort((a, b) => b - a)[0]
    if (!newest) throw new Error(`webkit needs the snap ${name}, which comes with most graphical snaps: ${folder} is missing`)
    return join(folder, newest)
  })
  const runtime = process.env.XDG_RUNTIME_DIR ?? `/run/user/${process.getuid()}`
  const variables = {
    HOME: '/home/player', LD_LIBRARY_PATH: LIB, LIBGL_DRIVERS_PATH: `${LIB}/dri`, __EGL_VENDOR_LIBRARY_DIRS: '/usr/share/glvnd/egl_vendor.d',
    XDG_DATA_DIRS: '/usr/share', GDK_BACKEND: 'wayland', GSETTINGS_BACKEND: 'memory', GTK_USE_PORTAL: '0', NO_AT_BRIDGE: '1',
  }
  return [
    '--unshare-pid', '--die-with-parent',
    ...[system, gnome, graphics].flatMap(folder => ['--overlay-src', `${folder}/usr`]), '--ro-overlay', '/usr',
    ...['bin', 'lib', 'lib64', 'sbin'].flatMap(name => ['--symlink', `usr/${name}`, `/${name}`]),
    '--ro-bind', `${system}/etc`, '/etc', '--proc', '/proc', '--dev-bind', '/dev', '/dev', '--ro-bind', '/sys', '/sys',
    '--tmpfs', '/tmp', '--tmpfs', '/run', '--bind', runtime, runtime, '--bind', home, '/home/player',
    ...['LD_PRELOAD', 'GTK_MODULES', 'GTK_IM_MODULE'].flatMap(name => ['--unsetenv', name]),
    ...Object.entries(variables).flatMap(([name, value]) => ['--setenv', name, value]),
    `${LIB}/webkit2gtk-4.1/MiniBrowser`, `--geometry=${width}x${height}`, '--autoplay-policy=allow', address,
  ]
}

/** Runs in the page, before anything of the game. */
function remote(locale) {
  // The sandbox knows no language but English, and the game speaks as the browser does.
  Object.defineProperties(navigator, { language: { get: () => locale }, languages: { get: () => [locale] } })
  const say = (path, data) => fetch(path, { method: 'POST', body: JSON.stringify(data) }).catch(() => {})
  for (const level of ['log', 'warn', 'error']) {
    const original = console[level]
    console[level] = (...words) => {
      original.apply(console, words)
      say('/remote/said', { level, text: words.map(String).join(' ').slice(0, 1500) })
    }
  }
  addEventListener('error', event => say('/remote/said', { level: 'pageerror', text: `${event.message} ${event.filename}:${event.lineno}` }))
  addEventListener('unhandledrejection', event => say('/remote/said', { level: 'pageerror', text: String(event.reason) }))

  const names = { ShiftLeft: 'Shift', Space: ' ' }
  const pointer = { x: 0, y: 0, buttons: 0 }
  const under = () => document.elementFromPoint(pointer.x, pointer.y) ?? document.body
  const all = { bubbles: true, cancelable: true, composed: true }
  const at = () => ({ ...all, clientX: pointer.x, clientY: pointer.y, screenX: pointer.x, screenY: pointer.y, buttons: pointer.buttons })
  const send = (type, button) => {
    under().dispatchEvent(new PointerEvent(`pointer${type}`, { ...at(), button, pointerId: 1, pointerType: 'mouse', isPrimary: true }))
    under().dispatchEvent(new MouseEvent(`mouse${type}`, { ...at(), button }))
  }
  globalThis.remote = {
    key(code, isDown) {
      const key = names[code] ?? code.replace(/^(Key|Digit)/, '')
      const event = { ...all, code, key: key.length === 1 ? key.toLowerCase() : key }
      ;(document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent(isDown ? 'keydown' : 'keyup', event))
    },
    pointer(x, y) {
      Object.assign(pointer, { x, y })
      send('move', -1)
    },
    button(name, isDown) {
      const [button, bit, click] = name === 'left' ? [0, 1, 'click'] : [2, 2, 'contextmenu']
      pointer.buttons = isDown ? pointer.buttons | bit : pointer.buttons & ~bit
      send(isDown ? 'down' : 'up', button)
      if (!isDown) under().dispatchEvent(new MouseEvent(click, { ...at(), button }))
    },
    wheel: notches => under().dispatchEvent(new WheelEvent('wheel', { ...at(), deltaY: notches * -100 })),
  }

  const obey = async () => {
    const { id, code } = await (await fetch('/remote/next')).json()
    let value, error
    try { value = await (0, eval)(`(async () => (${code}))()`) } catch (problem) { error = String(problem) }
    await say('/remote/done', { id, value, error })
  }
  ;(async () => { for (;;) await obey().catch(() => new Promise(done => setTimeout(done, 300))) })()
}

/** `watch` is what every driver puts into its page, see drivers.mjs. */
export async function playInWebKit({ url, window, watch }) {
  if (window.density) throw new Error('webkit takes the pixels of this screen: --density is for the other browsers')
  const game = new URL(url)
  const errors = []
  const messages = []
  const orders = []
  const answers = new Map()
  let listener = null
  let count = 0

  const script = `<script>(${watch})();(${remote})(${JSON.stringify(window.locale ?? 'it-IT')})</script>`
  const between = createServer((request, response) => {
    const { pathname } = new URL(request.url, game)
    const read = use => {
      let text = ''
      request.on('data', part => { text += part }).on('end', () => { use(JSON.parse(text)); response.end() })
    }
    if (pathname === '/remote/next') {
      listener = response
      tell()
    } else if (pathname === '/remote/done') {
      read(({ id, value, error }) => {
        const answer = answers.get(id)
        answers.delete(id)
        error ? answer?.fail(new Error(error)) : answer?.done(value)
      })
    } else if (pathname === '/remote/said') {
      read(({ level, text }) => { level === 'pageerror' ? errors.push(text) : messages.push(`${level}: ${text}`) })
    } else {
      const { host, connection, 'accept-encoding': encoding, ...headers } = request.headers
      if (headers.origin) headers.origin = game.origin
      const isPage = pathname === '/'
      if (!isPage && encoding) headers['accept-encoding'] = encoding
      const onward = ask(new URL(request.url, game), { method: request.method, headers: { ...headers, host: game.host } }, answer => {
        if (!isPage) return answer.pipe(response.writeHead(answer.statusCode, answer.headers))
        const { 'content-security-policy': policy, 'content-length': length, ...rest } = answer.headers
        let text = ''
        answer.setEncoding('utf8').on('data', part => { text += part }).on('end', () => {
          // The page itself allows no script but its own.
          text = text.replace(/<meta[^>]*Content-Security-Policy[^>]*>/i, '').replace('<head>', `<head>${script}`)
          response.writeHead(answer.statusCode, rest).end(text)
        })
      })
      onward.on('error', () => response.destroy())
      request.pipe(onward)
    }
  })
  await new Promise(done => between.listen(0, '127.0.0.1', done))

  /** Gives the next order to the page, if it listens. */
  function tell() {
    if (!listener || listener.destroyed || !orders.length) return
    listener.end(JSON.stringify(orders.shift()))
    listener = null
  }

  const home = mkdtempSync(join(tmpdir(), 'webkit-'))
  const browser = spawn('bwrap', command(`http://127.0.0.1:${between.address().port}/`, window, home), { stdio: 'ignore' })
  process.once('exit', () => browser.kill('SIGKILL'))
  let isOpen = true
  const ended = why => {
    isOpen = false
    for (const { fail } of answers.values()) fail(new Error(why))
  }
  const gone = new Promise(done => {
    browser.on('error', error => { ended(`webkit does not start: ${error.message}`); done() })
    browser.on('exit', code => { ended(`webkit has ended with ${code}`); done() })
  })

  const run = code => new Promise((done, fail) => {
    if (!isOpen) return fail(new Error('webkit has ended'))
    const id = ++count
    answers.set(id, { done, fail })
    setTimeout(() => { if (answers.delete(id)) fail(new Error(`no answer within ${ANSWER_MS / 1000} s`)) }, ANSWER_MS).unref()
    orders.push({ id, code })
    tell()
  })
  const close = async () => {
    browser.kill('SIGKILL')
    await gone
    between.close()
    between.closeAllConnections()
    rmSync(home, { recursive: true, force: true })
  }
  try {
    const agent = await run('navigator.userAgent')
    return {
      version: `webkit ${/Version\/(\S+)/.exec(agent)?.[1] ?? agent}`, errors, messages, close,
      state: () => run('window.__thespade?.state() ?? null').catch(() => null),
      send: (...orders) => run(`${JSON.stringify(orders)}.map(order => JSON.parse(window.__thespade.command(JSON.stringify(order))))`),
      sound: () => run('window.__sound'),
      key: (code, isDown) => run(`remote.key('${code}', ${isDown})`),
      pointer: (x, y) => run(`remote.pointer(${x}, ${y})`),
      button: (button, isDown) => run(`remote.button('${button}', ${isDown})`),
      wheel: notches => run(`remote.wheel(${notches})`),
      // The program of KDE for pictures of the screen takes the window in front. This browser has no way of its own. On a busy computer it
      // sometimes gives up and leaves an empty file.
      async picture(file) {
        const take = () => new Promise((done, fail) => {
          execFile('spectacle', ['-b', '-n', '-a', '-o', file], { timeout: 15_000 }, error => (error ? fail(error) : done()))
        })
        await take().catch(take).catch(error => { rmSync(file, { force: true }); throw error })
      },
      async restart() {
        await run('void setTimeout(() => location.reload(), 50)')
        await sleep(1000)
      },
    }
  } catch (error) {
    await close()
    throw error
  }
}
