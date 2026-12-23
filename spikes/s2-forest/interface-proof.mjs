// Proves the interface approach: the engine draws the interface with every pixel of the window, whatever the 3D scale is.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { missingCharacters } from './lib/font.mjs'
import { build, runInChrome, runNative, takeLock } from './lib/launch.mjs'
import { SCREEN, internalSize } from './lib/matrix.mjs'
import { TOLERANCE, compare, decodePng } from './lib/picture.mjs'

const HELP = `node spikes/s2-forest/interface-proof.mjs [options]
  --out <dir>    folder for interface.json and the screenshots (default artifacts/M0/s2-forest/interface)
  --no-build     use the page and the binary as they are
Takes the same moment at scale 1 and at scale 0.67 with both scalers, in Chrome and natively. Exit code 0 only when the panel
is the same in all of them, the 3D image is not, and the font has every character of src/sample.txt.`

const { values: opt } = parseArgs({
  options: {
    out: { type: 'string', default: 'artifacts/M0/s2-forest/interface' }, 'no-build': { type: 'boolean', default: false },
    help: { type: 'boolean', default: false },
  },
})
if (opt.help) {
  console.log(HELP)
  process.exit(0)
}

const read = path => readFileSync(new URL(path, import.meta.url))
const sample = read('src/sample.txt').toString()
const missing = missingCharacters(read('../../assets/fonts/Cantarell-Regular.otf'), sample)
const characters = new Set(sample.replace(/\s/g, '')).size
console.log(`font: ${characters - missing.length} of ${characters} characters of the sample ${missing.join(' ')}`)

if (!opt['no-build']) await build()
const out = resolve(opt.out)
mkdirSync(out, { recursive: true })

// The camera stands still at second 5, so the pictures differ in the scaling only.
const MOMENT = { look: 'lean', freeze: 5, warmup: 2, bench: 1 }
async function photograph(target, launch, switches) {
  const shot = join(out, `${target}-${switches.scaler}-${switches.scale}.png`)
  const unlock = await takeLock()
  try {
    const { window_px, internal_px, panel_px } = await launch({ ...MOMENT, ...switches }, { shot })
    return { shot, window_px, internal_px, panel_px, picture: decodePng(readFileSync(shot)) }
  } finally {
    await unlock()
  }
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)
const comparisons = []
for (const [target, launch] of [['chrome', runInChrome], ['native', runNative]]) {
  const full = await photograph(target, launch, { scale: 1, scaler: 'override' })
  for (const scaler of ['override', 'image']) {
    const scaled = await photograph(target, launch, { scale: 0.67, scaler })
    const { inside: panel, outside: scene } = compare(full.picture, scaled.picture, full.panel_px)
    const passed = {
      window_is_full_screen: same(full.window_px, SCREEN) && same(scaled.window_px, SCREEN),
      scene_is_scaled: same(full.internal_px, internalSize(1)) && same(scaled.internal_px, internalSize(0.67)),
      panel_keeps_its_place: same(full.panel_px, scaled.panel_px),
      panel_is_identical: panel.largest <= TOLERANCE,
      scene_differs: scene.share > 0.1,
    }
    const { width, height } = full.picture
    comparisons.push({
      target, scaler, screenshot_px: [width, height], panel_px: full.panel_px, internal_px: [full.internal_px, scaled.internal_px],
      panel, scene, passed, screenshots: [full.shot, scaled.shot],
    })
    console.log(`${target}, ${scaler}: largest difference ${panel.largest} in the panel and ${scene.largest} in the scene, `
      + `where ${(scene.share * 100).toFixed(0)} % of the pixels changed`)
    for (const [name, isTrue] of Object.entries(passed)) if (!isTrue) console.error(`  FAILED: ${name}`)
  }
}

const hasPassed = missing.length === 0 && comparisons.every(({ passed }) => Object.values(passed).every(Boolean))
const result = { passed: hasPassed, characters, missing, tolerance: TOLERANCE, date: new Date().toISOString(), comparisons }
writeFileSync(join(out, 'interface.json'), `${JSON.stringify(result, null, 2)}\n`)
console.log(`${hasPassed ? 'passed' : 'FAILED'}, screenshots and interface.json in ${out}`)
process.exit(hasPassed ? 0 : 1)
