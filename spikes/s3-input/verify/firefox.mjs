// The installed Firefox through WebDriver BiDi, because Playwright only drives a Firefox of its own.
import { createRequire } from 'node:module'
import { join } from 'node:path'
import { ROOT } from '../serve.mjs'

const puppeteer = createRequire(join(ROOT, 'e2e/package.json'))('puppeteer-core')

export async function open(name, ordinaryPage) {
  const browser = await puppeteer.launch({
    browser: 'firefox', executablePath: '/usr/bin/firefox', headless: false, defaultViewport: null, protocolTimeout: 30_000,
    // System access opens the way to the test interfaces of the browser window, see inWindow()
    args: ['--width=1280', '--height=800', '--remote-allow-system-access'],
    // By default an automated Firefox treats every page as focused
    extraPrefsFirefox: { 'focusmanager.testmode': false },
  })
  // Not the tab it starts with: there the address bar has the focus
  const page = await browser.newPage()
  const { result } = await browser.connection.send('browsingContext.getTree', { 'moz:scope': 'chrome' })
  const target = { context: result.contexts.find(context => context.url.includes('browser.xhtml')).context }

  /** Evaluates an expression in the window around the page. */
  async function inWindow(expression) {
    const { result: answer } = await browser.connection.send('script.evaluate', { expression, target, awaitPromise: true })
    if (answer.type === 'exception') throw new Error(answer.exceptionDetails.text)
    return answer.result.value
  }
  /** Two fingers on a trackpad, given to the window as the system would do it. */
  const pinch = scale => inWindow(`(async () => {
    const page = gBrowser.selectedBrowser.getBoundingClientRect()
    const x = (mozInnerScreenX + page.x + 600) * devicePixelRatio, y = (mozInnerScreenY + page.y + 300) * devicePixelRatio
    const { PHASE_BEGIN, PHASE_UPDATE, PHASE_END } = Ci.nsIDOMWindowUtils
    const send = async (phase, scale) => {
      windowUtils.sendNativeTouchpadPinch(phase, scale, x, y, 0)
      await new Promise(done => setTimeout(done, 25))
    }
    await send(PHASE_BEGIN, 1)
    for (let step = 1; step <= 10; step++) await send(PHASE_UPDATE, 1 + (${scale} - 1) * step / 10)
    await send(PHASE_END, ${scale})
  })()`)

  /** Two fingers that move quickly to the right, with which Firefox goes back to the previous page. */
  const swipeBack = () => inWindow(`(async () => {
    const page = gBrowser.selectedBrowser.getBoundingClientRect()
    const x = (mozInnerScreenX + page.x + 500) * devicePixelRatio, y = (mozInnerScreenY + page.y + 300) * devicePixelRatio
    const { PHASE_BEGIN, PHASE_UPDATE, PHASE_END } = Ci.nsIDOMWindowUtils
    const send = async (phase, distance) => {
      windowUtils.sendNativeTouchpadPan(phase, x, y, distance, 0, 0)
      await new Promise(done => setTimeout(done, 12))
    }
    await send(PHASE_BEGIN, 1)
    for (let step = 0; step < 25; step++) await send(PHASE_UPDATE, 3)
    await send(PHASE_END, 0)
  })()`)

  /**
   * Does something on a page that leaves everything to the browser. It has to be a real address: Firefox does not
   * always enlarge a page that was written into an empty tab.
   */
  async function onOrdinaryPage(run) {
    const plain = await browser.newPage()
    await plain.goto(ordinaryPage)
    // Gestures reach a new tab only once it has been drawn
    await plain.evaluate(() => new Promise(done => requestAnimationFrame(() => setTimeout(done, 300))))
    const result = await run(plain, pinch)
    await plain.close()
    return result
  }

  return {
    version: await browser.version(),
    page,
    scrollPixels: (down, right = 0) => page.mouse.wheel({ deltaY: down, deltaX: right }),
    /** The event of a real mouse wheel. Firefox doubles the lines that the system asks for. */
    scrollLines: lines => inWindow(`(() => {
      const page = gBrowser.selectedBrowser.getBoundingClientRect()
      windowUtils.sendWheelEvent(page.x + 600, page.y + 300, 0, ${lines / 2}, 0, WheelEvent.DOM_DELTA_LINE, 0, 0, ${lines / 2}, 0)
    })()`),
    pinch,
    onOrdinaryPage,
    swipeBack,
    leaveFullscreen: () => page.keyboard.press('Escape'),
    windowIsFullscreen: () => inWindow('window.fullScreen'),
    async goToOtherWindow() {
      const other = await browser.newPage({ type: 'window' })
      return () => other.close()
    },
    async goToOtherTab() {
      const other = await browser.newPage()
      return () => other.close()
    },
    /** Tells whether the menu is open, and closes it. */
    contextMenuIsOpen: () => inWindow(`(() => {
      const menu = document.getElementById('contentAreaContextMenu')
      const open = menu.state === 'open' || menu.state === 'showing'
      menu.hidePopup()
      return open
    })()`),
    close: () => browser.close(),
  }
}
