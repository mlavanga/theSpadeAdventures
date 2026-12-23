// Takes one free file from an itch.io page through the steps a visitor takes: Download Now, "No thanks, just take me to the
// downloads", Download. No account, no payment, one request per step, no retries. The address of the file is temporary, so
// callers must compare the SHA-256 of what arrives with their pin.

const PAGE_TIMEOUT = 30_000
const FILE_TIMEOUT = 20 * 60_000

/**
 * @param {string} page address of the pack
 * @param {string} name exact file name on the downloads page
 * @param {{licence: string, log?: (line: string) => void}} options `licence` is the statement the page must make
 * @returns {Promise<{bytes: Buffer, uploaded: string}>}
 */
export async function downloadFreeFile(page, name, { licence, log = () => {} }) {
  const visit = visitor(page)
  const stated = textOf(/Asset license<\/td><td>(.*?)<\/td>/s.exec(await visit.text(page))?.[1] ?? 'nothing')
  if (stated !== licence) throw new Error(`${page} states the licence "${stated}" instead of "${licence}"`)

  await visit.text(`${page}/purchase`)
  const downloads = await visit.post(`${page}/download_url`)
  const uploads = readUploads(await visit.text(downloads.url))
  const wanted = uploads.filter(upload => upload.name === name)
  if (wanted.length !== 1) {
    throw new Error(`${page} offers ${uploads.map(upload => upload.name).join(', ') || 'no file'} for free, not one ${name}`)
  }
  const [{ id, uploaded }] = wanted
  const file = await visit.post(`${page}/file/${id}?source=game_download&after_download_lightbox=1&as_props=1`)
  log(`downloading ${name}, uploaded ${uploaded}`)
  return { bytes: Buffer.from(await (await visit.get(file.url, FILE_TIMEOUT)).arrayBuffer()), uploaded }
}

/** Keeps the cookie and the form token of one visit. */
function visitor(page) {
  const { protocol } = new URL(page)
  const cookies = new Map()
  let token = ''

  async function request(address, options, timeout = PAGE_TIMEOUT) {
    const url = new URL(address)
    if (url.protocol !== protocol) throw new Error(`${page} leads to the unexpected address ${url.protocol}//${url.host}`)
    const own = url.origin === new URL(page).origin
    const response = await fetch(url, {
      ...options,
      headers: own && cookies.size > 0 ? { cookie: [...cookies].map(pair => pair.join('=')).join('; ') } : {},
      signal: AbortSignal.timeout(timeout),
    })
    if (!response.ok) throw new Error(`${url.origin}${url.pathname} answers ${response.status} ${response.statusText}`)
    for (const cookie of own ? response.headers.getSetCookie() : []) {
      const [, key, value] = /^([^=]+)=([^;]*)/.exec(cookie) ?? []
      if (key) cookies.set(key, value)
    }
    return response
  }

  return {
    get: (address, timeout) => request(address, {}, timeout),
    async text(address) {
      const html = await (await request(address, {})).text()
      token = decode(/<meta name="csrf_token" value="([^"]*)"/.exec(html)?.[1] ?? token)
      return html
    },
    async post(address) {
      const reply = await (await request(address, { method: 'POST', body: new URLSearchParams({ csrf_token: token }) })).json()
      if (!reply.url) throw new Error(`${address.split('?')[0]} refuses: ${(reply.errors ?? ['no address']).join(', ')}`)
      return reply
    },
  }
}

function readUploads(html) {
  return html.split('<div class="upload">').slice(1).map(block => ({
    id: /data-upload_id="(\d+)"/.exec(block)?.[1],
    name: decode(/class="name"\s+title="([^"]*)"/.exec(block)?.[1] ?? ''),
    uploaded: decode(/<abbr title="([^"]*)"/.exec(block)?.[1] ?? 'unknown'),
  })).filter(upload => upload.id)
}

const textOf = html => decode(html.replace(/<[^>]*>/g, '')).trim()

function decode(html) {
  const named = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" }
  return html.replace(/&(?:#(\d+)|#x([0-9a-f]+)|(\w+));/gi, (all, decimal, hex, name) =>
    decimal ? String.fromCodePoint(decimal) : hex ? String.fromCodePoint(parseInt(hex, 16)) : named[name] ?? all)
}
