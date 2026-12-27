// Tries a finished package on a computer that nobody sits at, the way somebody gets it who has just unpacked it: the server has to give out the game, and
// the game in its window has to start, take the Enter key, keep a saved game and end when its window is closed. Nothing in the package is made for tests,
// so the script cannot ask how far the game is: it goes by the clock, and pictures of the whole screen show what there was to see.
//
//   node e2e/tools/try-package.mjs <folder of the package> <folder for the results> [--patience N]
//
// It presses keys and photographs the whole screen: never start it where somebody works. `.github/workflows/try.yml` starts it on the Windows computers
// and the Macs of GitHub. They have no graphics card, so everything is slow there, and Windows shows the warning about that.
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, openSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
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

/** What to press on Windows (number of the key, place on the keyboard) and on a Mac. */
const KEYS = { Enter: { windows: [0x0d, 0x1c], mac: 36 }, Escape: { windows: [0x1b, 0x01], mac: 53 }, KeyW: { windows: [0x57, 0x11], mac: 13 } }

/**
 * What each system calls the programs, and how it is asked for a picture, a key and the end of a program. Every answer is a command with its words.
 * Linux has a trial of its own: `cargo xtask dist`.
 */
export function handsOf(platform, folder) {
  if (platform === 'win32') {
    const windows = (...words) => ['powershell', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(HERE, 'windows.ps1'), ...words.map(String)]
    return {
      game: join(folder, 'thespade.exe'),
      server: join(folder, 'thespade-server.exe'),
      picture: file => windows('picture', file),
      press: (key, hold, id) => windows('press', id, ...KEYS[key].windows, hold),
      close: id => windows('close', id),
    }
  }
  if (platform === 'darwin') {
    const front = id => ['-e', `tell application "System Events" to set frontmost of (first process whose unix id is ${id}) to true`]
    const event = words => ['-e', `tell application "System Events" to ${words}`]
    return {
      game: join(folder, 'TheSpade Adventures.app/Contents/MacOS/thespade'),
      server: join(folder, 'thespade-server'),
      picture: file => ['screencapture', '-x', file],
      press: (key, hold, id) => hold > 0.1
        ? ['osascript', ...front(id), ...event(`key down "${key.at(-1).toLowerCase()}"`), '-e', `delay ${hold}`, ...event(`key up "${key.at(-1).toLowerCase()}"`)]
        : ['osascript', ...front(id), ...event(`key code ${KEYS[key].mac}`)],
      close: id => ['osascript', ...front(id), ...event('keystroke "q" using command down')],
    }
  }
  throw new Error('This is for Windows and macOS. On Linux `cargo xtask dist` tries the package.')
}

/** The size of the saved game, 0 if there is none yet. */
const sizeOf = folder => existsSync(join(folder, 'thespade.db')) ? statSync(join(folder, 'thespade.db')).size : 0

/** Starts the server and asks for the game. Gives the reason why it does not work, or nothing. */
export async function tryServer(program, results, say) {
  const log = openSync(join(results, 'server.txt'), 'w')
  const server = spawn(program, ['--port', String(PORT), '--data', join(results, 'data'), '--config', join(results, 'thespade.toml')],
    { cwd: dirname(program), stdio: ['ignore', log, log], env: { ...process.env, THESPADE_SERVER_BIND: '127.0.0.1' } })
  let failure = null
  server.on('error', error => { failure = `it does not start: ${error.message}` })
  try {
    for (const file of FILES) {
      let answer = null
      for (const end = Date.now() + 30_000; !answer && !failure && Date.now() < end;) {
        answer = await fetch(`http://127.0.0.1:${PORT}/${file}`).catch(() => null)
        if (!answer) await sleep(300)
      }
      if (failure) return failure
      if (!answer) return `no answer for /${file}${server.exitCode === null ? '' : `, and the server has ended with ${server.exitCode}`}`
      const size = (await answer.arrayBuffer()).byteLength
      say(`server: /${file} ${answer.status}, ${size} bytes`)
      if (!answer.ok || size === 0) return `/${file} answers ${answer.status} with ${size} bytes`
    }
    return null
  } finally {
    server.kill('SIGINT')
  }
}

