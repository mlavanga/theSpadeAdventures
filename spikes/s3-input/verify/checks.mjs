// The checks, the same list for every browser. Each one is `passed`, `failed`, `not-tested` with a reason, or a
// `limitation`: the browser does not allow it, whatever the page does.
//
// All of them need the focus of the desktop. When a person or another program takes it, the results say nothing about the
// page any more: Chrome gives the page a focus that the desktop never granted, after which no `blur` comes, and calls to
// Firefox hang. The run then ends with `Disturbed`.
import { touches } from './desktop.mjs'

export class NotTested extends Error {}
export class Disturbed extends Error {}
export class Limitation extends Error {
  constructor(message, details) {
    super(message)
    this.details = details
  }
}

const sleep = milliseconds => new Promise(done => setTimeout(done, milliseconds))
const near = (value, wanted, tolerance) => Math.abs(value - wanted) <= tolerance
const round = value => Math.round(value * 1000) / 1000

/** Runs all checks and compares the two sources. `received` gives what the checklist sent to the server. */
export async function runChecks(driver, url, received) {
  const { page } = driver
  const { keyboard, mouse } = page
  const results = []

  async function check(name, run) {
    const started = Date.now()
    const touched = touches()
    let result
    try {
      const { ok, ...details } = await run()
      result = { name, status: ok ? 'passed' : 'failed', ...details }
    } catch (error) {
      if (error instanceof Disturbed) throw error
      const status = error instanceof NotTested ? 'not-tested' : error instanceof Limitation ? 'limitation' : 'failed'
      result = { name, status, reason: error.message.split('\n')[0], ...error.details }
    }
    await undisturbed(`during ${name} (${result.status})`)
    if (result.status === 'failed' && touches() !== touched) {
      throw new Disturbed(`somebody used the keyboard or the trackpad during ${name} (failed)`)
    }
    results.push(result)
    console.error(`  ${result.status.padEnd(10)} ${name} (${Date.now() - started} ms)${result.reason ? ': ' + result.reason : ''}`)
  }
  /** A check that leaves the page comes back through focus(), which forgets the `blur` of that trip. */
  async function undisturbed(when) {
    if (await page.evaluate(() => window.__blurs) > 0) throw new Disturbed(`the page lost the focus ${when}`)
  }

  // ---- Page ----

  const state = () => page.evaluate(() => window.__thespade.state())
  const command = request => page.evaluate(request => window.__thespade.command(request), request)
  const frames = count => page.evaluate(count => new Promise((done, fail) => {
    const next = () => (count-- > 0 ? requestAnimationFrame(next) : done())
    next()
    setTimeout(() => fail(new Error('the browser draws no frames, as if the window were covered')), 5000)
  }), count)
  async function until(what, condition, seconds = 10) {
    for (const end = Date.now() + seconds * 1000; Date.now() < end;) {
      const now = await state()
      if (await condition(now)) return now
      await sleep(20)
    }
    throw new Error(`waited ${seconds} s in vain: ${what}`)
  }
  /** What an action changes in the game. */
  async function change(action) {
    // What was pressed before must not be counted here
    await frames(4)
    const before = await state()
    await action()
    await frames(4)
    const after = await state()
    const difference = counts => Object.fromEntries(Object.keys(after[counts]).map(key => [key, after[counts][key] - before[counts][key]]))
    return {
      presses: difference('presses'),
      justPressed: difference('justPressed'),
      zoom: round(after.zoom - before.zoom),
      orbit: after.orbit.map((angle, axis) => round(angle - before.orbit[axis])),
      clicks: after.clicks - before.clicks,
    }
  }
  /** Exactly these presses and no others. */
  const only = (presses, wanted) => Object.entries(presses).every(([action, count]) => count === (wanted[action] ?? 0))
  async function load(query) {
    const started = Date.now()
    await page.goto(url + query)
    await page.waitForFunction(() => window.__thespade?.ready)
    console.error(`  page ready after ${Date.now() - started} ms`)
    await page.evaluate(watch)
    await comeBack()
  }
  /** Gives the page the focus. The desktop can refuse it, above all while somebody is working at the computer. */
  async function focus() {
    const hasFocus = () => page.evaluate(() => document.hasFocus())
    for (let tries = 0; tries < 4 && !await hasFocus(); tries++) {
      await Promise.race([page.bringToFront().catch(() => {}), sleep(2500)])
      await sleep(100)
    }
    if (!await hasFocus()) throw new Disturbed('the window does not get the focus')
    const now = await until('the game hears of the focus', now => now.focused)
    await page.evaluate(() => { window.__blurs = 0 })
    return now
  }
  /** Gives the page the focus and lets the game go on. */
  async function comeBack() {
    if ((await focus()).paused) await resume()
  }
  async function resume() {
    await keyboard.press('KeyP')
    await until('the game goes on', now => !now.paused)
  }
  /** What an independent listener on the page saw since the last call. */
  const seen = () => page.evaluate(() => window.__seen.splice(0))

  await load('')

  // ---- Focus ----

  // One trip to another window, looked at by several checks. It comes first, because without its control everything that
  // follows is worthless
  const trip = {}
  await check('control-the-page-saw-blur', async () => {
    await keyboard.down('ShiftLeft')
    await frames(4)
    trip.heldBefore = (await state()).held
    await seen()
    const back = await driver.goToOtherWindow()
    try {
      await until('blur', () => page.evaluate(() => window.__seen.some(event => event.type === 'blur')), 5).catch(() => {
        throw new Disturbed('no blur came when another window opened, so the page never had the focus of the desktop')
      })
      trip.away = await until('pause', now => now.paused).catch(state)
      await sleep(400)
      trip.stillAway = await state()
      const events = (await seen()).map(event => event.type)
      const [hasFocus, visibility] = await page.evaluate(() => [document.hasFocus(), document.visibilityState])
      return { ok: events.includes('blur') && !hasFocus, events, hasFocus, visibility }
    } finally {
      await back()
      await focus()
    }
  })
  await check('losing-the-focus-pauses', async () => {
    const { away, stillAway } = trip
    return {
      ok: away.paused && away.interruption === 'FocusLost' && !away.focused && stillAway.steps === away.steps,
      interruption: away.interruption, stepsWhileAway: stillAway.steps - away.steps, framesWhileAway: stillAway.frames - away.frames,
    }
  })
  await check('losing-the-focus-releases-held-keys', async () => {
    await comeBack()
    await frames(4)
    // The key has not come up yet as far as the browser knows
    const afterReturn = (await state()).held
    return { ok: trip.heldBefore.join() === 'power2' && trip.away.held.length === 0 && afterReturn.length === 0, before: trip.heldBefore, away: trip.away.held, afterReturn }
  })
  await check('input-works-again-after-the-focus-returns', async () => {
    const { presses, zoom } = await change(async () => {
      await keyboard.up('ShiftLeft')
      await keyboard.press('ShiftLeft', { delay: 40 })
      await keyboard.press('Enter', { delay: 40 })
      await mouse.move(600, 300)
      await driver.scrollPixels(-120)
    })
    return { ok: only(presses, { main: 1, power2: 1 }) && zoom > 0, presses, zoom }
  })
  await check('hiding-the-tab-pauses-before-the-next-step', async () => {
    await seen()
    const back = await driver.goToOtherTab()
    let hidden
    try {
      await sleep(900)
      hidden = { ...await state(), visibility: await page.evaluate(() => document.visibilityState) }
    } finally {
      await back()
    }
    const after = await focus()
    await resume()
    return {
      ok: hidden.visibility === 'hidden' && after.paused && after.steps === hidden.steps,
      visibility: hidden.visibility, pausedWhileHidden: hidden.paused, pausedOnReturn: after.paused, stepsInBetween: after.steps - hidden.steps,
    }
  })

  // Seen in Chrome while another program had the focus. A script imitates it here
  await check('a-page-that-was-hidden-without-blur-knows-its-focus-again', async () => {
    await page.evaluate(() => {
      for (const hidden of [true, false]) {
        Object.defineProperty(document, 'hidden', { configurable: true, value: hidden })
        document.dispatchEvent(new Event('visibilitychange'))
      }
      delete document.hidden
    })
    await frames(4)
    const { paused, interruption, focused } = await state()
    if (paused) await resume()
    return { ok: paused && interruption === 'FocusLost' && focused, paused, interruption, focused }
  })

  // ---- Keys ----

  for (const [key, code, action] of [
    ['enter', 'Enter', 'main'], ['tab', 'Tab', 'power1'], ['left-shift', 'ShiftLeft', 'power2'], ['right-shift', 'ShiftRight', 'power2'],
    ['space', 'Space', 'dodge'],
  ]) {
    await check(`${key}-counts-once-per-press`, async () => {
      const { presses } = await change(async () => {
        for (let press = 0; press < 3; press++) {
          await keyboard.press(code, { delay: 40 })
          await sleep(30)
        }
      })
      return { ok: only(presses, { [action]: 3 }), pressed: 3, counted: presses }
    })
  }
  await check('tab-keeps-the-focus-on-the-canvas', async () => {
    const focused = () => page.evaluate(() => document.activeElement?.id)
    await keyboard.press('Tab')
    const afterTab = await focused()
    await keyboard.down('ShiftLeft')
    await keyboard.press('Tab')
    await keyboard.up('ShiftLeft')
    const afterShiftTab = await focused()
    return { ok: afterTab === 'game' && afterShiftTab === 'game', afterTab, afterShiftTab }
  })
  /** Presses and releases Enter within one script task, so both land in the same frame, at any moment of the frame. */
  const pressWithinOneFrame = count => page.evaluate(async count => {
    const canvas = document.getElementById('game')
    for (let press = 0; press < count; press++) {
      await new Promise(done => requestAnimationFrame(done))
      await new Promise(done => setTimeout(done, Math.random() * 17))
      for (const type of ['keydown', 'keyup']) {
        canvas.dispatchEvent(new KeyboardEvent(type, { code: 'Enter', key: 'Enter', bubbles: true, cancelable: true }))
      }
    }
  }, count)
  await check('a-press-and-release-inside-one-frame-is-seen-once', async () => {
    const { presses, justPressed } = await change(() => pressWithinOneFrame(60))
    return { ok: only(presses, { main: 60 }), pressed: 60, counted: presses, countedByJustPressed: justPressed.main }
  })
  await check('the-same-with-several-fixed-steps-per-frame', async () => {
    await command({ op: 'slow', ms: 45 })
    const { presses, justPressed } = await change(() => pressWithinOneFrame(40))
    await command({ op: 'slow', ms: 0 })
    return { ok: only(presses, { main: 40 }), pressed: 40, counted: presses, countedByJustPressed: justPressed.main }
  })
  await check('a-held-key-does-not-trigger-again', async () => {
    await seen()
    let held
    const { presses } = await change(async () => {
      await keyboard.down('Enter')
      for (let repeat = 0; repeat < 12; repeat++) {
        await sleep(30)
        await keyboard.down('Enter')
      }
      held = (await state()).held
      await keyboard.up('Enter')
    })
    const repeats = (await seen()).filter(event => event.type === 'keydown' && event.repeat).length
    const after = (await state()).held
    return { ok: only(presses, { main: 1 }) && repeats === 12 && held.join() === 'main' && after.length === 0, counted: presses.main, repeats, held, after }
  })

  // ---- Wheel and pinch ----

  await check('the-wheel-zooms-the-same-in-pixel-and-line-mode', async () => {
    await mouse.move(600, 300)
    await seen()
    const pixels = (await change(() => driver.scrollPixels(-120))).zoom
    const lines = (await change(() => driver.scrollLines(-6))).zoom
    const pixelsBack = (await change(() => driver.scrollPixels(120))).zoom
    const linesBack = (await change(() => driver.scrollLines(6))).zoom
    const events = (await seen()).filter(event => event.type === 'wheel')
    return {
      ok: pixels > 0 && near(lines, pixels, 0.001) && near(pixelsBack, -pixels, 0.001) && near(linesBack, -pixels, 0.001)
        && events.map(event => event.mode).join() === '0,1,0,1' && events.every(event => event.prevented),
      zoom: { pixels, lines, pixelsBack, linesBack }, events,
    }
  })
  const pageZoom = () => page.evaluate(() => [visualViewport.scale, devicePixelRatio])
  await check('a-pinch-zooms-the-game-and-not-the-page', async () => {
    const before = await pageZoom()
    await seen()
    const closer = (await change(() => driver.pinch(1.5))).zoom
    const farther = (await change(() => driver.pinch(1 / 1.5))).zoom
    const after = await pageZoom()
    const events = (await seen()).filter(event => event.type === 'wheel')
    return {
      ok: near(closer, Math.log(1.5), 0.12) && near(farther, -Math.log(1.5), 0.12) && before.join() === after.join()
        && events.length > 4 && events.every(event => event.ctrl && event.prevented),
      magnification: { closer: round(Math.exp(closer)), farther: round(Math.exp(farther)) }, pageZoom: { before, after }, events: events.length,
    }
  })
  await check('control-the-same-pinch-enlarges-an-ordinary-page', async () => {
    const enlarged = await driver.onOrdinaryPage(async (plain, pinch) => {
      await pinch(1.5)
      await sleep(400)
      return plain.evaluate(() => visualViewport.scale)
    })
    await comeBack()
    return { ok: near(enlarged, 1.5, 0.05), enlarged: round(enlarged) }
  })
  /** Takes the style away with which the page forbids the browser to go back after a swipe. */
  const dropSwipeStyle = () => page.evaluate(() => {
    for (const element of [document.documentElement, document.body]) element.style.overscrollBehavior = 'auto'
  })
  let swipes = 0
  /** Swipes on a page with a history. Gives the milliseconds until the browser has gone back, or null if it stays. */
  async function goesBackAfterSwipe(target) {
    // Every swipe gets an entry of its own: behind it may be that of an earlier one
    const entry = ++swipes
    await target.evaluate(entry => history.pushState({ entry }, ''), entry)
    await driver.swipeBack()
    const end = Date.now()
    while (Date.now() - end < 3000) {
      if (await target.evaluate(() => history.state?.entry) !== entry) return Date.now() - end
      await sleep(50)
    }
    return null
  }
  await check('a-swipe-to-the-side-does-not-leave-the-page', async () => {
    if (!driver.swipeBack) throw new NotTested('the protocol cannot imitate the swipe with which this browser goes back')
    const wentBackAfterMs = await goesBackAfterSwipe(page)
    return { ok: wentBackAfterMs === null, wentBackAfterMs }
  })
  await check('control-the-same-swipe-leaves-an-ordinary-page', async () => {
    if (!driver.swipeBack) throw new NotTested('see the check above')
    const wentBackAfterMs = await driver.onOrdinaryPage(goesBackAfterSwipe)
    await comeBack()
    return { ok: wentBackAfterMs !== null, wentBackAfterMs }
  })

  // ---- Pointer ----

  /** Drags by 200 and 60 CSS pixels: 1 and 0.3 radians. */
  async function drag(button) {
    await mouse.move(500, 300)
    await mouse.down({ button })
    await mouse.move(700, 360, { steps: 12 })
    await mouse.up({ button })
  }
  const turned = orbit => near(orbit[0], 1, 0.03) && near(orbit[1], 0.3, 0.03)
  await check('a-right-drag-orbits', async () => {
    const { orbit, presses, clicks } = await change(() => drag('right'))
    return { ok: turned(orbit) && only(presses, {}) && clicks === 0, orbit, presses, clicks }
  })
  await check('alt-and-drag-orbits', async () => {
    const { orbit, presses, clicks } = await change(async () => {
      await keyboard.down('AltLeft')
      await drag('left')
      await keyboard.up('AltLeft')
    })
    return { ok: turned(orbit) && only(presses, {}) && clicks === 0, orbit, presses, clicks }
  })
  await check('a-right-drag-orbits-while-the-left-button-is-down', async () => {
    const { orbit, presses, clicks } = await change(async () => {
      await mouse.move(500, 300)
      await mouse.down({ button: 'left' })
      await mouse.down({ button: 'right' })
      await mouse.move(700, 360, { steps: 12 })
      await mouse.up({ button: 'right' })
      await mouse.move(500, 300, { steps: 4 })
      await mouse.up({ button: 'left' })
    })
    return { ok: turned(orbit) && only(presses, {}) && clicks === 1, orbit, presses, clicks }
  })
  await check('a-short-right-click-dodges', async () => {
    const { orbit, presses } = await change(() => mouse.click(600, 300, { button: 'right', delay: 60 }))
    return { ok: only(presses, { dodge: 1 }) && orbit.join() === '0,0', presses, orbit }
  })
  await check('no-context-menu-opens', async () => {
    const menus = (await seen()).filter(event => event.type === 'contextmenu')
    const open = driver.contextMenuIsOpen ? await driver.contextMenuIsOpen() : 'cannot be seen from outside'
    return { ok: menus.length >= 3 && menus.every(event => event.prevented) && open !== true, requests: menus.length, prevented: menus.filter(event => event.prevented).length, open }
  })
  await check('no-context-menu-opens-while-shift-is-down', async () => {
    let open
    const { presses } = await change(async () => {
      await keyboard.down('ShiftLeft')
      await mouse.click(600, 300, { button: 'right', delay: 60 })
      await keyboard.up('ShiftLeft')
      await sleep(300)
      open = driver.contextMenuIsOpen ? await driver.contextMenuIsOpen() : null
    })
    const menus = (await seen()).filter(event => event.type === 'contextmenu')
    if (open) {
      const { paused } = await state()
      await comeBack()
      throw new Limitation('Firefox opens its menu for Shift and right click without asking the page', { requests: menus.length, presses, paused })
    }
    return { ok: menus.length === 1 && menus[0].prevented && only(presses, { power2: 1, dodge: 1 }), requests: menus.length, presses }
  })

  // ---- Browser shortcuts ----

  await check('the-browser-keeps-its-shortcuts', async () => {
    const shortcuts = [
      'F1', 'F3', 'F5', 'F6', 'F11', 'F12', 'Ctrl+KeyR', 'Ctrl+KeyT', 'Ctrl+KeyW', 'Ctrl+KeyN', 'Ctrl+KeyL', 'Ctrl+KeyF', 'Ctrl+KeyP', 'Ctrl+Tab',
      'Ctrl+Shift+KeyI', 'Ctrl+Shift+KeyR', 'Ctrl+Equal', 'Ctrl+Minus', 'Ctrl+Digit0', 'Alt+ArrowLeft', 'Alt+Home', 'Meta+KeyR',
    ]
    // Events made by a script trigger nothing in the browser, but the page answers them as it answers real ones
    const taken = await page.evaluate(shortcuts => shortcuts.filter(shortcut => {
      const keys = shortcut.split('+')
      const event = new KeyboardEvent('keydown', {
        code: keys.at(-1), ctrlKey: keys.includes('Ctrl'), shiftKey: keys.includes('Shift'), altKey: keys.includes('Alt'), metaKey: keys.includes('Meta'),
        bubbles: true, cancelable: true,
      })
      document.getElementById('game').dispatchEvent(event)
      return event.defaultPrevented
    }), shortcuts)
    return { ok: taken.length === 0, shortcuts, taken }
  })
  await check('the-game-takes-its-own-keys', async () => {
    await seen()
    const keys = ['Enter', 'NumpadEnter', 'Tab', 'ShiftLeft', 'ShiftRight', 'Space', 'AltLeft', 'KeyP', 'KeyP']
    for (const key of keys) await keyboard.press(key)
    await frames(4)
    const taken = (await seen()).filter(event => event.type === 'keydown' && event.prevented).map(event => event.code)
    return { ok: taken.join() === keys.join(), taken }
  })

  // ---- Full screen ----

  await check('f-enters-full-screen', async () => {
    const small = await page.evaluate(() => [innerWidth, innerHeight])
    await keyboard.press('KeyF')
    await until('full screen', now => now.fullscreen)
    await until('the window grows', () => driver.windowIsFullscreen())
    const large = await page.evaluate(() => [innerWidth, innerHeight])
    const { presses } = await change(() => keyboard.press('Enter'))
    const { paused } = await state()
    return { ok: large[1] > small[1] && only(presses, { main: 1 }) && !paused, small, large, enterWorks: presses.main === 1 }
  })
  await check('leaving-full-screen-pauses', async () => {
    await seen()
    await driver.leaveFullscreen()
    const { interruption } = await until('pause', now => now.paused && !now.fullscreen)
    const events = (await seen()).filter(event => ['keydown', 'fullscreenchange'].includes(event.type)).map(event => event.code ?? event.type)
    const windowed = !(await driver.windowIsFullscreen())
    await resume()
    return { ok: interruption === 'FullscreenLeft' && windowed, interruption, events }
  })
  await check('leaving-full-screen-with-f-pauses-too', async () => {
    await keyboard.press('KeyF')
    await until('full screen', now => now.fullscreen)
    await sleep(700)
    await keyboard.press('KeyF')
    const { interruption } = await until('pause', now => now.paused && !now.fullscreen)
    await resume()
    return { ok: interruption === 'FullscreenLeft', interruption }
  })

  // ---- Delay ----

  await check('delay-from-dom-event-to-fixed-step', async () => {
    await command({ op: 'reset' })
    for (let press = 0; press < 100; press++) {
      await keyboard.press('Enter')
      await sleep(5 + Math.random() * 30)
    }
    await frames(4)
    const { delay, presses, stepsPerFrame, frames: count } = await state()
    return {
      ok: presses.main === 100 && delay.count === 100,
      milliseconds: { median: round(delay.median), p95: round(delay.p95), largest: round(delay.max) },
      presses: delay.count, framesWithSteps: { none: stepsPerFrame[0], one: stepsPerFrame[1], two: stepsPerFrame[2], more: stepsPerFrame[3] }, frames: count,
    }
  })

  // ---- Checklist for the trackpad ----

  /** What a line of the list shows: `ok`, `bad` or no mark yet, and the remark below the text. */
  const line = name => page.evaluate(name => {
    const line = document.querySelector(`[data-step=${name}]`)
    return { mark: line.className, remark: line.querySelector('small')?.textContent ?? null }
  }, name)
  const finished = () => page.evaluate(() => !document.getElementById('finished').hidden)
  /**
   * Two fingers that move quickly to the side, as a page sees them that keeps the swipe from the browser. The settings of
   * the trackpad decide whether fingers to the right give `deltaX` > 0, as on this laptop, or < 0 (natural scrolling).
   */
  async function swipe(way) {
    for (let event = 0; event < 4; event++) await driver.scrollPixels(0, way * 300)
    // Longer than the list waits for the browser to go back
    await sleep(1900)
  }
  const tap = () => mouse.click(500, 300, { delay: 60 })
  const secondaryTap = () => mouse.click(500, 300, { button: 'right', delay: 60 })
  /** A menu that opens whatever the page does. A script asks for it: a real one would swallow all input that follows. */
  const openMenu = () => page.evaluate(() => {
    document.getElementById('game').dispatchEvent(new PointerEvent('contextmenu', { bubbles: true, cancelable: false }))
  })

  await check('the-manual-checklist-ticks-itself-off', async () => {
    await load('?manual')
    await mouse.move(500, 300)
    let halfway
    const steps = {
      scroll: async () => { await driver.scrollPixels(-120); await sleep(300); await driver.scrollPixels(120) },
      pinch: async () => { await driver.pinch(1.5); await sleep(300); await driver.pinch(1 / 1.5) },
      tap,
      secondary: secondaryTap,
      orbit: () => drag('right'),
      swipe: async () => {
        await swipe(1)
        halfway = await line('swipe')
        await swipe(-1)
      },
      hold: async () => {
        await keyboard.down('Enter')
        for (let repeat = 0; repeat < 16; repeat++) {
          await sleep(100)
          await keyboard.down('Enter')
        }
        await keyboard.up('Enter')
      },
      fullscreen: async () => {
        await keyboard.press('KeyF')
        await until('full screen', now => now.fullscreen)
        await sleep(700)
        await driver.leaveFullscreen()
        await until('pause', now => now.paused)
      },
    }
    const before = await Promise.all(Object.keys(steps).map(line))
    const after = {}
    for (const [name, act] of Object.entries(steps)) {
      await act()
      await sleep(450)
      after[name] = (await line(name)).mark
    }
    const results = received()?.results ?? {}
    return {
      ok: before.every(({ mark }) => mark === '') && halfway.mark === '' && Object.values(after).every(mark => mark === 'ok')
        && await finished() && Object.keys(steps).every(name => results[name]?.ok),
      steps: after, swipeOneWayOnly: halfway, finished: await finished(), received: results,
    }
  })
  await check('the-manual-checklist-is-finished-although-a-line-fails', async () => {
    // On the page of the check above, on which every line is ticked by now
    await openMenu()
    await sleep(300)
    const secondary = await line('secondary')
    const saved = received()?.results.secondary
    return { ok: secondary.mark === 'bad' && saved?.ok === false && await finished(), secondary, saved, finished: await finished() }
  })
  await check('the-swipe-line-ticks-with-natural-scrolling-too', async () => {
    await load('?manual')
    await mouse.move(500, 300)
    // There is nothing to go back to yet, so it proves nothing that the page stays
    await swipe(-1)
    const beforeTheFirstClick = await line('swipe')
    await tap()
    await swipe(-1)
    const oneWayOnly = await line('swipe')
    await swipe(1)
    const bothWays = await line('swipe')
    return { ok: beforeTheFirstClick.mark === '' && oneWayOnly.mark === '' && bothWays.mark === 'ok', beforeTheFirstClick, oneWayOnly, bothWays }
  })
  await check('a-slip-is-no-failure-in-the-manual-checklist', async () => {
    // Still on that page. What the list does not count as a failure would otherwise stay on it for good
    const slips = {
      twoTaps: ['tap', async () => { await tap(); await tap() }],
      aLongPress: ['secondary', () => mouse.click(500, 300, { button: 'right', delay: 600 })],
      aPressThatTrembles: ['secondary', async () => {
        await mouse.down({ button: 'right' })
        await mouse.move(512, 300)
        await mouse.move(500, 300)
        await mouse.up({ button: 'right' })
      }],
    }
    const after = {}
    for (const [slip, [name, act]] of Object.entries(slips)) {
      await act()
      await sleep(500)
      after[slip] = await line(name)
    }
    return { ok: Object.values(after).every(({ mark }) => mark !== 'bad'), after }
  })
  await check('a-failure-stays-in-the-manual-checklist', async () => {
    // With the messages of the engine and without its style, nothing keeps menu, swipe and pinch from the browser
    await load('?manual&source=engine')
    await dropSwipeStyle()
    await tap()
    // The list does not judge a press that follows another one at once
    await sleep(300)
    const marks = { secondary: [], swipe: [], pinch: [] }
    async function after(name, act) {
      await act()
      await sleep(500)
      marks[name].push((await line(name)).mark)
    }
    // Success, failure, success
    await page.evaluate(() => window.addEventListener('contextmenu', event => event.preventDefault()))
    await after('secondary', secondaryTap)
    await after('secondary', openMenu)
    await after('secondary', secondaryTap)
    await after('swipe', async () => {
      if (driver.swipeBack) {
        await driver.swipeBack()
      } else {
        await driver.scrollPixels(0, -300)
        await page.evaluate(() => history.back())
      }
      await until('the list notices that the browser went back', async () => (await line('swipe')).mark !== '')
    })
    await after('swipe', async () => { await tap(); await swipe(1); await swipe(-1) })
    // The page is enlarged and gets its old size back
    const sizes = []
    for (const scale of [1.5, 1 / 1.5]) {
      await after('pinch', () => driver.pinch(scale))
      sizes.push(round((await pageZoom())[0]))
    }
    const results = received()?.results ?? {}
    const saved = Object.fromEntries(Object.keys(marks).map(name => [name, results[name]]))
    return {
      ok: marks.secondary.join() === 'ok,bad,bad' && marks.swipe.join() === 'bad,bad' && marks.pinch.join() === 'bad,bad'
        && near(sizes[0], 1.5, 0.05) && near(sizes[1], 1, 0.05) && Object.values(saved).every(result => result?.ok === false),
      marks, sizeOfThePage: sizes, swipedBy: driver.swipeBack ? 'the fingers' : 'a script', saved,
    }
  })

  // ---- Own listeners or the events of the engine ----

  /** What becomes of the inputs on which the two sources differ. These are observations, not checks. */
  async function observe(query) {
    await load(query)
    await mouse.move(600, 300)
    const pixels = (await change(() => driver.scrollPixels(-120))).zoom
    const lines = (await change(() => driver.scrollLines(-6))).zoom
    const magnification = Math.exp((await change(() => driver.pinch(1.5))).zoom)
    await keyboard.press('KeyF')
    await until('full screen', () => page.evaluate(() => document.fullscreenElement !== null))
    await until('the window grows', () => driver.windowIsFullscreen())
    await driver.leaveFullscreen()
    await until('the window shrinks', async () => !await driver.windowIsFullscreen())
    await sleep(300)
    const leavingFullScreenPauses = (await state()).paused
    if (leavingFullScreenPauses) await resume()
    let pressesToReturnToFullScreen = 0
    while (pressesToReturnToFullScreen < 4 && !await page.evaluate(() => document.fullscreenElement !== null)) {
      await keyboard.press('KeyF')
      await sleep(600)
      pressesToReturnToFullScreen += 1
    }
    await driver.leaveFullscreen()
    await sleep(600)
    if ((await state()).paused) await resume()
    await page.evaluate(() => document.body.appendChild(document.createElement('button')).focus())
    await frames(4)
    const focusOnAButtonOfThePagePauses = (await state()).paused
    const { presses } = await change(() => keyboard.press('Enter'))
    const leaving = {}
    if (driver.swipeBack) {
      await mouse.click(600, 300)
      leaving.aSwipeLeavesThePageAfterMs = await goesBackAfterSwipe(page)
      await dropSwipeStyle()
      leaving.withoutTheStyleOfThePageAfterMs = await goesBackAfterSwipe(page)
    }
    return {
      ...leaving, sixLinesZoomLikeThisManyPixels: Math.round(lines / pixels * 120), pinchTo150PercentMagnifiesBy: round(magnification),
      leavingFullScreenPauses, pressesToReturnToFullScreen,
      focusOnAButtonOfThePagePauses, enterCountsWhileAButtonOfThePageHasTheFocus: presses.main,
    }
  }
  const comparison = {}
  for (const [source, query] of [['ownListeners', ''], ['engineEvents', '?source=engine']]) {
    comparison[source] = await observe(query)
    await undisturbed('during the comparison')
  }
  return { checks: results, comparison }
}

/** Runs in the page and keeps its own record, so that the game is not its own witness. */
function watch() {
  window.__seen = []
  window.__blurs = 0
  window.addEventListener('blur', event => { if (event.target === window) window.__blurs += 1 }, true)
  const watch = (target, type, describe, capture = true) => target.addEventListener(type, event => {
    const entry = { type, ...describe?.(event) }
    window.__seen.push(entry)
    // All listeners have run by then
    if (event.cancelable) setTimeout(() => { entry.prevented = event.defaultPrevented })
  }, { capture, passive: true })
  watch(window, 'keydown', event => ({ code: event.code, repeat: event.repeat }))
  // After the game: Firefox gives the units for which the first reader asks
  watch(window, 'wheel', event => ({ mode: event.deltaMode, y: event.deltaY, ctrl: event.ctrlKey, trusted: event.isTrusted }), false)
  watch(window, 'contextmenu')
  watch(document, 'visibilitychange', () => ({ visibility: document.visibilityState }))
  watch(document, 'fullscreenchange', () => ({ on: document.fullscreenElement !== null }))
  for (const type of ['blur', 'focus']) {
    window.addEventListener(type, event => { if (event.target === window) window.__seen.push({ type }) }, true)
  }
}
