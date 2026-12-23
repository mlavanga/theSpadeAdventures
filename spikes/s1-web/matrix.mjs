// Which effect exists on which backend (REPORT.md has the table):
//   node spikes/s1-web/matrix.mjs [--out <folder>] [--targets webgl2,native,webgpu] [--only <configuration>,...] [--judge]
// Needs the bundles (see verify.mjs) and builds the native program itself. Starts every configuration of tools/verdict.mjs
// afresh on every target, compares its picture with the one without the effect and writes matrix.json and the screenshots.
// Exits with 0 when every run brought back its state; an effect that does not work is a result, not a failure. Every run is
// kept as <target>/<configuration>.json and .png; --judge takes these files again instead of opening anything.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { conditions, openPage, ROOT, runNative, SITE, WEBGPU_SWITCHES } from './tools/open.mjs'
import { compare, crop, decodePng } from './tools/png.mjs'
import { serveSite } from './tools/site.mjs'
import { CONFIGURATIONS, judge, percent, readList } from './tools/verdict.mjs'

/** Device pixels of the situation `fixed-stage` at this laptop's scale of 110 %. All three targets draw this picture. */
const SIZE = { width: 1364, height: 638 }

const TARGETS = {
  webgl2: { bundle: 'gl', title: 'WebGL2 in Chrome', open: (fx, shot) => openPage({ url: page('gl', fx), shot }) },
  native: { bundle: 'native', title: 'native Vulkan', open: openNative },
  webgpu: {
    bundle: 'gpu', title: 'WebGPU in Chrome with test switches',
    open: (fx, shot) => openPage({ url: page('gpu', fx), shot, switches: WEBGPU_SWITCHES }),
  },
}

const { values: options } = parseArgs({
  options: {
    out: { type: 'string', default: join(ROOT, 'artifacts/M0/s1-web/matrix') },
    targets: { type: 'string', default: Object.keys(TARGETS).join(',') }, only: { type: 'string', default: '' },
    judge: { type: 'boolean', default: false },
  },
})
const out = resolve(options.out)
const targets = options.targets.split(',')
const unknown = targets.filter(target => !Object.hasOwn(TARGETS, target))
if (unknown.length) {
  console.error(`unknown target ${unknown.join(', ')}; known: ${Object.keys(TARGETS).join(', ')}`)
  process.exit(2)
}

/** The asked configurations and those they are compared with, in the order of the table. */
const wanted = new Set(options.only ? options.only.split(',') : Object.keys(CONFIGURATIONS))
if (options.only) wanted.add('shadows').add('shadows-again')
for (const name of [...wanted]) for (let base = CONFIGURATIONS[name]?.base; base; base = CONFIGURATIONS[base].base) wanted.add(base)
const configurations = Object.entries(CONFIGURATIONS).filter(([name]) => wanted.has(name))

const site = await serveSite(SITE)
const page = (backend, fx) => `${site.origin}/simulated/fixed-stage/?backend=${backend}&fx=${encodeURIComponent(fx)}`
const picture = (target, name) => join(out, target, `${name}.png`)
const readPicture = file => crop(decodePng(readFileSync(file)), SIZE)

async function openNative(fx, shot) {
  const state = shot.replace(/png$/, 'json')
  rmSync(state, { force: true })
  const { code, stderr, secondsWithQueue } = await runNative(join(ROOT, 'target/debug/spike-s1-web'), [
    '--fx', fx, '--size', `${SIZE.width}x${SIZE.height}`, '--exit-after', '1', '--state', state, '--shot', shot,
  ])
  const value = existsSync(state) ? { state: JSON.parse(readFileSync(state, 'utf8')) } : undefined
  return { errors: [], value, secondsWithQueue, ...(code && { failure: `exit code ${code}: ${stderr.slice(-400)}` }) }
}

if (targets.includes('native') && !options.judge) {
  execFileSync('cargo', ['build', '--manifest-path', join(ROOT, 'Cargo.toml'), '-p', 'spike-s1-web'], {
    stdio: 'inherit', env: { ...process.env, PATH: `${join(homedir(), '.cargo/bin')}:${process.env.PATH}` },
  })
}

const report = { size: SIZE, webgpuSwitches: WEBGPU_SWITCHES, targets: {} }

