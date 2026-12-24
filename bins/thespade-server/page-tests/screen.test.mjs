// The rules of web/boot.js for full screen: `node --test bins/thespade-server/page-tests/*.mjs`. Belongs there as it is (integrator).
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { fillScreen } from '../../../web/boot.js'

/** A window with a clock that is set by hand. */
function device({ isAllowed = true, hasLock = true, agrees = true } = {}) {
  const listeners = {}
  const listen = (name, listener) => { (listeners[name] ??= []).push(listener) }
  const did = []
  const document = {
    fullscreenEnabled: isAllowed, fullscreenElement: null, hidden: false, addEventListener: listen,
    documentElement: {
      requestFullscreen(options) {
        did.push('full', options.navigationUI)
        return agrees ? Promise.resolve(turn(true)) : Promise.reject(new TypeError('not now'))
      },
    },
  }
  if (!isAllowed) delete document.documentElement.requestFullscreen
  const lock = way => { did.push(way); return Promise.reject(new Error('this device cannot')) }
  const window = { document, now: 5000, addEventListener: listen, performance: { now: () => window.now }, screen: hasLock ? { orientation: { lock } } : {} }
  const happen = name => listeners[name]?.forEach(listener => listener({}))
  const turn = isFull => {
    document.fullscreenElement = isFull ? document.documentElement : null
    happen('fullscreenchange')
  }
  const hide = isHidden => {
    document.hidden = isHidden
    happen('visibilitychange')
  }
  fillScreen(window)
  return { window, did, touch: () => happen('touchend'), turn, hide }
}

test('the first finger that lifts asks for the whole screen, laid on its side, and no other one does', () => {
  const { did, touch } = device()
  assert.deepEqual(did, [])
  touch()
  assert.deepEqual(did, ['full', 'hide', 'landscape'])
  touch()
  assert.equal(did.length, 3)
})

test('a phone without full screen, without a lock, or with a browser that refuses is left as it is', async () => {
  const phone = device({ isAllowed: false })
  phone.touch()
  assert.deepEqual(phone.did, [])
  const tablet = device({ hasLock: false })
  tablet.touch()
  assert.deepEqual(tablet.did, ['full', 'hide'])
  const stubborn = device({ agrees: false })
  stubborn.touch()
  stubborn.touch()
  // Nothing was thrown, and the next tap tries again.
  await new Promise(done => setTimeout(done, 5))
  assert.deepEqual(stubborn.did, ['full', 'hide', 'full', 'hide'])
})

test('whoever leaves full screen is not asked again, until he goes back himself', () => {
  const { window, did, touch, turn } = device()
  touch()
  window.now += 60_000
  turn(false)
  touch()
  assert.equal(did.filter(what => what === 'full').length, 1)
  // With the option of the game
  turn(true)
  window.now += 60_000
  assert.equal(did.at(-1), 'landscape')
})

test('a phone that leaves full screen because the player looks at something else gets it back, in whatever order it reports that', () => {
  const leave = [
    ({ hide, turn }) => { hide(true); turn(false); hide(false) },
    ({ hide, turn, window }) => { turn(false); window.now += 300; hide(true); window.now += 60_000; hide(false) },
    ({ hide, turn, window }) => { hide(true); window.now += 60_000; hide(false); window.now += 300; turn(false) },
  ]
  for (const go of leave) {
    const phone = device()
    phone.touch()
    phone.window.now += 60_000
    go(phone)
    phone.window.now += 5000
    phone.touch()
    assert.equal(phone.did.filter(what => what === 'full').length, 2, String(go))
  }
})
