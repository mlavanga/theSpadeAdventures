// Opens one page in a real, headed browser on the real GPU and reports what happened as JSON.
// Used by spikes and by hand; e2e/play.mjs plays the whole game.
import { mkdirSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { BROWSERS, openBrowser, serveFolder } from './browser.mjs'
import { finish } from './report.mjs'
import { hide } from './screen.mjs'

const HELP = `node e2e/tools/run-page.mjs [options]
  --serve <dir>       serve this folder on a free port and open it
  --path <path>       page path and query (default /)
  --url <url>         open this address instead of serving a folder
  --wait <js>         wait until this expression is truthy (default: document is complete)
  --eval <js>         evaluate this after waiting; its JSON value is reported as "value"
  --frames <seconds>  then sample frame intervals for this long and report fps, p95, p99 and max in ms
  --shot <file.png>   then take a screenshot
  --browser <name>    ${BROWSERS.join(', ')} (default chrome)
  --window <WxH>      window size in CSS pixels (default 1280x720)
  --density <n>       so many times the pixels of this screen: --window 1920x1080 with 2 is a screen of 4K at 200 %
  --fullscreen        use the whole screen
  --flag <switch>     extra browser switch, repeatable
  --timeout <ms>      limit for loading and waiting (default 60000)
  --visible           on the screen of this computer. Without it nobody sees the browser where that is possible, on Linux with KDE Plasma.
                      --frames measures time and always needs the real screen: flock target/browser.lock node e2e/tools/run-page.mjs ...
Exit code 0 only when the page loaded, the wait succeeded and the page threw no error.`

const { values: opt } = parseArgs({
  options: {
    serve: { type: 'string' }, path: { type: 'string', default: '/' }, url: { type: 'string' },
    wait: { type: 'string', default: 'document.readyState === "complete"' }, eval: { type: 'string' },
    frames: { type: 'string' }, shot: { type: 'string' }, browser: { type: 'string', default: 'chrome' },
    window: { type: 'string', default: '1280x720' }, density: { type: 'string' }, fullscreen: { type: 'boolean', default: false },
    flag: { type: 'string', multiple: true, default: [] }, timeout: { type: 'string', default: '60000' },
    visible: { type: 'boolean', default: false }, help: { type: 'boolean', default: false },
  },
})
if (opt.help || (!opt.serve && !opt.url)) {
  console.log(HELP)
  process.exit(opt.help ? 0 : 2)
}
if (!opt.visible && !opt.frames) hide()

const server = opt.serve ? await serveFolder(opt.serve) : null
const url = opt.url ?? `http://localhost:${server.address().port}${opt.path}`
const timeout = Number(opt.timeout)
const [width, height] = opt.window.split('x').map(Number)
const { page, isFirefox, version, close } = await openBrowser(opt.browser, {
  width, height, density: opt.density && Number(opt.density), isFullscreen: opt.fullscreen, flags: opt.flag,
})

const report = { url, browser: version, ok: false, console: [], errors: [] }
try {
  page.on('console', message => report.console.push(`${message.type()}: ${message.text()}`))
  page.on('pageerror', error => report.errors.push(String(error)))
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
  await close()
  server?.close()
}
report.console = report.console.slice(-60)
finish(report)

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