/** Starts the game in its window and goes its way by the clock. Gives everything that went wrong. */
export async function tryGame({ hands: { game: program, picture, press, close }, results, patience, say, way = WAY }) {
  const saved = join(results, 'saved')
  rmSync(saved, { recursive: true, force: true })
  mkdirSync(saved, { recursive: true })
  const log = openSync(join(results, 'game.txt'), 'w')
  const wrong = []
  const act = (command, what) => {
    const { status, stdout, stderr, error } = spawnSync(command[0], command.slice(1), { encoding: 'utf8', timeout: 60_000 })
    if (stdout?.trim()) say(`  ${stdout.trim()}`)
    if (status !== 0) say(`  ${what} failed: ${String(error?.message ?? stderr).trim().slice(0, 300)}`)
    return status === 0
  }
  const begin = Date.now()
  const game = spawn(program, [], { cwd: dirname(program), stdio: ['ignore', log, log], env: { ...process.env, THESPADE_STORAGE_FOLDER: saved, THESPADE_SETTINGS_VOLUME: '0.0' } })
  let end = null
  game.on('exit', (code, signal) => { end ??= { code, signal, after: Math.round((Date.now() - begin) / 1000) } })
  game.on('error', error => { end ??= { code: null, signal: error.message, after: 0 } })
  const told = ({ code, signal }) => code === null ? `by ${signal}` : `with exit code ${code}`
  for (const [i, { name, after, key, hold = 0.09 }] of way.entries()) {
    for (const until = Date.now() + after * 1000 * patience; !end && Date.now() < until;) await sleep(Math.min(200, after * 100))
    act(picture(join(results, `${String(i + 1).padStart(2, '0')}-${name}.png`)), 'the picture')
    say(`game: ${name} after ${Math.round((Date.now() - begin) / 1000)} s${end ? ', but it has ended' : ''}, saved: ${sizeOf(saved)} bytes`)
    if (end) {
      wrong.push(`the game ended by itself after ${end.after} s ${told(end)}`)
      return wrong
    }
    if (key) act(press(key, hold, game.pid), key)
  }
  act(close(game.pid), 'closing the window')
  for (const until = Date.now() + 30_000 * patience; !end && Date.now() < until;) await sleep(200)
  if (!end) {
    wrong.push('the game does not end when its window is closed')
    game.kill('SIGKILL')
  } else {
    say(`game: closed, it ended ${told(end)}`)
    if (end.code !== 0) wrong.push(`the game ended ${told(end)} when its window was closed`)
  }
  if (!sizeOf(saved)) wrong.push('the game has saved nothing: it did not get as far as the forest, or the keys did not reach it')
  const said = stripVTControlCharacters(readFileSync(join(results, 'game.txt'), 'utf8')).split(/\r?\n/)
  for (const fault of [...said.filter(line => line.includes('panicked at')), ...complaintsOf(said).faults]) wrong.push(`the game reports: ${fault.slice(0, 300)}`)
  return wrong
}

async function main() {
  const { values, positionals } = parseArgs({ allowPositionals: true, options: { patience: { type: 'string', default: '1' } } })
  if (positionals.length !== 2 || !(Number(values.patience) > 0)) throw new Error('Usage: node e2e/tools/try-package.mjs <folder of the package> <folder for the results> [--patience N]')
  const [folder, results] = positionals.map(path => resolve(path))
  mkdirSync(results, { recursive: true })
  const begin = Date.now()
  const say = text => console.log(`[${String(Math.round((Date.now() - begin) / 1000)).padStart(4)} s] ${text}`)
  const hands = handsOf(process.platform, folder)
  const failure = await tryServer(hands.server, results, say)
  const wrong = [...failure ? [`the server: ${failure}`] : [], ...await tryGame({ hands, results, patience: Number(values.patience), say })]
  for (const file of ['server.txt', 'game.txt']) console.log(`\n-- ${file}\n${readFileSync(join(results, file), 'utf8').slice(-3000)}`)
  writeFileSync(join(results, 'report.json'), JSON.stringify({ system: process.platform, wrong }, null, 2))
  console.log(wrong.length ? `\nWRONG:\n  ${wrong.join('\n  ')}` : '\nThe package works on this computer.')
  process.exitCode = wrong.length ? 1 : 0
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) await main()
