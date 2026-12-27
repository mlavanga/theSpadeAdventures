export const meta = {
  name: 'thespade-milestone',
  description: 'TheSpade Adventures: run one milestone (plan, implement, review, fix, integrate, evidence, judge, repair)',
  whenToUse: 'Once per milestone of plan/videogame_plan.md, with args { milestone: "M3", note: "what every agent of this run has to know" }',
  phases: [
    { title: 'Plan', detail: 'decompose the milestone into file-disjoint work items' },
    { title: 'Implement', detail: 'one owner per work item, tests first' },
    { title: 'Review', detail: 'independent adversarial review per item' },
    { title: 'Fix', detail: 'owner fixes confirmed findings, then re-review' },
    { title: 'Integrate', detail: 'wire crates together, run the full gate' },
    { title: 'Evidence', detail: 'exclusive run: builds, E2E, bench, screenshots' },
    { title: 'Judge', detail: 'parallel read-only judges over the evidence' },
    { title: 'Repair', detail: 'fix blocking findings, re-gate, loop' },
  ],
}

// recheck: false trusts the owner's repair of an item, because integration and judges look at everything again.
// buildOnly: true stops after the items, so that items can start in several runs while others still work; the last run gets their
// results as args.prior and integrates and judges the whole.
// integrated: true: the orchestrator has joined the items and run the gates, nobody does it again.
// evidence: { dir, report }: what the orchestrator has collected for the first round, so that the judges start at once.
const cfg = Object.assign({ maxParallel: 4, maxFixRounds: 2, maxVerifyRounds: 3, lenses: null, note: '', recheck: true, buildOnly: false,
  integrated: false, evidence: null }, args || {})
const M = cfg.milestone
if (!M) throw new Error('args.milestone is required, e.g. { milestone: "M1" }')

const MAX = { effort: 'max' } // the model is inherited from the session, which must be Opus
const PLAN = 'plan/videogame_plan.md'
const RULES = 'Read CLAUDE.md in the repository root first and obey it. Write only inside the paths you own. Never run git ' +
  'commands that change state, cargo clean, cargo update, or anything that deletes target/. The engine APIs changed a lot ' +
  'recently: read the pinned crate sources and docs before writing engine code. Report only what you actually ran, with real results.' +
  (cfg.note ? '\n' + cfg.note + '\n' : '')

const ITEMS = { type: 'object', required: ['items'], properties: { items: { type: 'array', items: {
  type: 'object', required: ['id', 'title', 'owns', 'brief', 'acceptance'], properties: {
    id: { type: 'string' }, title: { type: 'string' },
    owns: { type: 'array', items: { type: 'string' } },
    brief: { type: 'string' },
    acceptance: { type: 'array', items: { type: 'string' } },
    dependsOn: { type: 'array', items: { type: 'string' } } } } } } }

const REPORT = { type: 'object', required: ['status', 'summary', 'commands'], properties: {
  status: { type: 'string', enum: ['done', 'partial', 'blocked'] },
  summary: { type: 'string' },
  filesChanged: { type: 'array', items: { type: 'string' } },
  commands: { type: 'array', items: { type: 'object', required: ['cmd', 'passed'], properties: {
    cmd: { type: 'string' }, passed: { type: 'boolean' }, note: { type: 'string' } } } },
  contractRequests: { type: 'array', items: { type: 'string' } },
  openIssues: { type: 'array', items: { type: 'string' } } } }

const FINDINGS = { type: 'object', required: ['verdict', 'findings'], properties: {
  verdict: { type: 'string', enum: ['pass', 'fail'] },
  findings: { type: 'array', items: { type: 'object',
    required: ['id', 'severity', 'owner', 'title', 'evidence', 'expected'], properties: {
      id: { type: 'string' },
      severity: { type: 'string', enum: ['blocker', 'major', 'minor', 'nit'] },
      owner: { type: 'string' }, title: { type: 'string' },
      evidence: { type: 'string' }, expected: { type: 'string' } } } },
  metrics: { type: 'array', items: { type: 'object', required: ['name', 'value'], properties: {
    name: { type: 'string' }, value: { type: 'number' }, unit: { type: 'string' } } } } } }

