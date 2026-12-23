// The effect matrix: which configurations are run, and what a run says about its effects. Three things have to agree: what
// the renderer draws (state dump), what the engine says (its log) and what the picture shows (difference to the same scene
// without the effect). Pure, so that the rules have tests of their own.

/** The names of `src/effects.rs`, in its order. */
export const EFFECTS = ['shadows', 'hdr', 'fxaa', 'smaa', 'taa', 'bloom', 'fog', 'volumetric', 'ssao', 'contact', 'atmosphere']

/** Reads a list like the program does: 'shadows:3,taa'. */
export function readList(fx) {
  const effects = fx === 'none' ? [] : fx.split(',').map(item => item.split(':')[0])
  return { effects, cascades: Number(fx.match(/shadows:(\d)/)?.[1] ?? 0) }
}

const alone = (effect, base = 'shadows', fx = `${base === 'hdr' ? 'shadows:1,hdr' : 'shadows:1'},${effect}`) => ({ fx, base, judges: [effect] })
const tier = fx => ({ fx, base: 'none', judges: readList(fx).effects })

/**
 * `base` is the configuration whose picture this one is compared with, `judges` the effects that the verdict is about. Bloom
 * and the atmosphere switch on the floating-point target, so they are compared with `hdr`. The tiers are those of the plan
 * (section 6.4): single effects say nothing about their sum, because a shader stage has a limited number of textures.
 */
export const CONFIGURATIONS = {
  none: { fx: 'none' },
  shadows: { fx: 'shadows:1', base: 'none', judges: ['shadows'] },
  // The same run again: what differs here is noise.
  'shadows-again': { fx: 'shadows:1', base: 'shadows' },
  'shadows-2': { fx: 'shadows:2', base: 'shadows', judges: ['shadows'] },
  'shadows-3': { fx: 'shadows:3', base: 'shadows', judges: ['shadows'] },
  'shadows-4': { fx: 'shadows:4', base: 'shadows', judges: ['shadows'] },
  fxaa: alone('fxaa'),
  smaa: alone('smaa'),
  taa: alone('taa'),
  fog: alone('fog'),
  volumetric: alone('volumetric'),
  ssao: alone('ssao'),
  contact: alone('contact'),
  hdr: alone('hdr'),
  bloom: alone('bloom', 'hdr'),
  atmosphere: alone('atmosphere', 'hdr'),
  'tier-0': tier('shadows:1,fxaa,fog'),
  'tier-1': tier('shadows:2,hdr,fxaa,bloom,fog'),
  'tier-1-one-cascade': tier('shadows:1,hdr,fxaa,bloom,fog'),
  'tier-2': tier('shadows:3,hdr,taa,bloom,fog,volumetric,ssao,contact'),
  'tier-3': tier('shadows:4,hdr,taa,bloom,fog,volumetric,ssao,contact,atmosphere'),
}

/** What the pinned engine says when it refuses an effect. The other effects are never refused, only drawn or not. */
const REFUSALS = {
  shadows: /number of cascades configured for a directional light exceeds the supported limit/,
  ssao: /ScreenSpaceAmbientOcclusionPlugin not loaded/,
  atmosphere: /AtmospherePlugin not loaded/,
}

export const percent = share => `${(share * 100).toFixed(1)} %`

/**
 * @param report      what tools/open.mjs brings back
 * @param bundle      the program that was meant to run: gl, gpu or native
 * @param effects     the effects that the verdict is about, one or a whole tier
 * @param cascades    how many were asked for
 * @param difference  compare() with the picture without these effects
 * @param noise       compare() of two runs without any change
 * @returns {{ verdict: 'works' | 'not available' | 'broken', why: string }}
 */
export function judge({ report, bundle, effects, cascades, difference, noise }) {
  const { state } = report.value ?? {}
  const complaint = report.failure ?? state?.boot?.request.gpuFailure ?? state?.error ?? state?.pipelines?.failed?.[0]
    ?? state?.log?.find(line => line.startsWith('ERROR')) ?? report.errors?.[0]
  const cut = effects.includes('shadows') && state?.cascades?.active < cascades
  const missing = effects.filter(effect => (effect === 'shadows' ? cut : !state?.effects?.[effect]?.active))
  const refusals = missing.map(effect => ({ effect, line: state?.log?.find(line => REFUSALS[effect]?.test(line)) }))
  const refused = refusals.filter(({ line }) => line)
  const said = refused.map(({ effect, line }) => {
    if (effect === 'shadows') return `${state.cascades.active} of ${cascades} cascades. ${line}`
    return effects.length > 1 ? `without ${effect}: ${line}` : line
  }).join(' ')
  const refusedAll = effects.length > 0 && refused.length === effects.length

  if (complaint && refusedAll) return { verdict: 'not available', why: `${said} Asking for it anyway stops the renderer: ${complaint}` }
  if (complaint) return { verdict: 'broken', why: complaint }
  if (!state?.ready) return { verdict: 'broken', why: 'never drew a complete frame' }
  if (state.bundle !== bundle) return { verdict: 'broken', why: `ran on ${state.bundle} instead of ${bundle}` }
  if (!difference || !noise) return { verdict: 'broken', why: 'there is no picture to compare' }

  const silent = refusals.filter(({ line }) => !line).map(({ effect }) => effect)
  if (silent.length) return { verdict: 'broken', why: `the renderer does not draw ${silent.join(', ')} and the engine gives no reason` }
  const seen = difference.changed > noise.changed
  if (refused.length) {
    const harm = refusedAll && seen ? ` Asking for it anyway changes ${percent(difference.changed)} of the picture` : ''
    return { verdict: 'not available', why: said + harm }
  }
  if (!seen) return { verdict: 'broken', why: 'the renderer draws it, but there is no visible difference in the picture' }
  return { verdict: 'works', why: `changes ${percent(difference.changed)} of the picture` }
}
