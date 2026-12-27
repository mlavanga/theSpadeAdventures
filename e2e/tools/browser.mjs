// The installed browsers, opened in a window like that of any player, and a small server for a folder. Used by run-page.mjs and play.mjs.
import { createReadStream, existsSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { extname, join, normalize, resolve, sep } from 'node:path'
import { chromium } from '@playwright/test'
import puppeteer from 'puppeteer-core'

/** Names that Playwright knows by itself. */
const CHANNELS = { chrome: 'chrome', edge: 'msedge' }
/** The others lie somewhere else on every system. */
const { PROGRAMFILES = '', LOCALAPPDATA = '' } = process.env
const PROGRAMS = {
  brave: [
    '/usr/bin/brave-browser', '/usr/bin/brave', '/snap/bin/brave', '/Applications/Brave Browser.app/Contents/MacOS/Brave Browser',
    ...[PROGRAMFILES, LOCALAPPDATA].map(folder => join(folder, 'BraveSoftware/Brave-Browser/Application/brave.exe')),
  ],
  firefox: [
    '/usr/bin/firefox', '/snap/bin/firefox', '/Applications/Firefox.app/Contents/MacOS/firefox',
    join(PROGRAMFILES, 'Mozilla Firefox/firefox.exe'),
  ],
}
export const BROWSERS = [...Object.keys(CHANNELS), ...Object.keys(PROGRAMS)]

const TYPES = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css',
  '.wasm': 'application/wasm', '.json': 'application/json', '.png': 'image/png', '.jpg': 'image/jpeg',
  '.ogg': 'audio/ogg', '.ktx2': 'image/ktx2', '.glb': 'model/gltf-binary',
}

/** Serves the files of a folder on a free port of this computer, and nothing else. */
export function serveFolder(folder) {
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

/**
 * Opens an installed browser, with one empty page and a new profile. Nobody hears it. `isSoundFree`: a page may start its sound before
 * anybody has touched it. `density`: so many times as many pixels as this screen has for each one of the page, so that 1920 x 1080 with 2 is a
 * window that fills a screen of 4K at 200 %. `locale`: what the browser asks for. The game speaks it, and the scripts look for Italian words.
 * @returns `page` (Playwright, or puppeteer for Firefox), `isFirefox`, `version` and `close()`
 */
export async function openBrowser(name, {
  width = 1280, height = 720, density = null, isFullscreen = false, isSoundFree = true, locale = 'it-IT', flags = [],
} = {}) {
  if (!BROWSERS.includes(name)) throw new Error(`unknown browser ${name}; known: ${BROWSERS.join(', ')}`)
  const executablePath = PROGRAMS[name]?.find(existsSync)
  if (PROGRAMS[name] && !executablePath) throw new Error(`${name} is not installed in any of its usual places`)
  // Playwright only drives its own patched Firefox, so the installed one is driven through WebDriver BiDi instead.
  const isFirefox = name === 'firefox'
  const browser = isFirefox
    ? await puppeteer.launch({
        browser: 'firefox', executablePath, headless: false, defaultViewport: null,
        extraPrefsFirefox: {
          'media.volume_scale': '0.0', 'intl.accept_languages': locale, ...(density ? { 'layout.css.devPixelsPerPx': String(density) } : {}),
        },
        args: [`--width=${width}`, `--height=${height}`, ...(isFullscreen ? ['--kiosk'] : []), ...flags],
      })
    : await chromium.launch({
        headless: false,
        args: [`--window-size=${width},${height}`, '--mute-audio',
          // Playwright can only pretend it: a game that asks how many pixels its canvas really covers hears the truth.
          ...(density ? [`--force-device-scale-factor=${density}`] : []),
          ...(isSoundFree ? ['--autoplay-policy=no-user-gesture-required'] : []), ...flags],
        ...(executablePath ? { executablePath } : { channel: CHANNELS[name] }),
      })
  let page = null
  const close = async () => {
    // Chrome 155 aborts with a core dump when it is closed while a page still runs the game, so the page goes first.
    if (!isFirefox) await page?.close().catch(() => {})
    await browser.close()
  }
  try {
    const context = isFirefox ? browser : await browser.newContext({ viewport: null, ignoreHTTPSErrors: true, locale })
    page = await context.newPage()
    if (isFullscreen && !isFirefox) {
      const cdp = await context.newCDPSession(page)
      const { windowId } = await cdp.send('Browser.getWindowForTarget')
      await cdp.send('Browser.setWindowBounds', { windowId, bounds: { windowState: 'fullscreen' } })
    }
    return { page, isFirefox, version: `${name} ${await browser.version()}`, close }
  } catch (error) {
    await close()
    throw error
  }
}
