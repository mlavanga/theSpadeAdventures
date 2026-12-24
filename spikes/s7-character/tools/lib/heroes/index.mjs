// The four heroes. The next one is a file like these with `look` and `dress`, a line here and an entry in characters.json.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { loadGltf } from '../gltf.mjs'
import { readBody, readPiece, reshape } from './body.mjs'
import { packHero } from './pack.mjs'
import { tailor } from './tailor.mjs'
import * as ambra from './ambra.mjs'
import * as iara from './iara.mjs'
import * as toro from './toro.mjs'
import * as zeno from './zeno.mjs'

const WARDROBE = { ambra, toro, iara, zeno }

const ASSET = {
  version: '2.0', generator: 'spikes/s7-character/tools/fetch.mjs',
  copyright: 'Body, hair and eyes: CC0 1.0 Universal, by Quaternius (https://quaternius.com). Clothes and weapons: made by this program',
}

/** The bytes of `<name>.glb`. `body`, `pieces` and `pictures` name files of the packs in `folder`, as characters.json does. */
export function heroFile({ name, body, pieces, pictures }, folder) {
  const { look, dress } = WARDROBE[name]
  const read = readBody(loadGltf(join(folder, body)))
  const hair = pieces.map(piece => readPiece(loadGltf(join(folder, piece)), read.joints))
  const [joints, [skin, eyes, brows, ...rest]] = reshape(read.joints, [read.skin, read.eyes, read.brows, ...hair], look.shape ?? {})
  const tools = tailor({ joints, skin, eyes, brows, hair: rest })
  dress(tools)
  const bytes = Object.fromEntries(Object.entries(pictures).map(([use, file]) => [use, readFileSync(join(folder, file))]))
  return packHero({ asset: ASSET, ...tools.finish(bytes, look) })
}