const LENS = {
  'functional-spec': 'Does the build do what the milestone exit criteria and videogame_specs.md require? Use the E2E logs and state dumps.',
  'player-experience': 'You are a demanding player who knows good console games. Judge from pictures, state dumps and code whether moving, swinging, fighting and the menus feel ' +
    'fluid, clear and satisfying from the first minute: is it always obvious what to do, does every press answer at once, does anything frustrate or look broken?',
  'platforms': 'Plan section 0.3 and gate G11: is every line of the platform table proven as far as it says, by runs in Chrome, Brave and Firefox, by the packages for Linux and Windows and by the check for macOS? ' +
    'Read the code for anything that would fail on Windows, macOS, Safari, another graphics chip or another screen.',
  'phone-and-tablet': 'You hold a phone or a tablet in both hands and have no keyboard (docs/design/touch-and-android.md, docs/PHONE.md). Judge from the pictures and logs of the trial by touch, in the ' +
    'browser and as an app, and from the code: is every button within reach of the thumbs, large enough and explained; can every page be read and left; does the game come back after a call, the home key or a ' +
    'locked screen; is anything still named by a key; will the hour with the owner\'s phone work at the first attempt?',
  'performance': 'Compare the bench reports with the budgets in plan section 6.9. A missed budget on this laptop is at least major. Look for hitches, memory growth and bundle size.',
  'visual-realism': 'Open the screenshots and score them with the rubric in plan section 7.2. Cite file names for every score.',
  'three-languages': 'Every player-facing string must be correct, natural Italian with proper accents and a consistent glossary (plan 5.13), and since ADR-003 just as correct and natural in ' +
    'English and in Spanish, with the same meaning and the names of docs/design/terms.md. Read all texts in assets/i18n as a native speaker of each. Look in the pictures for text that overflows, is ' +
    'cut, is hardcoded or stands in the wrong language, on a phone too.',
  'code-architecture': 'Review the changes since the last milestone tag: bugs, broken dependency or ownership rules (plan 6.1, 6.2), missing tests, per-frame allocations, unwrap or unsafe misuse.',
  'robustness-security': 'Attack server and client on paper and with focused tests: malformed or oversized saves, path traversal, concurrent writes, focus loss, resize, context loss, server down.',
  'originality-licensing': 'Check the originality rule (plan 5.1) and that every third-party asset and dependency has a recorded, compatible licence in assets/LICENSES.md.',
}

const isBlocking = f => f.severity === 'blocker' || f.severity === 'major'
const card = i => 'Work item ' + i.id + ': ' + i.title + '\nYou own ONLY these paths: ' + i.owns.join(', ') +
  '\nBrief: ' + i.brief + '\nAcceptance criteria:\n- ' + i.acceptance.join('\n- ')
const SHARED = ['crates/core', 'crates/collision', 'crates/contracts', 'crates/unify', 'crates/app', 'bins/thespade', 'Cargo.toml']
const SHARED_TEXT = 'crates/core, crates/collision, crates/contracts, crates/unify, crates/app, the workspace manifests and bins/thespade'
const ask = async (prompt, opts) => { // an agent that dies on a connection error gets a second try
  const answer = await agent(prompt, opts)
  if (answer) return answer
  log('No answer from ' + opts.label + ': trying once more')
  return agent(prompt, opts)
}
const pooled = async (list, size, work) => { // the answers in the order of the list, at most `size` at work at once, null for one that fails
  const answers = list.map(() => null)
  let next = 0
  await parallel(Array.from({ length: Math.min(size, list.length) }, () => async () => {
    while (next < list.length) {
      const i = next++
      answers[i] = await work(list[i]).catch(() => null)
    }
  }))
  return answers
}
const area = p => { // map a finding's owner to the crate or folder one repairer may edit
  const s = String(p || '').trim().replace(/^ts_([a-z0-9_]+)/, 'crates/$1')
  const m = /^(?:crates|bins)\/[^\/\s]+|^(?:web|e2e|xtask|assets|config)\b/.exec(s)
  return m && SHARED.indexOf(m[0]) < 0 ? m[0] : 'shared'
}