/** Opens a configuration and keeps what came back, so that it can be judged again. */
async function runAndKeep(target, name, fx) {
  const file = picture(target, name)
  rmSync(file, { force: true })
  const run = await TARGETS[target].open(fx, file)
  writeFileSync(file.replace(/png$/, 'json'), `${JSON.stringify({ ...run, conditions: conditions() }, null, 2)}\n`)
  console.error(`${target} ${name}: ${run.secondsWithQueue.toFixed(1)} s with waiting for the lock ${run.failure ?? ''}`)
}

/** Every configuration on one target, one after the other. */
async function runTarget(target) {
  const { bundle, title } = TARGETS[target]
  mkdirSync(join(out, target), { recursive: true })
  const reports = {}
  const pictures = {}
  for (const [name, { fx }] of configurations) {
    if (!options.judge) await runAndKeep(target, name, fx)
    const file = picture(target, name)
    reports[name] = JSON.parse(readFileSync(file.replace(/png$/, 'json'), 'utf8'))
    if (existsSync(file)) pictures[name] = readPicture(file)
    // A run that stopped early never got as far as the size, and then its own error is the one that counts.
    const { ready, canvas } = reports[name].value?.state ?? {}
    if (ready && (canvas.width !== SIZE.width || canvas.height !== SIZE.height)) {
      reports[name].failure = `the canvas has ${canvas.width}x${canvas.height} pixels instead of ${SIZE.width}x${SIZE.height}; is the desktop scale 110 %?`
    }
  }

  const differences = Object.fromEntries(configurations.filter(([name, { base }]) => pictures[name] && pictures[base])
    .map(([name, { base }]) => [name, compare(pictures[base], pictures[name])]))
  const noise = differences['shadows-again']
  const runs = Object.fromEntries(configurations.map(([name, { fx, base, judges }]) => {
    const { value, failure, errors, conditions } = reports[name]
    const difference = differences[name]
    const judgement = judges ? judge({ report: reports[name], bundle, effects: judges, cascades: readList(fx).cascades, difference, noise }) : {}
    return [name, { fx, base, ...judgement, difference, failure, errors, conditions, url: value?.url, state: value?.state }]
  }))
  return { title, bundle, noise, runs }
}

// The targets wait for the lock side by side, so that a busy queue does not cost three times the time.
const results = await Promise.all(targets.map(runTarget))
targets.forEach((target, i) => { report.targets[target] = results[i] })
site.close()

// The native picture is the reference for the others: an effect that is drawn, but wrongly, stands out here.
if (report.targets.native) {
  for (const target of targets.filter(target => target !== 'native')) {
    for (const [name, run] of Object.entries(report.targets[target].runs)) {
      const [mine, native] = [target, 'native'].map(target => picture(target, name))
      if (existsSync(mine) && existsSync(native)) run.againstNative = compare(readPicture(mine), readPicture(native))
    }
  }
}
writeFileSync(join(out, 'matrix.json'), `${JSON.stringify(report, null, 2)}\n`)

for (const [target, { noise, runs }] of Object.entries(report.targets)) {
  for (const [name, { verdict, why, difference, againstNative }] of Object.entries(runs)) {
    if (!verdict) continue
    const change = difference ? `mean ${difference.mean.toFixed(2)}, max ${difference.max}` : 'no picture'
    const other = againstNative ? `, ${percent(againstNative.changed)} of the pixels differ from native` : ''
    console.log(`${target} ${name.padEnd(18)} ${verdict.padEnd(13)} ${why.replace(/\s+/g, ' ').trim()} (${change}${other})`)
  }
  console.log(`${target} noise              ${noise ? percent(noise.changed) : 'unknown'}`)
}
console.log(`\n| Configuration | ${targets.map(target => report.targets[target].title).join(' | ')} |\n|---|${'---|'.repeat(targets.length)}`)
for (const [name, { judges }] of configurations) {
  if (judges) console.log(`| ${name} | ${targets.map(target => report.targets[target].runs[name].verdict).join(' | ')} |`)
}
console.log(`\ndetails and pictures in ${out}`)
const complete = Object.values(report.targets).every(({ noise, runs }) => noise && Object.values(runs).every(run => run.state))
process.exit(complete ? 0 : 1)
