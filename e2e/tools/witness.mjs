// Looks into browsers of a computer that nobody here has, after a trial there (try-package.mjs) has shown that the game cannot be seen: what does the game draw,
// what does the browser show, and what does it complain about?
//
//   node e2e/tools/witness.mjs <folder of the package> <folder for the results> [--in safari,chrome,iphone] [--patience N]
//
// It stands between the browser and the server of the package and puts a script into the page (witness/page.js), so the browser needs no preparation. First comes a page
// with plain canvases of every kind (witness/plain.html): if none of them can be seen, it is not the game. Then comes the game, and as long as it cannot be seen, whatever
// might help: another place on the page, a copy, another kind of canvas. For each one the results have a picture of the screen, the picture on the canvas and what the page says about itself, and for the first one
// every call of a frame with its errors.
//
// `.github/workflows/try.yml` starts it on the Macs of GitHub. It photographs the whole screen: never start it where somebody works.
import { spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { appendFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer, request as ask } from 'node:http'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { pathToFileURL } from 'node:url'
import { parseArgs } from 'node:util'
import { handsOf, isRich, startServer } from './try-package.mjs'

const HERE = join(import.meta.dirname, 'witness')
const OWN = { '/witness/page.js': ['page.js', 'text/javascript'], '/plain': ['plain.html', 'text/html; charset=utf-8'] }
const SCRIPT = '<script src="/witness/page.js"></script>'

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

/** Opens a browser and looks at the plain canvases and at the game. Says what can be seen, and gives the names of what cannot. */
export async function lookInto({ name: browser, open, picture, witness: { address, order }, results, patience, say }) {
  const keep = (name, data) => writeFileSync(join(results, `${browser}-${name}.json`), JSON.stringify(data, null, 1))
  const photograph = async name => {
    const file = join(results, `${browser}-${name}-screen.png`)
    await picture(file)
    return isRich(file)
  }
  const unseen = []
  await open(`${address}/plain`)
  const plain = await waitFor(order, state => state.plain?.count > 3, 60_000 * patience)
  await sleep(4000)
  await photograph('plain')
  keep('plain', plain)
  say(`${browser}: plain canvases hold ${plain.plain.kinds.map(({ name, pixel, error }) => `${name} ${pixel ?? ''} ${error || ''}`.trim()).join('; ')}`)
  for (const { name, canvas } of VARIANTS) {
    const from = Date.now()
    await order('go', `/${canvas ? `?canvas=${encodeURIComponent(JSON.stringify(canvas))}` : ''}`)
    const state = await waitFor(order, ({ hasCanvas, ready, boot }) => hasCanvas && (ready || boot?.failure), 240_000 * patience).catch(error => ({ late: error.message }))
    say(`${browser}: ${name} ${state.late ?? (state.boot.failure ? `fails: ${state.boot.failure}` : `ready after ${Math.round((Date.now() - from) / 1000)} s`)}`)
    await sleep(8000 * patience)
    const isSeen = await photograph(name)
    try {
      const { picture: drawn, ...seen } = await order('see', null, 60_000 * patience)
      writeFileSync(join(results, `${browser}-${name}-canvas.jpg`), Buffer.from(drawn.split(',')[1], 'base64'))
      keep(name, seen)
      say(`${browser}: ${name} has drawn ${seen.presents} pictures on ${seen.canvas}, the last one with the colours ${JSON.stringify(seen.colours)}; the screen shows ${isSeen ? 'something' : 'nothing'}`)
      if (name === VARIANTS[0].name) {
        await order('trace', null, 60_000 * patience)
        // The next picture ends it, and every call of it is asked for its error.
        await sleep(15_000 * patience)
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
  // The next browser gets the graphics card and the memory for itself.
  await order('go', 'about:blank')
  await sleep(1000)
  return unseen
}

function run([program, ...words], timeout = 60_000) {
  const { status, stdout, stderr, error } = spawnSync(program, words, { encoding: 'utf8', timeout })
  if (status !== 0) throw new Error(`${program} ${words.slice(0, 3).join(' ')}: ${String(error?.message ?? stderr).trim().slice(0, 300)}`)
  return stdout
}

/** How each browser is opened and photographed. */
const BROWSERS = {
  safari(hands) {
    return { open: url => run(hands.browse(url)), picture: file => run(hands.picture(file)) }
  },
  chrome(hands, profile) {
    const program = process.platform === 'darwin' ? ['open', '-na', 'Google Chrome', '--args'] : ['google-chrome']
    const words = ['--no-first-run', '--no-default-browser-check', '--mute-audio', `--user-data-dir=${profile}`, '--new-window']
    return {
      async open(url) {
        const browser = spawn(program[0], [...program.slice(1), ...words, url], { stdio: 'ignore', detached: true })
        browser.unref()
        await once(browser, 'spawn')
      },
      picture: file => run(process.platform === 'darwin' ? hands.picture(file) : ['spectacle', '-b', '-n', '-f', '-o', file]),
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
    return { open: url => run(['xcrun', 'simctl', 'openurl', udid, url], 120_000), picture: file => run(['xcrun', 'simctl', 'io', udid, 'screenshot', file]) }
  },
}

async function main() {
  const { values, positionals } = parseArgs({ allowPositionals: true, options: { in: { type: 'string', default: 'safari' }, patience: { type: 'string', default: '1' } } })
  const browsers = values.in.split(',')
  if (positionals.length !== 2 || browsers.some(name => !BROWSERS[name])) throw new Error(`Usage: node e2e/tools/witness.mjs <package> <results> [--in ${Object.keys(BROWSERS)}] [--patience N]`)
  const [folder, results] = positionals.map(path => resolve(path))
  mkdirSync(results, { recursive: true })
  const begin = Date.now()
  const say = text => console.log(`[${String(Math.round((Date.now() - begin) / 1000)).padStart(4)} s] ${text}`)
  const hands = process.platform === 'linux' ? { server: join(folder, 'thespade-server') } : handsOf(process.platform, folder)
  const data = mkdtempSync(join(tmpdir(), 'thespade-witness-'))
  const port = 18084
  const { failure, stop } = await startServer({ program: hands.server, results, data, say, port })
  if (failure) throw new Error(`the server: ${failure}`)
  const witness = await startWitness({ onward: `http://127.0.0.1:${port}`, results })
  for (const name of browsers) {
    try {
      const unseen = await lookInto({ name, ...BROWSERS[name](hands, join(data, name)), witness, results, patience: Number(values.patience), say })
      say(unseen.length ? `${name}: CANNOT BE SEEN: ${unseen}` : `${name}: the game can be seen`)
      if (unseen.length) process.exitCode = 1
    } catch (error) {
      say(`${name}: ${error.message}`)
      process.exitCode = 1
    }
  }
  witness.stop()
  await stop()
  rmSync(data, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 })
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) await main()