// ---- Plan -----------------------------------------------------------------------------------------
// To continue an interrupted run in a new one, pass its plan as args.plan (the items) and what was finished as
// args.prior ({ itemId: { report, review } }), both taken from its journal: they are neither planned nor built again.
phase('Plan')
const plan = cfg.plan || cfg.integrated ? { items: cfg.plan || [] } : await ask(
  'You are the planner for milestone ' + M + ' of TheSpade Adventures. Read CLAUDE.md, ' + PLAN + ' in full (the milestone is in ' +
  'section 9), docs/STATUS.md if present, and the repository as it is now. Split ' + M + ' into work items that ' +
  'engineers can build at the same time. Rules: two items may touch the same crate only if one lists the other in ' +
  'dependsOn, so they never run together; the shared paths (' + SHARED_TEXT + ') belong to at most one item, and ' +
  'every item needing its output lists it in dependsOn; leave out work that docs/STATUS.md records as done and ' +
  'verified; give each item a self-contained brief and acceptance criteria that can be checked by running ' +
  'commands. Do not write code.',
  { label: 'plan:' + M, schema: ITEMS, ...MAX })
if (!plan || !(plan.items.length || cfg.integrated)) return { milestone: M, status: 'nothing-to-do' }

// ---- Implement → Review → Fix ---------------------------------------------------------------------
// Every item starts as soon as the items it depends on are finished, a slot is free and nobody works in its paths.
// An item that owns shared paths runs alone, because a broken contract crate breaks every other build (plan 8.6).
const known = new Set(plan.items.map(i => i.id))
const deps = i => (i.dependsOn || []).filter(d => known.has(d) && d !== i.id)
const inside = (a, b) => a === b || a.startsWith(b + '/')
const paths = i => i.owns.map(p => p.trim().replace(/\/+$/, ''))
const clash = (a, b) => paths(a).some(p => paths(b).some(q => inside(p, q) || inside(q, p)))
const alone = i => paths(i).some(p => SHARED.some(s => inside(p, s)))
const chain = (i, seen) => 1 + Math.max(0, ...plan.items // the longest row of items that waits for this one
  .filter(d => deps(d).includes(i.id) && !seen.includes(d.id)).map(d => chain(d, seen.concat(d.id))))
const rank = new Map(plan.items.map(i => [i.id, chain(i, [i.id]) + (i.first || 0)])) // `first` lets an item go ahead of the others

const build = async item => {
  let report = await ask(
    'You are the owner of one work item in milestone ' + M + '. ' + RULES + '\n' + card(item) +
    '\nWork test-first: write the tests that encode the acceptance criteria, then the code. Build and test only ' +
    'your own crates (cargo check -p, cargo test -p). If you need a change in a shared path, do not edit it: ' +
    'describe it in contractRequests and keep a local stand-in.',
    { label: 'impl:' + item.id, phase: 'Implement', schema: REPORT, ...MAX })
  if (!report) return null
  let review = null
  for (let round = 0; round <= cfg.maxFixRounds; round++) {
    review = await ask(
      'You are an independent reviewer. You did not write this code; your job is to find what is wrong with it. ' +
      RULES + '\n' + card(item) + '\nOwner report: ' + JSON.stringify(report) +
      '\nRe-run the acceptance commands yourself. Read the code for bugs, unmet criteria, untested paths and ' +
      'rule violations. You may add failing tests inside the owned paths that prove a defect; do not fix anything. ' +
      'Severity: blocker = broken or criteria unmet, major = real defect, minor = should improve, nit = cosmetic.',
      { label: 'review:' + item.id + '#' + round, phase: 'Review', schema: FINDINGS, ...MAX })
    const open = review ? review.findings.filter(isBlocking) : []
    if (!review || !open.length || round === cfg.maxFixRounds) break
    const fixed = await ask(
      'You own this work item and a reviewer found defects. ' + RULES + '\n' + card(item) +
      '\nFix every finding below at its root, keep or add the tests that prove it, and re-run the acceptance ' +
      'commands.\n' + JSON.stringify(open),
      { label: 'fix:' + item.id + '#' + (round + 1), phase: 'Fix', schema: REPORT, ...MAX })
    if (fixed) report = fixed
    if (fixed && !cfg.recheck) {
      review = { ...review, findings: review.findings.map(f => isBlocking(f) ? { ...f, severity: 'minor', title: 'Repaired by the owner, not reviewed again: ' + f.title } : f) }
      break
    }
  }
  if (!review) log('No review for ' + item.id + ': treated as unverified')
  return { id: item.id, title: item.title, report, review }
}

