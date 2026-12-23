// The acceptance criteria of a browser run as rules over its report. Pure, so that the rules have tests of their own.

const FEWEST_FRAMES = 60
/** The engine's name for the graphics interface of each bundle. */
const BACKENDS = { gl: 'Gl', gpu: 'BrowserWebGpu' }

/**
 * @param report    what tools/open.mjs brings back from the page
 * @param expected  bundle and reason of the choice (bundle null: nothing can start); messages the player sees; outcome `runs`
 *                  (default), `waits` for a click or `fails`; pixels [width, height] of the canvas; `pageErrors` when they
 *                  belong to the case
 * @returns {{ rule: string, ok: boolean, found: unknown }[]}
 */
export function judge(report, expected) {
  const { state = {}, messages } = report.value ?? {}
  const { boot = {} } = state
  const rules = []
  const rule = (name, ok, found) => rules.push({ rule: name, ok: Boolean(ok), found: found ?? null })

  rule('page opened', report.value && !report.failure, report.failure)
  if (!expected.pageErrors) rule('no page error', report.errors?.length === 0, report.errors)
  rule(`reason ${expected.reason}`, boot.choice?.reason === expected.reason, boot.choice?.reason)
  const shown = messages?.map(message => message.name)
  const wanted = expected.messages ?? []
  rule(`messages [${wanted.join(', ')}]`, shown && String(shown) === String(wanted), shown)
  if (wanted.length > 1) rule('messages do not cover each other', messages && !anyOverlap(messages.map(message => message.box)), messages)
  rule('loading line gone', report.value?.loading === false, report.value?.loading)
  if (expected.bundle === null) {
    rule('no bundle', boot.choice?.bundle === null && !state.ready, boot.choice?.bundle)
    return rules
  }
  if (expected.outcome === 'waits') {
    const waiting = boot.choice?.bundle === expected.bundle && boot.timeline && boot.timeline.started === undefined
    rule(`bundle ${expected.bundle} waits for the player`, waiting, boot)
    return rules
  }
  if (expected.outcome === 'fails') {
    rule(`bundle ${expected.bundle} fails with a reason`, boot.choice?.bundle === expected.bundle && boot.failure && !state.ready, boot)
    return rules
  }

  const running = { chosen: boot.choice?.bundle, running: state.bundle, backend: state.backend }
  rule(`bundle ${expected.bundle}`, running.chosen === expected.bundle && running.running === expected.bundle
    && running.backend === BACKENDS[expected.bundle], running)
  rule('ready', state.ready === true, state.ready)
  rule(`at least ${FEWEST_FRAMES} frames`, state.frames >= FEWEST_FRAMES, state.frames)
  const complaints = [state.error, ...(state.pipelines?.failed ?? []), ...(state.log ?? []).filter(line => line.startsWith('ERROR'))]
    .filter(Boolean)
  rule('no engine error', state.pipelines && complaints.length === 0, complaints)
  const { canvas, css, engineSize, dpr } = state
  rule('canvas = CSS x DPR within 1 px', canvas && near(canvas.width, css.width * dpr) && near(canvas.height, css.height * dpr),
    { canvas, css, dpr })
  rule('engine draws the canvas size', canvas && engineSize.width === canvas.width && engineSize.height === canvas.height, engineSize)
  if (expected.pixels) {
    const [width, height] = expected.pixels
    rule(`canvas ${width}x${height}`, canvas && near(canvas.width, width) && near(canvas.height, height), canvas)
  }
  return rules
}

const near = (a, b) => Math.abs(a - b) <= 1

const overlap = (a, b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
const anyOverlap = boxes => boxes.some((box, i) => boxes.slice(i + 1).some(other => overlap(box, other)))
