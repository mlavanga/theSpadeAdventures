// Starts the bundle and offers window.__thespade (plan section 6.8). The switches in the address go to the bundle as they
// are; see src/config.rs.
import init, { command, state } from './gl/spike-s2-forest.js'

const switches = new URLSearchParams(location.search)
const isOn = name => ['', '1', 'on'].includes(switches.get(name))

const hooks = {
  ready: false,
  benchResult: null,
  state: () => (hooks.ready ? JSON.parse(state()) : { phase: 'loading' }),
  command: json => command(typeof json === 'string' ? json : JSON.stringify(json)),
}
window.__thespade = hooks

// The bundle calls this at the start of every phase.
window.__onPhase = phase => {
  if (phase === 'warmup') hooks.ready = true
  if (phase === 'recording') frameRecorder.start({ count: isOn('count'), gpu: isOn('gpu') })
  if (phase === 'done') {
    const wasm_memory_mb = Math.round(memory.buffer.byteLength / 2 ** 20)
    hooks.benchResult = { ...hooks.state(), recorder: frameRecorder.stop(), wasm_memory_mb }
  }
}

// At a desktop scale of 110 % Chrome lays a full-screen page out one device pixel taller than the screen. The stage stops
// at the screen, so that canvas pixels and screen pixels are the same.
const devicePixels = size => Math.round(size * devicePixelRatio)
const fitStage = () => {
  const height = Math.min(devicePixels(visualViewport.height), devicePixels(screen.height))
  document.getElementById('stage').style.height = `${height / devicePixelRatio}px`
}
fitStage()
addEventListener('resize', fitStage)

const { memory } = await init({ module_or_path: new URL('gl/spike-s2-forest_bg.wasm', import.meta.url) })