const finished = new Map(plan.items.filter(i => cfg.prior && cfg.prior[i.id])
  .map(i => [i.id, { id: i.id, title: i.title, ...cfg.prior[i.id] }]))
if (finished.size) log('Taken over from an earlier run: ' + [...finished.keys()].join(', '))
let waiting = plan.items.filter(i => !finished.has(i.id)).sort((a, b) => rank.get(b.id) - rank.get(a.id))
const running = new Map()
const start = item => {
  waiting = waiting.filter(i => i !== item)
  running.set(item.id, { item, result: build(item).then(r => [item.id, r], e => {
    log(item.id + ' stopped with an error: ' + (e && e.message))
    return [item.id, null]
  }) })
}
const busy = () => [...running.values()].map(r => r.item)
while (waiting.length || running.size) {
  for (const item of waiting) { // start() replaces the array, so this walk stays valid
    if (running.size >= cfg.maxParallel || busy().some(alone)) break
    if (!deps(item).every(d => finished.has(d))) continue
    if (alone(item) && running.size) {
      if (rank.get(item.id) > 1) break // others wait for this one: let the running items end instead of starting more
      continue
    }
    if (busy().some(b => clash(item, b))) continue
    start(item)
  }
  if (!running.size) {
    log('Dependency cycle in ' + waiting.map(i => i.id).join(', ') + ': running one at a time')
    start(waiting[0])
  }
  log(M + ': working on ' + [...running.keys()].join(', ') + (waiting.length ? '; waiting: ' + waiting.map(i => i.id).join(', ') : ''))
  const [id, result] = await Promise.race([...running.values()].map(r => r.result))
  running.delete(id)
  finished.set(id, result)
}
const results = plan.items.map(i => finished.get(i.id)).filter(Boolean)
const lost = plan.items.filter(i => !finished.get(i.id)).map(i => i.id)
if (lost.length) log('Items without a result (agent failed or was skipped): ' + lost.join(', '))

if (cfg.buildOnly) return { milestone: M, status: lost.length ? 'needs-attention' : 'built', items: results, itemsWithoutResult: lost }

// ---- Integrate ------------------------------------------------------------------------------------
phase('Integrate')
const shaky = results.filter(r => !r.review || r.review.findings.some(isBlocking)).map(r => r.id)
if (shaky.length) log('Entering integration with open or unverified findings: ' + shaky.join(', '))
const integration = cfg.integrated ? { status: 'done' } : await ask(
  'You are the integrator for milestone ' + M + '. ' + RULES + ' Exception: you alone may edit ' + SHARED_TEXT +
  '. The items below were built side by side in ' +
  'this working tree. 1) Apply the contract requests that are justified and adapt their callers. 2) Wire the new ' +
  'plugins and features into the app. 3) Run the full gate (cargo xtask ci, or the documented equivalent while ' +
  'xtask does not exist yet) and fix what fails at its root. 4) Record the gate results for ' + M +
  ' in docs/STATUS.md.\nItems: ' + JSON.stringify(results.map(r => ({ id: r.id, title: r.title,
    status: r.report.status, contractRequests: r.report.contractRequests || [], openIssues: r.report.openIssues || [] }))) +
  '\nItems with no result: ' + JSON.stringify(lost),
  { label: 'integrate:' + M, schema: REPORT, ...MAX })

