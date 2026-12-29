// Tries a finished package on a computer that nobody sits at, the way somebody gets it who has just unpacked it: the server has to give out the game, the
// game in its window has to start, take the Enter key, keep a saved game and end when its window is closed, and the browser that belongs to the system
// (Edge, Safari) has to come as far with the page of the server. Nothing in the package is made for tests, so the script cannot ask how far the game is: it
// goes by the clock, and pictures of the whole screen show what there was to see.
//
//   node e2e/tools/try-package.mjs <folder of the package> <folder for the results> [--patience N] [--app <app for the Mac App Store>]
//
// With `--app` only that app is started, which lives in a sandbox (`cargo xtask mac-store`). The package gives the server that looks into the saved game.
//
// It presses keys and photographs the whole screen: never start it where somebody works. `.github/workflows/try.yml` starts it on the Windows computers
// and the Macs of GitHub. They have no graphics card, so everything is slow there, and Windows shows the warning about that.
import { spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { parseArgs, stripVTControlCharacters } from 'node:util'
import { complaintsOf } from '../play/helpers.mjs'

const HERE = dirname(fileURLToPath(import.meta.url))
const PORT = 18083
/** What a browser needs before anything else, and the saved game. */
const FILES = ['', 'boot.js', 'gl/thespade.js', 'gl/thespade_bg.wasm', 'assets/data/hero.ron', 'api/health']

/**
 * The way into the forest: after so many seconds a picture is taken, and then a key is pressed. The first Enter closes the warning of a computer without a graphics
 * card, or leaves the title if there is none. One Enter too many does no harm: in the forest it is a blow at the air.
 */
export const WAY = [
  { name: 'start', after: 15 },
  { name: 'title', after: 75, key: 'Enter' },
  { name: 'title-again', after: 10, key: 'Enter' },
  { name: 'menu', after: 15, key: 'Enter' },
  { name: 'heroes', after: 20, key: 'Enter' },
  { name: 'difficulty', after: 10, key: 'Enter' },
  { name: 'way-into-the-forest', after: 20 },
  { name: 'forest', after: 60, key: 'KeyW', hold: 4 },
  { name: 'run', after: 5, key: 'Escape' },
  { name: 'pause', after: 15 },
]

/**
 * In a browser the page itself asks whether to go on without a graphics card, and there Enter means *Try again*: Tab leads to *Play anyway*. Where the page
 * has nothing to ask, Tab does nothing, and Enter leaves the title a little earlier.
 */
export const WAY_IN_A_BROWSER = [{ name: 'page', after: 15, key: 'Tab' }, { name: 'answer', after: 1, key: 'Enter' }, ...WAY.slice(1)]

/**
 * Safari gives its first keys to the address: *Enter* opens the page again there, until somebody has clicked into it. As Safari is delivered, Tab does not lead to buttons, so
 * nobody presses it here. The Macs of GitHub have a graphics chip, so the page has nothing to ask. At the end Cmd+Q quits Safari, which tells the page nothing: the server
 * only has the game if that has stored itself before.
 */
export const WAY_IN_SAFARI = [{ name: 'page', after: 15, hasClick: true }, ...WAY.slice(1)]

/** What to press on Windows (number of the key, place on the keyboard) and on a Mac. */
const KEYS = { Enter: { windows: [0x0d, 0x1c], mac: 36 }, Tab: { windows: [0x09, 0x0f], mac: 48 }, Escape: { windows: [0x1b, 0x01], mac: 53 }, KeyW: { windows: [0x57, 0x11], mac: 13 } }

/** Clicks with the real mouse of a Mac into the middle of a window that begins in the upper left corner of the screen, as Safari's does there. */
const clickOnAMac = id => `
  ObjC.import('CoreGraphics')
  Application('System Events').processes.whose({ unixId: ${id} })[0].frontmost = true
  delay(0.5)
  for (const kind of [$.kCGEventMouseMoved, $.kCGEventLeftMouseDown, $.kCGEventLeftMouseUp]) {
    $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateMouseEvent($(), kind, { x: 512, y: 440 }, $.kCGMouseButtonLeft))
    delay(0.1)
  }`

/**
 * What each system calls the programs, and how it is asked for a picture, a key and the end of a program. Every answer is a command with its words.
 * `safari` is the browser of a Mac: its own, or the next one, *Safari Technology Preview*. `app` is the app for the Mac App Store, which gets a home of its own from macOS. Linux
 * has a trial of its own: `cargo xtask dist`.
 */
export function handsOf(platform, folder, { safari = 'Safari', app } = {}) {
  if (platform === 'win32') {
    const windows = (...words) => ['powershell', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(HERE, 'windows.ps1'), ...words.map(String)]
    return {
      game: join(folder, 'thespade.exe'),
      server: join(folder, 'thespade-server.exe'),
      picture: file => windows('picture', file),
      press: (key, hold, id) => windows('press', id, ...KEYS[key].windows, hold),
      close: id => windows('close', id),
      // With a profile of its own it is a new process, and no page of a first start stands before the game.
      browse: (url, profile) => [join(process.env['ProgramFiles(x86)'] ?? 'C:/Program Files (x86)', 'Microsoft/Edge/Application/msedge.exe'),
        `--user-data-dir=${profile}`, '--no-first-run', '--no-default-browser-check', '--new-window', url],
    }
  }
  if (platform === 'darwin') {
    const front = id => ['-e', `tell application "System Events" to set frontmost of (first process whose unix id is ${id}) to true`]
    const event = words => ['-e', `tell application "System Events" to ${words}`]
    const bundle = app ?? join(folder, 'TheSpade Adventures.app')
    return {
      game: join(bundle, 'Contents/MacOS/thespade'),
      home: app && join(homedir(), 'Library/Containers/thespade.adventures/Data'),
      server: join(folder, 'thespade-server'),
      picture: file => ['screencapture', '-x', file],
      press: (key, hold, id) => hold > 0.1
        ? ['osascript', ...front(id), ...event(`key down "${key.at(-1).toLowerCase()}"`), '-e', `delay ${hold}`, ...event(`key up "${key.at(-1).toLowerCase()}"`)]
        : ['osascript', ...front(id), ...event(`key code ${KEYS[key].mac}`)],
      click: id => ['osascript', '-l', 'JavaScript', '-e', clickOnAMac(id)],
      close: id => ['osascript', ...front(id), ...event('keystroke "q" using command down')],
      browse: url => ['open', '-a', safari, url],
      wayInABrowser: WAY_IN_SAFARI,
      // `open` only passes the wish on.
      browser: ['pgrep', '-f', `/${safari}.app/Contents/MacOS/${safari}`],
      signatures: [bundle, join(folder, 'thespade-server')].map(program => ['codesign', '--verify', '--strict', '--verbose=2', program]),
    }
  }
  throw new Error('This is for Windows and macOS. On Linux `cargo xtask dist` tries the package.')
}

/**
 * Whether everything in the package is as it was signed. If not, a Mac calls the app that somebody has downloaded damaged and offers nothing but the bin.
 * Files that come over any other way start all the same, so only this tells it.
 */
export function trySignatures({ hands: { signatures = [] }, say }) {
  return signatures.flatMap(([command, ...words]) => {
    const { status, stderr, error } = spawnSync(command, words, { encoding: 'utf8' })
    const answer = String(error?.message ?? stderr).trim().replaceAll('\n', ', ')
    say(`signature: ${answer}`)
    return status === 0 ? [] : [`the signature: ${answer}`]
  })
}

/** Starts the server and asks for the game. Gives the reason why it does not work, or nothing, and what stops the server. */
export async function startServer({ program, results, data, say, port = PORT }) {
  const log = openSync(join(results, 'server.txt'), 'a')
  const server = spawn(program, ['--port', String(port), '--data', data, '--config', join(results, 'thespade.toml')],
    { cwd: dirname(program), stdio: ['ignore', log, log], env: { ...process.env, THESPADE_SERVER_BIND: '127.0.0.1' } })
  let failure = null
  server.on('error', error => { failure = `it does not start: ${error.message}` })
  // The next one wants the same port.
  const stop = async () => {
    if (failure || server.exitCode !== null || server.signalCode) return
    const over = once(server, 'exit')
    server.kill('SIGINT')
    await Promise.race([over, sleep(10_000, null, { ref: false })])
    server.kill('SIGKILL')
  }
  for (const file of FILES) {
    let answer = null
    for (const end = Date.now() + 30_000; !answer && !failure && Date.now() < end;) {
      answer = await fetch(`http://127.0.0.1:${port}/${file}`).catch(() => null)
      if (!answer) await sleep(300)
    }
    if (failure) return { failure, stop }
    if (!answer) return { failure: `no answer for /${file}${server.exitCode === null ? '' : `, and the server has ended with ${server.exitCode}`}`, stop }
    const size = (await answer.arrayBuffer()).byteLength
    say(`server: /${file} ${answer.status}, ${size} bytes`)
    if (!answer.ok || size === 0) return { failure: `/${file} answers ${answer.status} with ${size} bytes`, stop }
  }
  return { failure: null, stop }
}

/** Whether the server has a saved game. Options alone are none, although they lie in the same file. */
const hasGame = port => fetch(`http://127.0.0.1:${port}/api/save`).then(answer => answer.status === 200, () => false)

/** Bytes for each pixel in a picture of the screen. */
const LITTLE = 0.5

/** Whether there is something to see. A PNG file loses nothing: a forest fills it, and a page of one colour or a page with a few words does not. */
export function isRich(file) {
  const picture = readFileSync(file)
  return picture.length > 24 && picture.length / (picture.readUInt32BE(16) * picture.readUInt32BE(20)) > LITTLE
}

/** Does what the hands name, a command with its words or a function. Whatever fails is said and does not end the trial: the pictures and the saved game tell whether it mattered. */
async function act(deed, what, say) {
  if (typeof deed === 'function') return deed().catch(error => say(`  ${what} failed: ${error.message}`))
  const { status, stdout, stderr, error } = spawnSync(deed[0], deed.slice(1), { encoding: 'utf8', timeout: 60_000 })
  if (stdout?.trim()) say(`  ${stdout.trim()}`)
  if (status !== 0) say(`  ${what} failed: ${String(error?.message ?? stderr).trim().slice(0, 300)}`)
}

/** Goes the way by the clock: waits, takes a picture, clicks where that is needed, presses the key. Stops as soon as the game has ended by itself. Gives what was wrong with the pictures. */
export async function follow({ way, name: who, id, hands: { picture, press, click }, results, patience, say, hasEnded = () => false }) {
  const begin = Date.now()
  const wrong = []
  for (const [i, { name, after, hasClick, key, hold = 0.09 }] of way.entries()) {
    for (const until = Date.now() + after * 1000 * patience; !hasEnded() && Date.now() < until;) await sleep(Math.min(200, after * 100))
    const file = join(results, `${who}-${String(i + 1).padStart(2, '0')}-${name}.png`)
    await act(picture(file), 'the picture', say)
    const isSeen = existsSync(file) && isRich(file)
    say(`${who}: ${name} after ${Math.round((Date.now() - begin) / 1000)} s${hasEnded() ? ', but it has ended' : isSeen ? '' : ', there is little to see'}`)
    if (hasEnded()) return wrong
    // It may be played, heard and saved behind a black page.
    if (name === 'forest' && !isSeen) wrong.push(`the forest cannot be seen (${who})`)
    if (hasClick && click) await act(click(id), 'the click', say)
    if (key) await act(press(key, hold, id), key, say)
  }
  return wrong
}

/** Nobody has played here yet. */
function empty(folder) {
  rmSync(folder, { recursive: true, force: true })
  mkdirSync(folder, { recursive: true })
  return folder
}

const NOTHING_SAVED = 'has saved nothing: it did not get as far as the forest, or the keys did not reach it'

/** Starts the game in its window and goes its way. Gives everything that went wrong. In a sandbox nobody tells it where to save: whether it finds a place there is what counts. */
export async function tryGame({ hands, results, patience, say, way = WAY, port = PORT }) {
  const saved = empty(join(results, 'saved'))
  const log = openSync(join(results, 'game.txt'), 'w')
  const begin = Date.now()
  const env = { ...process.env, ...hands.home ? {} : { THESPADE_STORAGE_FOLDER: saved }, THESPADE_SETTINGS_VOLUME: '0.0' }
  const game = spawn(hands.game, [], { cwd: dirname(hands.game), stdio: ['ignore', log, log], env })
  let end = null
  game.on('exit', (code, signal) => { end ??= { code, signal, after: Math.round((Date.now() - begin) / 1000) } })
  game.on('error', error => { end ??= { code: null, signal: error.message, after: 0 } })
  const told = ({ code, signal }) => code === null ? `by ${signal}` : `with exit code ${code}`
  const wrong = await follow({ way, name: 'game', id: game.pid, hands, results, patience, say, hasEnded: () => Boolean(end) })
  if (end) return [`the game ended by itself after ${end.after} s ${told(end)}`]
  await act(hands.close(game.pid), 'closing the window', say)
  for (const until = Date.now() + 30_000 * patience; !end && Date.now() < until;) await sleep(200)
  if (!end) {
    wrong.push('the game does not end when its window is closed')
    game.kill('SIGKILL')
  } else {
    say(`game: closed, it ended ${told(end)}`)
    if (end.code !== 0) wrong.push(`the game ended ${told(end)} when its window was closed`)
  }
  // A Mac may ask before it shows the home of one app to another, and nobody is there to answer.
  if (hands.home) await act(['cp', '-R', `${join(hands.home, 'Library/Application Support/TheSpade Adventures')}/.`, saved], 'looking into the sandbox', say)
  // The server can read what the game in its window has written.
  const { failure, stop } = await startServer({ program: hands.server, results, data: saved, say: () => {}, port })
  if (failure) wrong.push(`the server with the folder of the game: ${failure}`)
  else if (!await hasGame(port)) wrong.push(`the game ${NOTHING_SAVED}`)
  await stop()
  const said = stripVTControlCharacters(readFileSync(join(results, 'game.txt'), 'utf8')).split(/\r?\n/)
  for (const fault of [...said.filter(line => line.includes('panicked at')), ...complaintsOf(said).faults]) wrong.push(`the game reports: ${fault.slice(0, 300)}`)
  return wrong
}

/** Opens the page of the server in the browser of the system and goes the same way there. */
export async function tryBrowser({ hands, results, patience, say, way = hands.wayInABrowser ?? WAY_IN_A_BROWSER, port = PORT }) {
  const saved = empty(join(results, 'browser-data'))
  const { failure, stop } = await startServer({ program: hands.server, results, data: saved, say, port })
  // Nobody wants to keep the hundreds of files that a browser makes for itself.
  const profile = mkdtempSync(join(tmpdir(), 'thespade-try-'))
  try {
    if (failure) return [`the server: ${failure}`]
    const [program, ...words] = hands.browse(`http://127.0.0.1:${port}/`, profile)
    const opened = spawn(program, words, { stdio: 'ignore' })
    let id = opened.pid
    let missing = null
    opened.on('error', error => { missing = error.message })
    for (const end = Date.now() + 30_000; hands.browser && Date.now() < end;) {
      id = Number(spawnSync(hands.browser[0], hands.browser.slice(1), { encoding: 'utf8' }).stdout?.split('\n')[0])
      if (id) break
      await sleep(300)
    }
    await sleep(100)
    if (missing || !id) return [`the browser does not start${missing ? `: ${missing}` : ''}`]
    const wrong = await follow({ way, name: 'browser', id, hands, results, patience, say })
    await act(hands.close(id), 'closing the browser', say)
    // A page that is closed hands its game over in the last moment.
    let isSaved = await hasGame(port)
    for (const end = Date.now() + 30_000 * patience; !isSaved && Date.now() < end; isSaved = await hasGame(port)) await sleep(300)
    say(`browser: closed, the server has ${isSaved ? 'the' : 'no'} game`)
    return isSaved ? wrong : [...wrong, `the game in the browser ${NOTHING_SAVED}`]
  } finally {
    await stop()
    try {
      rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 })
    } catch (error) {
      say(`the profile of the browser stays: ${error.message}`)
    }
  }
}

