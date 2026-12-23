import assert from 'node:assert/strict'
import test from 'node:test'
import { downloadFreeFile } from '../lib/itch.mjs'
import { startDownloadSite } from './helpers.mjs'

const CC0 = 'Creative Commons Zero v1.0 Universal'
const uploads = { 'Pack & Co[Pro].zip': 'paid', 'Pack & Co[Standard].zip': 'free' }

test('takes the free file through the steps a visitor takes, each once', async t => {
  const site = await startDownloadSite(t, { uploads })
  const result = await downloadFreeFile(site.page, 'Pack & Co[Standard].zip', { licence: CC0 })
  assert.equal(result.bytes.toString(), 'free')
  assert.equal(result.uploaded, '16 June 2026 @ 23:03 UTC')
  assert.deepEqual(site.calls, [
    'GET /pack',
    'GET /pack/purchase',
    'POST /pack/download_url',
    'GET /pack/download/temporary-key',
    'POST /pack/file/101?source=game_download&after_download_lightbox=1&as_props=1',
    'GET /cdn/1?signature=temporary',
  ])
})

test('stops at the first page when the licence statement is not there', async t => {
  const site = await startDownloadSite(t, { uploads, licence: 'Creative Commons Attribution v4.0 International' })
  await assert.rejects(downloadFreeFile(site.page, 'Pack & Co[Standard].zip', { licence: CC0 }), /licence/)
  assert.deepEqual(site.calls, ['GET /pack'])
})

test('never takes another file than the listed one', async t => {
  const site = await startDownloadSite(t, { uploads: { 'Pack & Co[Pro].zip': 'paid' } })
  await assert.rejects(downloadFreeFile(site.page, 'Pack & Co[Standard].zip', { licence: CC0 }), /Pack & Co\[Pro\]\.zip/)
  assert.equal(site.calls.filter(call => /file|cdn/.test(call)).length, 0)
})

test('reports what the site answers instead of a file', async t => {
  const refused = await startDownloadSite(t, { uploads, fileErrors: ['this file is not available'] })
  await assert.rejects(downloadFreeFile(refused.page, 'Pack & Co[Standard].zip', { licence: CC0 }), /this file is not available/)
  const busy = await startDownloadSite(t, { uploads, status: 429 })
  await assert.rejects(downloadFreeFile(busy.page, 'Pack & Co[Standard].zip', { licence: CC0 }), /429/)
})

test('follows only addresses with the protocol of the page', async t => {
  const site = await startDownloadSite(t, { uploads, fileUrl: 'ftp://127.0.0.1/file.zip' })
  await assert.rejects(downloadFreeFile(site.page, 'Pack & Co[Standard].zip', { licence: CC0 }), /ftp:/)
})
