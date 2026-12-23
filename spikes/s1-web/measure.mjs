// Sizes of both bundles and the time to the first complete frame in Chrome (REPORT.md has the tables):
//   node spikes/s1-web/measure.mjs [--out <folder>] [--runs 3] [--skip-sizes] [--skip-times]
// Needs both builds:
//   cargo xtask build-web -p spike-s1-web --backend both --out dist/spikes/s1-web
//   cargo xtask build-web -p spike-s1-web --backend both --opt --out dist/spikes/s1-web/opt
// The times are those of a first visit: every run has a fresh browser profile, and the files come from this machine,
// uncompressed. They are indicative as long as others use the machine; the report says what was going on.
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { conditions, openPage, ROOT, SITE, WEBGPU_SWITCHES } from './tools/open.mjs'
import { serveSite } from './tools/site.mjs'
import { againstBudget, median, packedSizes } from './tools/sizes.mjs'

const { values: options } = parseArgs({
  options: {
    out: { type: 'string', default: join(ROOT, 'artifacts/M0/s1-web') }, runs: { type: 'string', default: '3' },
    'skip-sizes': { type: 'boolean', default: false }, 'skip-times': { type: 'boolean', default: false },
  },
})

const BUILDS = { raw: SITE, optimised: join(SITE, 'opt') }
const BUNDLES = { gl: [], gpu: WEBGPU_SWITCHES }
const read = (build, bundle) => ['spike-s1-web_bg.wasm', 'spike-s1-web.js'].map(file => readFileSync(join(BUILDS[build], bundle, file)))
const inMb = bytes => `${(bytes / 1e6).toFixed(1)} MB`

for (const [build, folder] of Object.entries(BUILDS)) {
  for (const bundle of Object.keys(BUNDLES)) {
    if (existsSync(join(folder, bundle, 'spike-s1-web_bg.wasm'))) continue
    console.error(`the ${build} ${bundle} bundle is missing; the first lines of this file have the build commands`)
    process.exit(2)
  }
  const page = join(import.meta.dirname, 'web')
  for (const file of readdirSync(page)) copyFileSync(join(page, file), join(folder, file))
}

const out = resolve(options.out)
mkdirSync(out, { recursive: true })

if (!options['skip-sizes']) {
  const measured = await Promise.all(Object.keys(BUNDLES).map(async bundle => {
    const packed = await packedSizes(read('optimised', bundle))
    const raw = read('raw', bundle).reduce((sum, file) => sum + file.length, 0)
    return [bundle, { raw, optimised: packed.plain, gzip: packed.gzip, brotli: packed.brotli, budget: { gzip: againstBudget(packed.gzip), brotli: againstBudget(packed.brotli) } }]
  }))
  const sizes = Object.fromEntries(measured)
  writeFileSync(join(out, 'sizes.json'), `${JSON.stringify(sizes, null, 2)}\n`)
  for (const [bundle, size] of measured) {
    console.log(`${bundle}: raw ${inMb(size.raw)}, optimised ${inMb(size.optimised)}, gzip ${inMb(size.gzip)}, Brotli ${inMb(size.brotli)} (${(size.budget.brotli.share * 100).toFixed(0)} % of the budget)`)
  }
}

if (!options['skip-times']) {
  const site = await serveSite(SITE)
  const report = { conditions: conditions(), browser: null, times: {} }
  const jobs = Object.keys(BUILDS).flatMap(build => Object.keys(BUNDLES).map(bundle => ({ build, bundle, runs: [] })))
  // Round by round, so that a busy moment of the machine does not hit one build only.
  for (let round = 0; round < Number(options.runs); round += 1) {
    for (const { build, bundle, runs } of jobs) {
      const run = await openPage({ url: `${site.origin}/${build === 'raw' ? '' : 'opt/'}?backend=${bundle}`, switches: BUNDLES[bundle] })
      const { boot, bundle: running, ready } = run.value?.state ?? {}
      if (!ready || running !== bundle) throw new Error(`${build} ${bundle}: ${run.failure ?? `${running} ran, ready ${ready}`}`)
      report.browser = run.browser
      const { acOnline, battery, loadAverage, compilersRunning } = conditions()
      runs.push({ ...boot.timeline, acOnline, battery, loadAverage: loadAverage[0], compilersRunning })
      console.log(`${build} ${bundle}: ${JSON.stringify(runs.at(-1))}`)
    }
  }
  site.close()
  for (const { build, bundle, runs } of jobs) {
    const medians = Object.fromEntries(['probed', 'started', 'ready'].map(moment => [moment, median(runs.map(run => run[moment]))]))
    report.times[`${build} ${bundle}`] = { medians, runs }
    console.log(`${build} ${bundle}: first complete frame after ${medians.ready} ms (median of ${runs.length}; probe done ${medians.probed}, program started ${medians.started})`)
  }
  const weak = jobs.flatMap(({ runs }) => runs).filter(run => !run.acOnline || run.battery === 'Discharging').length
  if (weak) console.log(`warning: ${weak} of ${jobs.length * Number(options.runs)} runs were not fully on mains power; do not compare them with others`)
  writeFileSync(join(out, 'times.json'), `${JSON.stringify(report, null, 2)}\n`)
}