// ---- Evidence → Judge → Repair, until clean -------------------------------------------------------
const lenses = (cfg.lenses || Object.keys(LENS)).filter(l => LENS[l])
let round = 0
let found = []
let unverified = []
while (round < cfg.maxVerifyRounds) {
  round++
  const given = round === 1 && cfg.evidence
  const dir = given ? cfg.evidence.dir : 'artifacts/' + M + '/round-' + round
  phase('Evidence')
  const evidence = given ? cfg.evidence.report : await ask(
    'You are the evidence runner for milestone ' + M + ', round ' + round + '. Nothing else is running, so your ' +
    'measurements are valid. ' + RULES + ' Follow plan section 7.1: build what the gates need, start the server on ' +
    'the test ports with a temporary data directory, run the browser E2E suite in headed Chrome on the real GPU, ' +
    'capture the screenshots this milestone calls for, run the benchmarks in the browser and natively, and record ' +
    'whether the laptop is on AC power. Stop everything you started. Save all output under ' + dir + '/ and write ' +
    dir + '/INDEX.md describing each file. Do not change product code.',
    { label: 'evidence:' + M + '#' + round, phase: 'Evidence', schema: REPORT, ...MAX })

  phase('Judge')
  const verdicts = await pooled(lenses, cfg.maxParallel, lens => ask(
    'You are the ' + lens + ' judge for milestone ' + M + '. Read CLAUDE.md in the repository root first. ' + cfg.note + ' ' + LENS[lens] +
    ' Evidence is in ' + dir + '/ (start with INDEX.md). Requirements are in videogame_specs.md and ' + PLAN +
    ' (exit criteria of ' + M + ' in section 9). Do not start the game, the server or benchmarks yourself: missing evidence is a finding. ' +
    'Default to fail when a requirement is not proven. Name the owning crate or path in each finding. ' +
    'Evidence runner report: ' + JSON.stringify(evidence),
    { label: 'judge:' + lens + '#' + round, phase: 'Judge', schema: FINDINGS, ...MAX }))
  unverified = lenses.filter((l, i) => !verdicts[i])
  if (unverified.length) log('No verdict from: ' + unverified.join(', ') + ' (unverified, not passed)')
  found = verdicts.filter(Boolean).flatMap(v => v.findings)
  const open = found.filter(isBlocking)
  log(M + ' round ' + round + ': ' + found.length + ' findings, ' + open.length + ' blocking')
  if (!open.length || round === cfg.maxVerifyRounds) break

  phase('Repair')
  const byArea = {}
  open.forEach(f => { const a = area(f.owner); (byArea[a] = byArea[a] || []).push(f) })
  const repair = a => ask(
    'You are repairing ' + (a === 'shared' ? 'the shared paths (' + SHARED_TEXT + ') as integrator' : a) +
    ' in milestone ' + M + '. ' + RULES + ' Fix each finding at its root, ' +
    'add a test that would have caught it, and re-run the relevant commands.\n' + JSON.stringify(byArea[a]),
    { label: 'repair:' + a + '#' + round, phase: 'Repair', schema: REPORT, ...MAX })
  if (byArea.shared) await repair('shared') // alone first: shared changes can break every other build
  const areas = Object.keys(byArea).filter(a => a !== 'shared')
  for (let k = 0; k < areas.length; k += cfg.maxParallel) {
    await parallel(areas.slice(k, k + cfg.maxParallel).map(a => () => repair(a)))
  }
  await ask(
    'You are the integrator for milestone ' + M + '. Repairs were just made for: ' +
    JSON.stringify(open.map(f => f.id + ' ' + f.title)) + '. ' + RULES + ' Exception: you alone may edit ' +
    SHARED_TEXT + '. Run the full gate again and fix integration breakages at their root.',
    { label: 'regate:' + M + '#' + round, phase: 'Repair', schema: REPORT, ...MAX })
}

const blocking = found.filter(isBlocking)
return {
  milestone: M,
  status: blocking.length || unverified.length || lost.length ? 'needs-attention' : 'green',
  verifyRounds: round,
  items: results.map(r => ({ id: r.id, status: r.report.status, reviewed: !!r.review })),
  itemsWithoutResult: lost,
  integration: integration ? integration.status : 'missing',
  blocking,
  minor: found.filter(f => f.severity === 'minor'),
  minorFromReviews: results.flatMap(r => r.review ? r.review.findings.filter(f => f.severity === 'minor') : []),
  unverifiedLenses: unverified,
}