// The part of the test that needs a hand on the real trackpad. Every step looks at what the browser reported and at
// what the game made of it, and then ticks itself off or says what went wrong.
//
// For the real device this is the only evidence. So a failure stays until the page is loaded again, whatever succeeds
// before or after it. And because it stays, a slip of the hand must not count as one: it only leaves a hint.

const STEPS = {
  scroll: 'Scorri con due dita, prima in su e poi in giù: la telecamera si avvicina e si allontana.',
  pinch: 'Pizzica con due dita, prima allargandole e poi stringendole: si muove la telecamera, non la pagina.',
  tap: 'Tocca una volta con un dito: il numero dei clic aumenta di uno.',
  secondary: 'Tocca una volta con due dita: il personaggio salta e non si apre nessun menu.',
  orbit: 'Tieni premuto Alt, premi il trackpad e trascina, oppure trascina con il tasto destro: la telecamera gira.',
  swipe: 'Scorri veloce con due dita per tutta la larghezza del trackpad, prima verso destra e poi verso sinistra: la pagina resta dov’è.',
  hold: 'Tieni premuto Invio per due secondi: l’azione principale conta una volta sola.',
  fullscreen: 'Premi F e poi Esc: la scena va a schermo intero, poi torna com’era e va in pausa.',
}
/** A press that stays within this many CSS pixels and milliseconds is a tap, as in `pointer.rs`. */
const TAP_TRAVEL = 6
const TAP_TIME = 400
/** A press that turns the camera by this angle is a drag. */
const DRAG_ANGLE = 0.5
/** CSS pixels of a swipe, twice as many as Firefox needs to go back. What Chrome needs, no program could find out. */
const SWIPE = 600
/** Milliseconds without movement after which a new swipe begins */
const PAUSE = 500
/** Milliseconds after a swipe that make a success of it, if the browser has not gone back. Later is still a failure. */
const STAYS = 1500
/** Milliseconds after a pinch in which a change of the size of the page is its doing */
const RESIZES = 3000
/** Milliseconds for which Enter has to stay down, long enough for the keyboard to start repeating. */
const HOLD = 1500
/** Raw wheel events to keep of each kind */
const SAMPLES = 300

