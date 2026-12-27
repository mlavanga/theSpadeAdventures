// Holds the game in Chrome like the drivers of e2e/play/drivers.mjs, and besides does to its window what a person does: gives it another size, or
// puts another tab or window in front of it. `onLine({ type, text, url })` hears every line of the console, and every error that nobody caught.
//
//   resize([w, h])      the window gets this size inside, as far as Chrome allows it: it has a smallest size
//   pretend([w, h])     the page gets this size without its window; pretend(null) ends that
//   view()              what the page itself says about its window and its canvas
//   cover('window' | 'tab')   puts something in front, so that the page loses the focus. Returns a function that takes it away again
//   strand(code)        a key goes down, and nobody ever tells the page that it goes up
//   heard()             the events about focus and keys that the page has got since the last question
//   visits              the addresses that the window has opened: one, until the page is loaded again
import { openBrowser } from '../tools/browser.mjs'

/** A line without the colours for a terminal. */
const plain = line => line.replace(/\x1b\[[\d;]*m/g, '')

/** A page that says nothing for so long hangs, even on a slow computer that does other things as well. */
const ANSWER_MS = 45_000
async function answered(promise) {
  let timer
  const silence = new Promise((_, fail) => {
    timer = setTimeout(() => fail(new Error(`the page has not answered for ${ANSWER_MS / 1000} s: it hangs`)), ANSWER_MS)
  })
  return Promise.race([promise, silence]).finally(() => clearTimeout(timer))
}

/** What a keyboard says besides the place of the key: the letter or the digit on it, and an old number of Windows. */
const letterOf = code => /^(?:Key|Digit)(.)$/.exec(code)?.[1].toLowerCase() ?? code
const numberOf = code => ({ ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40 })[code] ?? letterOf(code).toUpperCase().charCodeAt(0)

/** Runs in the page before the game and notes what the game hears as well. */
function listen() {
  const heard = []
  const note = event => {
    if (event.target !== window && event.type !== 'visibilitychange' && !event.code) return
    heard.push(event.type === 'visibilitychange' ? document.visibilityState : event.code ? `${event.type} ${event.code}` : event.type)
  }
  for (const name of ['keydown', 'keyup', 'blur', 'focus']) window.addEventListener(name, note, true)
  document.addEventListener('visibilitychange', note, true)
  window.__heard = () => heard.splice(0)
}

export async function playInChrome({ url, onLine }) {
  // Sound has to wait for a key or a click of the player, as it does for everybody.
  const { page, version, close } = await openBrowser('chrome', { isSoundFree: false })
  try {
    const context = page.context()
    const own = await context.newCDPSession(page)
    await page.addInitScript(listen)
    page.on('pageerror', error => onLine({ type: 'error', text: `Uncaught ${error}`, url: '' }))
    page.on('console', message => onLine({ type: message.type(), text: plain(message.text()), url: message.location().url }))
    const visits = []
    page.on('framenavigated', frame => { if (frame === page.mainFrame()) visits.push(frame.url()) })
    await page.goto(url, { timeout: 60_000 })

    const { windowId, bounds } = await own.send('Browser.getWindowForTarget')
    const [width, height] = await page.evaluate(() => [innerWidth, innerHeight])
    /** Title, tabs and address of the window, which take room as well. */
    const rim = [bounds.width - width, bounds.height - height]

    // Playwright pretends to every page that it is in front and has the focus, so none ever hears that it has lost it, and none gets the whole
    // screen when it asks for that. Only the session that began to pretend can end it, and Playwright does not hand it out.
    const session = page._connection.toImpl(page).delegate._mainFrameSession._client
    await session.send('Emulation.setFocusEmulationEnabled', { enabled: false })
    await page.bringToFront()

    return {
      version, visits,
      // While the page is loading there is nothing to ask.
      state: () => answered(page.evaluate(() => window.__thespade?.state() ?? null).catch(() => null)),
      send: (...orders) => answered(page.evaluate(
        orders => orders.map(order => JSON.parse(window.__thespade.command(JSON.stringify(order)))), orders)),
      key: (code, isDown) => answered(page.keyboard[isDown ? 'down' : 'up'](code)),
      pointer: (x, y) => answered(page.mouse.move(x, y)),
      button: (button, isDown) => answered(page.mouse[isDown ? 'down' : 'up']({ button })),
      wheel: notches => answered(page.mouse.wheel(0, notches * -100)),
      picture: file => page.screenshot({ path: file }),
      restart: () => page.reload({ timeout: 60_000 }),
      close,

      resize: ([width, height]) =>
        own.send('Browser.setWindowBounds', { windowId, bounds: { width: width + rim[0], height: height + rim[1] } }),
      pretend: size => (size
        ? own.send('Emulation.setDeviceMetricsOverride', { width: size[0], height: size[1], deviceScaleFactor: 0, mobile: false })
        : own.send('Emulation.clearDeviceMetricsOverride')),
      view: () => answered(page.evaluate(() => {
        const canvas = document.getElementById('game')
        const { left, top, width, height } = canvas.getBoundingClientRect()
        return {
          inner: [innerWidth, innerHeight], box: [left, top, width, height], canvas: [canvas.width, canvas.height], density: devicePixelRatio,
          screen: [screen.width, screen.height], isFullscreen: Boolean(document.fullscreenElement),
          isInFront: document.hasFocus() && document.visibilityState === 'visible',
          isLost: canvas.getContext('webgl2')?.isContextLost() ?? true,
        }
      })),
      leaveFullscreen: () => page.evaluate(() => document.exitFullscreen()),

      async cover(how) {
        let uncover
        if (how === 'tab') {
          const other = await context.newPage()
          uncover = () => other.close()
        } else {
          const { targetId } = await own.send('Target.createTarget', { url: 'about:blank', newWindow: true, width: 500, height: 400 })
          uncover = () => own.send('Target.closeTarget', { targetId })
        }
        return async () => {
          await uncover()
          await page.bringToFront()
        }
      },
      strand: code => own.send('Input.dispatchKeyEvent', {
        type: 'rawKeyDown', code, key: letterOf(code), windowsVirtualKeyCode: numberOf(code),
      }),
      heard: () => page.evaluate(() => window.__heard()),
    }
  } catch (error) {
    await close()
    throw error
  }
}
