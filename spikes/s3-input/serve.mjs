// Puts the page next to the bundle in dist/spikes/s3-input and serves that folder on a free port of this computer.
import { cpSync, createReadStream, existsSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { dirname, extname, join, normalize, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

const HERE = dirname(fileURLToPath(import.meta.url))
export const ROOT = resolve(HERE, '../..')
const SITE = join(ROOT, 'dist/spikes/s3-input')

const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.wasm': 'application/wasm' }

/** `keep` receives what the manual checklist sends. */
export async function serve(keep) {
  if (!existsSync(join(SITE, 'gl/spike-s3-input_bg.wasm'))) {
    throw new Error('Build the bundle first: cargo xtask build-web -p spike-s3-input --backend gl --out dist/spikes/s3-input')
  }
  cpSync(join(HERE, 'web'), SITE, { recursive: true })
  const server = createServer((request, response) => {
    // The names of the files need no decoding, and so no address, however broken, can end the server
    const path = normalize(request.url.split('?')[0])
    if (request.method === 'POST' && path === '/manual-result' && keep) {
      let body = ''
      request.on('data', chunk => { body += chunk })
      request.on('end', () => {
        keep(JSON.parse(body))
        response.writeHead(204).end()
      })
      return
    }
    const file = join(SITE, path === sep ? 'index.html' : path)
    if (!file.startsWith(SITE + sep) || !existsSync(file) || !statSync(file).isFile()) {
      response.writeHead(404).end()
      return
    }
    response.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream', 'cache-control': 'no-store' })
    createReadStream(file).pipe(response)
  })
  await new Promise(done => server.listen(0, '127.0.0.1', done))
  return { url: `http://localhost:${server.address().port}/`, close: () => server.close() }
}
