// Chrome and Brave through Playwright.
import { createRequire } from 'node:module'
import { join } from 'node:path'
import { ROOT } from '../serve.mjs'

const { chromium } = createRequire(join(ROOT, 'e2e/package.json'))('@playwright/test')

export async function open(name, ordinaryPage) {
  const browser = await chromium.launch({
    headless: false,
    args: ['--window-size=1280,800'],
    ...(name === 'brave' ? { executablePath: '/usr/bin/brave-browser' } : { channel: 'chrome' }),
  })
  // No fixed viewport: otherwise the page keeps its size in full screen
  const context = await browser.newContext({ viewport: null })
  const page = await newPage(context)
  const cdp = await context.newCDPSession(page)
  const { targetInfo } = await cdp.send('Target.getTargetInfo')
  const { windowId } = await cdp.send('Browser.getWindowForTarget')

  /** Two fingers on a trackpad, as the browser itself imitates them for its own tests. */
  const pinchOn = (session, scale) => session.send('Input.synthesizePinchGesture', {
    x: 600, y: 300, scaleFactor: scale, relativeSpeed: 800, gestureSourceType: 'mouse',
  })

  return {
    version: await browser.version(),
    page,
    /** Scrolls down over the scene by CSS pixels. */
    scrollPixels: (down, right = 0) => page.mouse.wheel(right, down),
    /** Chrome never scrolls by lines on its own, so this event is a made-up one. */
    scrollLines: lines => page.evaluate(lines => {
      document.getElementById('game').dispatchEvent(new WheelEvent('wheel', {
        deltaY: lines, deltaMode: WheelEvent.DOM_DELTA_LINE, clientX: 600, clientY: 300, bubbles: true, cancelable: true,
      }))
    }, lines),
    pinch: scale => pinchOn(cdp, scale),
    /**
     * Does something on a page that leaves everything to the browser. It has to be a real address: Firefox does not
     * always enlarge a page that was written into an empty tab.
     */
    async onOrdinaryPage(run) {
      const plain = await newPage(context)
      await plain.goto(ordinaryPage)
      // Gestures reach a new tab only once it has been drawn
      await plain.evaluate(() => new Promise(done => requestAnimationFrame(() => setTimeout(done, 300))))
      const session = await context.newCDPSession(plain)
      const result = await run(plain, scale => pinchOn(session, scale))
      await plain.close()
      return result
    },
    /**
     * Nothing in the protocol makes Chrome go back. Tried after a real click, with its feature for that
     * (TouchpadOverscrollHistoryNavigation) switched on: wheel events and `Input.synthesizeScrollGesture`.
     */
    swipeBack: null,
    /** Ends full screen from the side of the browser, as its own key does. Escape sent through the protocol does not. */
    leaveFullscreen: () => cdp.send('Browser.setWindowBounds', { windowId, bounds: { windowState: 'normal' } }),
    async windowIsFullscreen() {
      return (await cdp.send('Browser.getWindowForTarget')).bounds.windowState === 'fullscreen'
    },
    /** Moves the focus to a new window beside this one. Returns what closes it again. */
    async goToOtherWindow() {
      const root = await browser.newBrowserCDPSession()
      const opened = context.waitForEvent('page')
      await root.send('Target.createTarget', {
        url: 'about:blank', newWindow: true, browserContextId: targetInfo.browserContextId, width: 500, height: 400,
      })
      const other = await opened
      await useRealFocus(other)
      return () => other.close()
    },
    /** Hides the page behind another tab. Returns what closes it again. */
    async goToOtherTab() {
      const other = await newPage(context)
      return () => other.close()
    },
    /** The menu is a window of the system, which no protocol shows. */
    contextMenuIsOpen: null,
    /** The page goes first: Chrome 155 dumps core when it is closed while the game still runs. */
    async close() {
      await page.close().catch(() => {})
      await browser.close()
    },
  }
}

async function newPage(context) {
  const page = await context.newPage()
  await useRealFocus(page)
  return page
}

/**
 * Playwright makes every page believe that it has the focus. A session of our own can take that back for the focus, but
 * Playwright's session still keeps the page visible in the background and full screen inside the window. So it has to
 * be switched off in Playwright's session, for which there is no public way.
 */
async function useRealFocus(page) {
  const session = page._connection.toImpl(page).delegate._mainFrameSession._client
  await session.send('Emulation.setFocusEmulationEnabled', { enabled: false })
}
