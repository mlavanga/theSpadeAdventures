// Two minutes for the owner: opens the page with the checklist and keeps what it reports.
//   node spikes/s3-input/manual.mjs            in the default browser
//   node spikes/s3-input/manual.mjs firefox    in this browser
import { spawn } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { ROOT, serve } from './serve.mjs'

const out = join(ROOT, 'artifacts/M0/s3-input')
mkdirSync(out, { recursive: true })

const { url } = await serve(result => {
  const browser = ['brave', 'chrome', 'firefox'].find(name => name === result.browser) ?? 'other'
  // A page that is loaded again starts from nothing. Its results must not replace the earlier ones, which may be failures
  const file = join(out, `manual-${browser}-${String(result.loadedAt).replace(/\D/g, '').slice(0, 14)}.json`)
  writeFileSync(file, JSON.stringify(result, null, 2))
  const [good, bad] = [true, false].map(ok => Object.values(result.results).filter(step => step.ok === ok).length)
  console.log(`${browser}: prove riuscite ${good}, fallite ${bad}, su ${Object.keys(result.steps).length}. Risultati in ${file}`)
})
const address = `${url}?manual`
console.log(`Apro ${address}\nSegui l'elenco nella pagina. Per provare un altro browser, incolla lì lo stesso indirizzo.\nPer finire premi Ctrl+C.`)
const opener = spawn(process.argv[2] ?? 'xdg-open', [address], { stdio: 'ignore', detached: true })
opener.on('error', error => console.log(`Non riesco ad aprire il browser (${error.message}): apri l'indirizzo a mano.`))
opener.unref()