async function main() {
  const { values, positionals } = parseArgs({ allowPositionals: true, options: { patience: { type: 'string', default: '1' }, safari: { type: 'string' }, app: { type: 'string' } } })
  if (positionals.length !== 2 || !(Number(values.patience) > 0)) {
    throw new Error('Usage: node e2e/tools/try-package.mjs <folder of the package> <folder for the results> [--patience N] [--safari "Safari Technology Preview"] [--app <app for the Mac App Store>]')
  }
  const [folder, results] = positionals.map(path => resolve(path))
  mkdirSync(results, { recursive: true })
  rmSync(join(results, 'server.txt'), { force: true })
  const begin = Date.now()
  const say = text => console.log(`[${String(Math.round((Date.now() - begin) / 1000)).padStart(4)} s] ${text}`)
  const hands = handsOf(process.platform, folder, { safari: values.safari, app: values.app && resolve(values.app) })
  const damaged = trySignatures({ hands, say })
  const { failure, stop } = await startServer({ program: hands.server, results, data: empty(join(results, 'data')), say })
  await stop()
  const trial = { hands, results, patience: Number(values.patience), say }
  const wrong = [...damaged, ...failure ? [`the server: ${failure}`] : [], ...await tryGame(trial), ...failure || values.app ? [] : await tryBrowser(trial)]
  for (const file of ['server.txt', 'game.txt']) console.log(`\n-- ${file}\n${readFileSync(join(results, file), 'utf8').slice(-3000)}`)
  writeFileSync(join(results, 'report.json'), JSON.stringify({ system: process.platform, wrong }, null, 2))
  console.log(wrong.length ? `\nWRONG:\n  ${wrong.join('\n  ')}` : `\nThe ${values.app ? 'app' : 'package'} works on this computer.`)
  process.exitCode = wrong.length ? 1 : 0
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) await main()
