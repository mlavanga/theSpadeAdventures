// Opens one page in a real, headed browser on the real GPU and reports what happened as JSON.
// Used by spikes and by hand; the test suite proper lives in e2e/tests.
import { createReadStream, existsSync, mkdirSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { dirname, extname, join, normalize, resolve, sep } from 'node:path'
import { parseArgs } from 'node:util'
import { chromium } from '@playwright/test'
import puppeteer from 'puppeteer-core'

const HELP = `node e2e/tools/run-page.mjs [options]
  --serve <dir>       serve this folder on a free port and open it
  --path <path>       page path and query (default /)
  --url <url>         open this address instead of serving a folder
  --wait <js>         wait until this expression is truthy (default: document is complete)
  --eval <js>         evaluate this after waiting; its JSON value is reported as "value"
  --frames <seconds>  then sample frame intervals for this long and report fps, p95, p99 and max in ms
  --shot <file.png>   then take a screenshot
  --browser <name>    chrome (default), brave or firefox
  --window <WxH>      window size in CSS pixels (default 1280x720)
  --fullscreen        use the whole screen
  --flag <switch>     extra browser switch, repeatable
  --timeout <ms>      limit for loading and waiting (default 60000)
Exit code 0 only when the page loaded, the wait succeeded and the page threw no error.`

const { values: opt } = parseArgs({
  options: {
    serve: { type: 'string' }, path: { type: 'string', default: '/' }, url: { type: 'string' },
    wait: { type: 'string', default: 'document.readyState === "complete"' }, eval: { type: 'string' },
    frames: { type: 'string' }, shot: { type: 'string' }, browser: { type: 'string', default: 'chrome' },
    window: { type: 'string', default: '1280x720' }, fullscreen: { type: 'boolean', default: false },
    flag: { type: 'string', multiple: true, default: [] }, timeout: { type: 'string', default: '60000' },
    help: { type: 'boolean', default: false },
  },
})
if (opt.help || (!opt.serve && !opt.url)) {
  console.log(HELP)
  process.exit(opt.help ? 0 : 2)
}

const TYPES = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css',
  '.wasm': 'application/wasm', '.json': 'application/json', '.png': 'image/png', '.jpg': 'image/jpeg',
  '.ogg': 'audio/ogg', '.ktx2': 'image/ktx2', '.glb': 'model/gltf-binary',
}

function serve(folder) {
  const root = resolve(folder)
  const server = createServer((request, response) => {
    const path = normalize(decodeURIComponent(new URL(request.url, 'http://x').pathname))
    let file = join(root, path)
    if (existsSync(file) && statSync(file).isDirectory()) file = join(file, 'index.html')
    if ((file !== root && !file.startsWith(root + sep)) || !existsSync(file)) {
      response.writeHead(404).end()
      return
    }
    response.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream', 'cache-control': 'no-store' })
    createReadStream(file).pipe(response)
  })
  return new Promise(done => server.listen(0, '127.0.0.1', () => done(server)))
}

const server = opt.serve ? await serve(opt.serve) : null
const url = opt.url ?? `http://localhost:${server.address().port}${opt.path}`
const timeout = Number(opt.timeout)
const [width, height] = opt.window.split('x').map(Number)
const flags = [`--window-size=${width},${height}`, '--autoplay-policy=no-user-gesture-required', ...opt.flag]
// Playwright only drives its own patched Firefox, so the installed one is driven through WebDriver BiDi instead.
const isFirefox = opt.browser === 'firefox'
const browser = isFirefox
  ? await puppeteer.launch({
      browser: 'firefox', executablePath: '/usr/bin/firefox', headless: false, defaultViewport: null,
      args: [`--width=${width}`, `--height=${height}`, ...(opt.fullscreen ? ['--kiosk'] : []), ...opt.flag],
    })
  : await chromium.launch({
      headless: false, args: flags,
      ...(opt.browser === 'brave' ? { executablePath: '/usr/bin/brave-browser' } : { channel: 'chrome' }),
    })

let page = null
const report = { url, browser: `${opt.browser} ${await browser.version()}`, ok: false, console: [], errors: [] }
try {
  const context = isFirefox ? browser : await browser.newContext({ viewport: null, ignoreHTTPSErrors: true })
  page = await context.newPage()
  page.on('console', message => report.console.push(`${message.type()}: ${message.text()}`))
  page.on('pageerror', error => report.errors.push(String(error)))
  if (opt.fullscreen && !isFirefox) {
    const cdp = await context.newCDPSession(page)
    const { windowId } = await cdp.send('Browser.getWindowForTarget')
    await cdp.send('Browser.setWindowBounds', { windowId, bounds: { windowState: 'fullscreen' } })
  }
  await page.goto(url, { timeout })
  await (isFirefox ? page.waitForFunction(opt.wait, { timeout }) : page.waitForFunction(opt.wait, undefined, { timeout }))
  report.page = await page.evaluate(() => {
    const gl = document.createElement('canvas').getContext('webgl2')
    const info = gl?.getExtension('WEBGL_debug_renderer_info')
    return {
      css: [innerWidth, innerHeight], devicePixelRatio, visibility: document.visibilityState,
      renderer: gl ? gl.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : gl.RENDERER) : null, webgpu: 'gpu' in navigator,
    }
  })
  if (opt.eval) report.value = await page.evaluate(opt.eval)
  if (opt.frames) report.frames = await page.evaluate(sampleFrames, Number(opt.frames) * 1000)
  if (opt.shot) {
    mkdirSync(dirname(resolve(opt.shot)), { recursive: true })
    await page.screenshot({ path: opt.shot })
    report.shot = opt.shot
  }
  report.ok = report.errors.length === 0
} catch (error) {
  report.failure = String(error).split('\n')[0]
} finally {
  // Chrome 155 aborts with a core dump when it is closed while a page still runs the game, so the page goes first.
  if (!isFirefox) await page?.close().catch(() => {})
  await browser.close()
  server?.close()
}
report.console = report.console.slice(-60)
console.log(JSON.stringify(report, null, 2))
process.exit(report.ok ? 0 : 1)

// Runs in the page: intervals between animation frames, independent of anything the game reports about itself.
function sampleFrames(duration) {
  return new Promise(done => {
    const intervals = []
    let last = performance.now()
    const end = last + duration
    requestAnimationFrame(function tick() {
      const now = performance.now()
      intervals.push(now - last)
      last = now
      if (now < end) return requestAnimationFrame(tick)
      intervals.shift()
      const sorted = intervals.slice().sort((a, b) => a - b)
      const at = share => Number(sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))].toFixed(2))
      const mean = intervals.reduce((sum, value) => sum + value, 0) / intervals.length
      done({ count: intervals.length, fps: Number((1000 / mean).toFixed(1)), p50: at(0.5), p95: at(0.95), p99: at(0.99), max: at(1) })
    })
  })
}