export function checklist(state) {
  const list = document.querySelector('#checklist ol')
  const lines = Object.fromEntries(Object.entries(STEPS).map(([name, text]) => {
    const line = list.appendChild(document.createElement('li'))
    line.dataset.step = name
    line.textContent = text
    return [name, line]
  }))
  document.getElementById('checklist').hidden = false

  const results = {}
  /** Raw values of the real device, for tuning: wheel events as [time, kind, deltaX, deltaY, deltaMode] */
  const samples = { wheel: [], presses: [] }

  function show(name, mark, remark) {
    lines[name].className = mark
    lines[name].textContent = STEPS[name]
    if (remark) lines[name].appendChild(document.createElement('small')).textContent = remark
  }
  /** Says what is missing on a line that has no result yet. */
  function hint(name, remark) {
    if (!results[name]) show(name, '', remark)
  }
  /** A success counts only as the first result of a line. A failure is never taken back; a different one is added. */
  function settle(name, ok, detail) {
    const earlier = results[name]
    if (earlier && (ok || earlier.detail.includes(detail))) return
    results[name] = { ok, detail: earlier && !earlier.ok ? `${earlier.detail} ${detail}` : detail }
    show(name, ok ? 'ok' : 'bad', ok ? '' : results[name].detail)
    document.getElementById('finished').hidden = !Object.keys(STEPS).every(step => results[step])
    send()
  }
  // One report after the other: one that overtakes the next would undo it. Only the server of manual.mjs keeps them; on
  // any other server the page itself is enough
  let sent = Promise.resolve()
  function send() {
    sent = sent.then(() => fetch('manual-result', { method: 'POST', body: JSON.stringify(report()) })).catch(() => {})
  }
  const report = () => ({
    loadedAt: new Date(performance.timeOrigin).toISOString(), at: new Date().toISOString(),
    browser: 'brave' in navigator ? 'brave' : /Firefox/.test(navigator.userAgent) ? 'firefox' : 'chrome',
    version: navigator.userAgent, pixelRatio: devicePixelRatio, steps: STEPS, results, samples, state: state(),
  })

  const listen = (type, listener) => window.addEventListener(type, listener, { capture: true, passive: true })

  // ---- Scroll, pinch and swipe ----

  let kind = null
  const latest = { scroll: -Infinity, pinch: -Infinity, swipe: -Infinity }
  const kept = { scroll: 0, pinch: 0, swipe: 0 }
  /** These gestures have to go both ways. Which way is which depends on the settings of the trackpad. */
  const ways = { scroll: new Set(), pinch: new Set(), swipe: new Set() }
  function wentBothWays(name, way) {
    if (ways[name].add(way).size === 2) return true
    hint(name, 'Ora nell’altro verso.')
    return false
  }

  let swiped = 0
  /** Whether two fingers have moved to the side and nothing was pressed since */
  let sideways = false
  /** A page that stays proves something only if there is another one behind it. */
  let canGoBack = false
  // Browsers skip an entry that was made before the person did anything on the page
  listen('pointerup', () => {
    if (!canGoBack) history.pushState(null, '')
    canGoBack = true
  })
  // The only sign of it, however late it comes: of a swipe with which Firefox goes back, the page sees nothing but the
  // first event, and that can be seconds old by now
  window.addEventListener('popstate', () => {
    canGoBack = false
    if (sideways) settle('swipe', false, 'Il browser è tornato alla pagina precedente.')
  })
  listen('wheel', event => {
    const { deltaX, deltaY, deltaMode } = event
    const at = performance.now()
    kind = event.ctrlKey ? 'pinch' : Math.abs(deltaX) > Math.abs(deltaY) ? 'swipe' : 'scroll'
    if (kept[kind]++ < SAMPLES) samples.wheel.push([Math.round(event.timeStamp), kind, deltaX, deltaY, deltaMode])
    if (kind === 'swipe') {
      sideways = true
      // The fingers paused or turned round
      if (at - latest.swipe > PAUSE || swiped * deltaX < 0) swiped = 0
      swiped += deltaX
      if (Math.abs(swiped) >= SWIPE) {
        if (canGoBack) wentBothWays('swipe', Math.sign(deltaX))
        else hint('swipe', 'Prima fai clic sulla scena, poi riprova.')
      }
    }
    latest[kind] = at
  })

  // ---- Tap and drag ----

  /** The press that is going on, and the last one that has ended while the game has not acted on it yet */
  let press = null
  let released = null
  listen('pointerdown', event => {
    sideways = false
    // Two presses close together: nobody can tell which one the game counted, so neither is judged
    const alone = !press && !released
    if (released) released.judge = null
    press = { button: event.button, alt: event.altKey, at: event.timeStamp, x: event.clientX | 0, y: event.clientY | 0, travel: 0, before: state(), alone }
  })
  /** The largest distance from the start, in whole pixels as the game counts them */
  function move(event) {
    if (press) press.travel = Math.max(press.travel, Math.hypot((event.clientX | 0) - press.x, (event.clientY | 0) - press.y))
  }
  listen('pointermove', move)
  listen('pointercancel', () => { press = null })
  listen('pointerup', event => {
    if (!press) return
    move(event)
    const { button, alt, at, travel, before, alone } = press
    press = null
    const milliseconds = event.timeStamp - at
    const measured = `${Math.round(milliseconds)} ms, ${Math.round(travel)} px`
    samples.presses.push({ button, alt, milliseconds: Math.round(milliseconds), travel: Math.round(travel) })
    function judge(now) {
      const turned = Math.hypot(now.orbit[0] - before.orbit[0], now.orbit[1] - before.orbit[1])
      if (turned >= DRAG_ANGLE) {
        settle('orbit', true, alt ? 'con Alt' : 'con il tasto destro')
      } else if (button === 2) {
        const count = now.presses.dodge - before.presses.dodge
        if (count === 0 && (travel > TAP_TRAVEL || milliseconds > TAP_TIME)) hint('secondary', `Non era un tocco breve: ${measured}.`)
        else settle('secondary', count === 1, count === 1 ? measured : `Schivate contate: ${count}.`)
      } else if (button === 0 && !alt && travel <= TAP_TRAVEL) {
        const count = now.clicks - before.clicks
        settle('tap', count === 1, count === 1 ? measured : `Clic contati: ${count}.`)
      }
    }
    // While the game is paused, a press only continues it
    const { frames, steps } = state()
    released = { frames, steps, judge: alone && !before.paused ? judge : null }
  })
  listen('contextmenu', event => setTimeout(() => {
    if (!event.defaultPrevented) settle('secondary', false, 'Si è aperto il menu del browser.')
  }))

  // ---- Enter ----

  let hold = null
  listen('keydown', event => {
    sideways = false
    if (event.code !== 'Enter') return
    // Until the key comes up, everything is a repetition, whether the browser says so or not
    if (hold) hold.repeats += 1
    else if (!event.repeat) hold = { at: event.timeStamp, before: state(), repeats: 0 }
  })
  listen('keyup', event => {
    if (event.code !== 'Enter' || !hold) return
    const { at, before, repeats } = hold
    hold = null
    if (before.paused || event.timeStamp - at < HOLD) return
    const count = state().presses.main - before.presses.main
    settle('hold', count === 1, count === 1 ? `ripetizioni ignorate: ${repeats}` : `Ha contato ${count} volte.`)
  })
  // Nobody reports what comes up while another window has the focus
  listen('blur', () => {
    hold = null
    press = null
  })

  const pageSize = () => visualViewport.scale * devicePixelRatio
  let sizeBefore = pageSize()
  let before = state()
  /** Judges what has happened since the previous call. `now` is the state of the game. */
  return now => {
    const since = gesture => performance.now() - latest[gesture]
    if (since('pinch') > RESIZES) sizeBefore = pageSize()
    else if (Math.abs(pageSize() - sizeBefore) > 0.01) settle('pinch', false, 'Si è ingrandita anche la pagina.')

    const zoom = now.zoom - before.zoom
    if (zoom !== 0 && (kind === 'scroll' || kind === 'pinch') && wentBothWays(kind, Math.sign(zoom))) settle(kind, true, 'nei due versi')
    if (ways.swipe.size === 2 && since('swipe') > STAYS) settle('swipe', true, 'la pagina è rimasta')

    // Every step acts on all that happened before its frame. A pause in between spoils the comparison
    if (released && (now.paused || (now.frames > released.frames && now.steps > released.steps))) {
      if (!now.paused) released.judge?.(now)
      released = null
    }
    if (before.fullscreen && !now.fullscreen) {
      settle('fullscreen', now.paused, now.paused ? 'uscita e pausa' : 'Il gioco non è andato in pausa.')
    }
    before = now
  }
}
