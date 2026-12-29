// Looks into browsers of a computer that nobody here has, after a trial there (try-package.mjs) has shown that the game cannot be seen: what does the game draw,
// what does the browser show, and what does it complain about?
//
//   node e2e/tools/witness.mjs <folder of the package> <folder for the results> [--in safari,preview,chrome,iphone] [--patience N] [--play MINUTES]
//
// `preview` is Safari Technology Preview, the next Safari. It has to be there already: `brew install --cask safari-technology-preview`.
//
// It stands between the browser and the server of the package and puts a script into the page (witness/page.js), so the browser needs no preparation. First comes a page
// with a few words, then one with a canvas and one with canvases of every kind (witness/plain.html): if they cannot be seen, it is not the game. Then comes the game: every call
// of a frame with its errors, and the way into the forest by keys, with pictures of what lies on the canvas, whatever the screen shows. As long as the screen shows nothing, it tries
// whatever might help: another place on the page, a copy, another kind of canvas.
//
// `.github/workflows/try.yml` starts it on the Macs of GitHub. It photographs the whole screen: never start it where somebody works.
import { spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { appendFileSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { createServer, request as ask } from 'node:http'
import { homedir, tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { pathToFileURL } from 'node:url'
import { parseArgs } from 'node:util'
import { toPng } from './png.mjs'
import { WAY, follow, handsOf, isRich, startServer } from './try-package.mjs'

const HERE = join(import.meta.dirname, 'witness')
const OWN = { '/witness/page.js': ['page.js', 'text/javascript'], '/plain': ['plain.html', 'text/html; charset=utf-8'] }
const SCRIPT = '<script src="/witness/page.js"></script>'

/** Pages without the game: only words, one canvas, and canvases of every kind. */
const PLAIN = [{ name: 'words', only: '^$' }, { name: 'canvas', only: '^webgl2, red' }, { name: 'plain', only: '' }]
/** The page says when the title is there, so nobody has to wait for it. */
const WAY_ON = [{ ...WAY[1], after: 2, hasClick: true }, ...WAY.slice(2)]
/** What to try with the page as it is, if the game cannot be seen: `helps` in witness/page.js. */
const HELPS = ['lifted', 'alone', 'copied']
/** After that the game starts again, with other options for its canvas. */
const VARIANTS = [
  { name: 'game' },
  { name: 'opaque', canvas: { alpha: false } },
  { name: 'kept', canvas: { preserveDrawingBuffer: true } },
]

/**
 * Passes everything on to the server at `onward`, with the script in every page. `order` gives an order to the page that is open and waits for its answer. What the pages
 * say goes to said.txt, and long answers to files of their own.
 */
export async function startWitness({ onward, results }) {
  const orders = []
  const answers = new Map()
  let listener = null
  let gone = null
  let count = 0
  const tell = () => {
    if (!listener || listener.response.destroyed || !orders.length) return
    const order = orders.shift()
    listener.response.end(JSON.stringify(order))
    // From now on this page is on its way out, and what it says about itself does not count.
    if (order.name === 'go') gone = listener.page
    listener = null
    if (order.name === 'go') answers.get(order.id)?.done()
  }
  const heard = {
    said: ({ at, level, text }) => appendFileSync(join(results, 'said.txt'), `${String(at).padStart(7)} ${level}: ${text}\n`),
    traced: found => writeFileSync(join(results, `trace-${++count}.json`), JSON.stringify(found, null, 1)),
    done: ({ id, value, error }) => (error ? answers.get(id)?.fail(new Error(error)) : answers.get(id)?.done(value)),
  }
  const server = createServer((request, response) => {
    const { pathname, searchParams } = new URL(request.url, onward)
    const own = OWN[pathname]
    if (own) {
      const text = readFileSync(join(HERE, own[0]), 'utf8')
      return response.writeHead(200, { 'content-type': own[1], 'cache-control': 'no-store' }).end(pathname === '/plain' ? text.replace('<style>', `${SCRIPT}<style>`) : text)
    }
    if (pathname === '/witness/next') {
      if (searchParams.get('page') === gone) return
      listener = { response, page: searchParams.get('page') }
      return tell()
    }
    const use = pathname.startsWith('/witness/') && heard[pathname.slice('/witness/'.length)]
    if (use) {
      let text = ''
      return request.setEncoding('utf8').on('data', part => { text += part }).on('end', () => { use(JSON.parse(text)); response.end() })
    }
    const isPage = pathname === '/'
    const { host, connection, 'accept-encoding': encoding, origin, ...headers } = request.headers
    if (!isPage && encoding) headers['accept-encoding'] = encoding
    const passed = ask(new URL(request.url, onward), { method: request.method, headers }, answer => {
      if (!isPage) return answer.pipe(response.writeHead(answer.statusCode, answer.headers))
      const { 'content-security-policy': policy, 'content-length': length, etag, ...rest } = answer.headers
      let text = ''
      answer.setEncoding('utf8').on('data', part => { text += part })
        .on('end', () => response.writeHead(answer.statusCode, { ...rest, 'cache-control': 'no-store' }).end(text.replace('<head>', `<head>${SCRIPT}`)))
    })
    passed.on('error', () => response.destroy())
    request.pipe(passed)
  })
  await new Promise(done => server.listen(0, '127.0.0.1', done))
  let id = 0
  const order = (name, word, limitMs = 60_000) => new Promise((done, fail) => {
    const number = ++id
    const settle = use => value => { if (answers.delete(number)) { clearTimeout(timer); use(value) } }
    const timer = setTimeout(() => {
      orders.splice(0, orders.length, ...orders.filter(({ id }) => id !== number))
      if (answers.delete(number)) fail(new Error(`the page does not answer to ${name}`))
    }, limitMs)
    answers.set(number, { done: settle(done), fail: settle(fail) })
    orders.push({ id: number, name, word })
    tell()
  })
  const stop = () => { server.close(); server.closeAllConnections() }
  return { address: `http://127.0.0.1:${server.address().port}`, order, stop }
}

/** Asks until the page that is open says that it is as far. */
async function waitFor(order, isThere, limitMs) {
  let state = null
  for (const end = Date.now() + limitMs; Date.now() < end;) {
    state = await order('state', null, 20_000).catch(() => state)
    if (state && isThere(state)) return state
    // A computer without a graphics card: the page asks whether to go on all the same.
    if (state?.boot?.choice?.messages?.length) await order('goOn', null, 5000).catch(() => {})
    await sleep(500)
  }
  throw new Error(`not there after ${limitMs / 1000} s: ${JSON.stringify(state)?.slice(0, 300)}`)
}

/** A walk with some fighting: keys, and for how many seconds each is held. */
const WALK = [['KeyW', 3], ['KeyD', 0.6], ['KeyW', 2], ['Enter', 0.2], ['Space', 0.2], ['Enter', 0.2], ['KeyA', 0.4], ['KeyW', 3], ['Tab', 0.2], ['KeyS', 1], ['ShiftLeft', 0.2]]

/** Plays on for some minutes with keys that the page presses itself. Gives what is wrong, or nothing. */
export async function playOn({ order, minutes, say, now = Date.now }) {
  const begin = now()
  let [from, last] = [begin, await order('state')]
  // The way ends on the page of the pause.
  await order('press', { key: 'Escape', hold: 0.1 })
  for (let n = 0; ; n++) {
    const [key, hold] = WALK[n % WALK.length]
    await order('press', { key, hold })
    const at = now()
    const isOver = at - begin >= minutes * 60_000
    if (at - from < 30_000 && !isOver) continue
    const state = await order('state')
    const played = `${((at - begin) / 60_000).toFixed(1)} min of play`
    if (state.boot?.failure) return `the game has ended within ${played}: ${state.boot.failure}`
    if (state.presents === last.presents) return `no picture for half a minute after ${played}`
    say(`  after ${played}: ${Math.round((state.presents - last.presents) / (at - from) * 1000)} pictures a second, ${state.unfinished} batches unfinished, the program has ${state.memoryMb} MB`)
    if (isOver) return ''
    ;[from, last] = [at, state]
  }
}

/**
 * Opens a browser and looks at the plain pages and at the game. Says what can be seen, and gives the names of what cannot. `picture` photographs the screen, `click` clicks into the
 * page and `press` presses a key as the hands of try-package.mjs do. If the key does not reach the page, or without `press`, the script in the page presses it.
 */
export async function lookInto({ name: browser, open, picture, press, click, way = WAY_ON, witness: { address, order }, results, patience, play = 0, say }) {
  // Impatience shortens the waiting. An answer always gets its time, because the computer may be busy.
  const atMost = ms => Math.max(ms * patience, 5000)
  const keep = (name, data) => writeFileSync(join(results, `${browser}-${name}.json`), JSON.stringify(data, null, 1))
  const photograph = async name => {
    const file = join(results, `${browser}-${name}-screen.png`)
    // Now and then a Mac without a real screen has no picture to give ("could not create image from display"), and a moment later it has.
    for (let left = 2; ; left--) {
      try {
        await picture(file)
        return isRich(file)
      } catch (error) {
        if (!left) throw error
        say(`${browser}: ${name} once more: ${error.message}`)
        await sleep(3000 * patience)
      }
    }
  }
  /** What the game has drawn, whatever the screen shows. A canvas gives its lowest row first. */
  const see = async file => {
    const { pixels, ...seen } = await order('see', null, atMost(60_000))
    const [width, height] = seen.canvas
    const [rows, line] = [Buffer.from(pixels, 'base64'), width * 4]
    writeFileSync(file, toPng(width, height, Buffer.concat(Array.from({ length: height }, (_, y) => rows.subarray((height - 1 - y) * line, (height - y) * line)))))
    return seen
  }
  /** Presses a key from outside, and once more in the page if it has not arrived there. A busy browser takes its time: a key that came twice would open the pause and close it again. */
  const pressSurely = (key, hold) => async () => {
    const state = () => order('state', null, atMost(20_000))
    const { keys: before = [] } = await state()
    if (press) await press(key, hold)()
    let now = await state()
    for (let looks = 1; looks < 8 && !(now.keys?.length > before.length); looks++) {
      await sleep(500 * patience)
      now = await state()
    }
    if (now.keys?.length > before.length) return
    const { hasFocus, active } = now
    say(`  ${key} does not reach the page (${hasFocus ? 'it has' : 'it does not have'} the focus, in it ${active || 'nothing'}): the page presses it itself`)
    await order('press', { key, hold }, atMost(60_000))
  }
  /** Beside every picture of the way: how much waits to be drawn, how much memory the program has, and whether it has given up. */
  const seeSurely = file => async () => {
    try { await see(file) } finally {
      const { presents, unfinished, memoryMb, boot } = await order('state', null, atMost(20_000))
      say(`  ${presents} pictures, ${unfinished} batches unfinished, the program has ${memoryMb} MB${boot?.failure ? `, and it has ended: ${boot.failure}` : ''}`)
    }
  }
  const unseen = []
  let plain = null
  for (const { name, only } of PLAIN) {
    const page = `/plain?only=${encodeURIComponent(only)}`
    if (plain) await order('go', page)
    else await open(`${address}${page}`)
    plain = await waitFor(order, state => state.plain?.count > 3, atMost(60_000))
    await sleep(4000 * patience)
    await photograph(name)
  }
  keep('plain', plain)
  say(`${browser}: plain canvases hold ${plain.plain.kinds.map(({ name, pixel, error }) => `${name} ${pixel ?? ''} ${error || ''}`.trim()).join('; ')}`)
  for (const { name, canvas } of VARIANTS) {
    const from = Date.now()
    await order('go', `/${canvas ? `?canvas=${encodeURIComponent(JSON.stringify(canvas))}` : ''}`)
    const state = await waitFor(order, ({ hasCanvas, ready, boot }) => hasCanvas && (ready || boot?.failure), atMost(240_000)).catch(error => ({ late: error.message }))
    say(`${browser}: ${name} ${state.late ?? (state.boot.failure ? `fails: ${state.boot.failure}` : `ready after ${Math.round((Date.now() - from) / 1000)} s`)}`)
    await sleep(8000 * patience)
    const isSeen = await photograph(name)
    try {
      const seen = await see(join(results, `${browser}-${name}-canvas.png`))
      keep(name, seen)
      say(`${browser}: ${name} has drawn ${seen.presents} pictures on ${seen.canvas}, the last one with the colours ${JSON.stringify(seen.colours)}; the screen shows ${isSeen ? 'something' : 'nothing'}`)
      if (name === VARIANTS[0].name) {
        await order('trace', null, atMost(60_000))
        // The next picture ends it, and every call of it is asked for its error.
        await sleep(15_000 * patience)
        const hands = { picture: seeSurely, press: pressSurely, click }
        for (const fault of await follow({ way, name: `${browser}-way`, hands, results, patience, say })) say(`${browser}: ${fault}`)
        const { keys } = await order('state')
        say(`${browser}: keys in the page: ${keys}`)
        const fault = play && await playOn({ order, minutes: play, say })
        if (play) say(`${browser}: ${fault || `played on for ${play} min without a fault`}`)
        if (fault) unseen.push('play')
      }
    } catch (error) {
      say(`${browser}: ${name} ${error.message}`)
    }
    if (isSeen) break
    unseen.push(name)
    for (const help of name === VARIANTS[0].name ? HELPS : []) {
      await order('help', help).catch(error => say(`${browser}: ${help} ${error.message}`))
      await sleep(4000 * patience)
      say(`${browser}: ${help}, the screen shows ${await photograph(help) ? 'something' : 'nothing'}`)
    }
  }
  // The next browser gets the graphics card and the memory for itself. A page that is closed hands its game over in the last moment.
  await order('go', 'about:blank')
  await sleep(3000 * patience)
  const { status } = await fetch(`${address}/api/save`)
  say(`${browser}: closed, the server has ${status === 200 ? 'the' : 'no'} game`)
  return unseen
}

function run([program, ...words], timeout = 60_000) {
  const { status, stdout, stderr, error } = spawnSync(program, words, { encoding: 'utf8', timeout })
  if (status !== 0) throw new Error(`${program} ${words.slice(0, 3).join(' ')}: ${String(error?.message ?? stderr).trim().slice(0, 300)}`)
  return stdout
}

const firstOf = words => Number(run(words).split('\n')[0])
const processOf = name => firstOf(['pgrep', '-x', name])

/** What `hands` names, a command with its words, as something that can be done. */
const doing = words => async () => { run(words) }

/** Safari or the next one, whichever the hands of a Mac know. */
const inSafari = hands => ({
  open: url => run(hands.browse(url)), picture: file => run(hands.picture(file)),
  press: (key, hold) => doing(hands.press(key, hold, firstOf(hands.browser))), click: () => hands.click(firstOf(hands.browser)),
})

/** How each browser is opened, photographed and played. */
const BROWSERS = {
  safari: inSafari,
  preview: (hands, profile, folder) => inSafari(handsOf('darwin', folder, { safari: 'Safari Technology Preview' })),
  chrome(hands, profile) {
    const program = process.platform === 'darwin' ? ['open', '-na', 'Google Chrome', '--args'] : ['google-chrome']
    // Without the pretended keychain it asks for the password of the real one before it opens any page.
    const words = ['--no-first-run', '--no-default-browser-check', '--mute-audio', '--use-mock-keychain', '--password-store=basic', `--user-data-dir=${profile}`, '--new-window']
    return {
      async open(url) {
        const browser = spawn(program[0], [...program.slice(1), ...words, url], { stdio: 'ignore', detached: true })
        browser.unref()
        await once(browser, 'spawn')
      },
      picture: file => run(hands.picture(file)),
      press: hands.press && ((key, hold) => doing(hands.press(key, hold, processOf('Google Chrome')))),
    }
  },
  iphone() {
    const { devices } = JSON.parse(run(['xcrun', 'simctl', 'list', 'devices', 'available', '-j']))
    const phones = Object.values(devices).flat().filter(({ name }) => /^iPhone \d+ Pro$/.test(name))
    const { udid } = phones.at(-1)
    run(['xcrun', 'simctl', 'bootstatus', udid, '-b'], 400_000)
    // The game wants a phone that lies on its side.
    run(['open', '-a', 'Simulator', '--args', '-CurrentDeviceUDID', udid])
    spawnSync('sleep', ['8'])
    run(['osascript', '-e', 'tell application "Simulator" to activate', '-e', 'delay 1', '-e', 'tell application "System Events" to key code 124 using command down'])
    return { open: url => run(['xcrun', 'simctl', 'openurl', udid, url], 120_000), picture: file => run(['xcrun', 'simctl', 'io', udid, 'screenshot', file], 300_000) }
  },
}

async function main() {
  const { values, positionals } = parseArgs({ allowPositionals: true, options: { in: { type: 'string', default: 'safari' }, patience: { type: 'string', default: '1' }, play: { type: 'string', default: '0' } } })
  const browsers = values.in.split(',')
  if (positionals.length !== 2 || browsers.some(name => !BROWSERS[name])) throw new Error(`Usage: node e2e/tools/witness.mjs <package> <results> [--in ${Object.keys(BROWSERS)}] [--patience N] [--play MINUTES]`)
  const [folder, results] = positionals.map(path => resolve(path))
  mkdirSync(results, { recursive: true })
  const begin = Date.now()
  const say = text => console.log(`[${String(Math.round((Date.now() - begin) / 1000)).padStart(4)} s] ${text}`)
  const hands = process.platform === 'linux'
    ? { server: join(folder, 'thespade-server'), picture: file => ['spectacle', '-b', '-n', '-f', '-o', file] }
    : handsOf(process.platform, folder)
  const port = 18084
  for (const name of browsers) {
    // Every browser begins a game of its own.
    const data = mkdtempSync(join(tmpdir(), 'thespade-witness-'))
    const { failure, stop } = await startServer({ program: hands.server, results, data: join(data, 'saved'), say: () => {}, port })
    const witness = await startWitness({ onward: `http://127.0.0.1:${port}`, results })
    try {
      if (failure) throw new Error(`the server: ${failure}`)
      const unseen = await lookInto({ name, ...BROWSERS[name](hands, join(data, name), folder), witness, results, patience: Number(values.patience), play: Number(values.play), say })
      say(unseen.length ? `${name}: CANNOT BE SEEN: ${unseen}` : `${name}: the game can be seen`)
      if (unseen.length) process.exitCode = 1
    } catch (error) {
      say(`${name}: ${error.message}`)
      process.exitCode = 1
      // What stands in the way can often be seen.
      try { run(hands.picture(join(results, `${name}-failed-screen.png`))) } catch (problem) { say(`${name}: ${problem.message}`) }
    } finally {
      witness.stop()
      await stop()
      // Chrome stays open and may still be writing.
      try { rmSync(data, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }) } catch (error) { say(`${name}: ${error.message}`) }
    }
  }
  // When the graphics process of Safari has broken down, a Mac writes down where.
  const reports = join(homedir(), 'Library/Logs/DiagnosticReports')
  for (const name of existsSync(reports) ? readdirSync(reports).filter(name => name.startsWith('com.apple.WebKit')).slice(0, 4) : []) {
    say(`report of a breakdown: ${name}`)
    copyFileSync(join(reports, name), join(results, name))
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) await main()
