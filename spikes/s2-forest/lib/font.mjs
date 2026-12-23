// Reads the character map of an OpenType font.

/** Code points that the font can show, from its Unicode subtables (formats 4 and 12). */
export function charactersOf(font) {
  const tables = font.readUInt16BE(4)
  const entry = Array.from({ length: tables }, (_, i) => 12 + i * 16).find(at => font.toString('latin1', at, at + 4) === 'cmap')
  if (entry === undefined) throw new Error('the font has no character map')
  const map = font.subarray(font.readUInt32BE(entry + 8))
  const characters = new Set()
  for (let i = 0; i < map.readUInt16BE(2); i++) {
    const table = map.subarray(map.readUInt32BE(4 + i * 8 + 4))
    const format = table.readUInt16BE(0)
    if (format === 4) readSegments(table, characters)
    if (format === 12) readGroups(table, characters)
  }
  return characters
}

function readSegments(table, characters) {
  const size = table.readUInt16BE(6)
  const [ends, starts, deltas, offsets] = [14, 16 + size, 16 + 2 * size, 16 + 3 * size]
  for (let at = 0; at < size; at += 2) {
    const [start, end] = [table.readUInt16BE(starts + at), table.readUInt16BE(ends + at)]
    const [delta, offset] = [table.readUInt16BE(deltas + at), table.readUInt16BE(offsets + at)]
    for (let code = start; code <= end && code !== 0xffff; code++) {
      let glyph = code
      if (offset) glyph = table.readUInt16BE(offsets + at + offset + (code - start) * 2)
      // Glyph 0 is the box for unknown characters.
      if (offset && glyph === 0) continue
      if (((glyph + delta) & 0xffff) !== 0) characters.add(code)
    }
  }
}

function readGroups(table, characters) {
  for (let i = 0; i < table.readUInt32BE(12); i++) {
    const [start, end, glyph] = [0, 4, 8].map(at => table.readUInt32BE(16 + i * 12 + at))
    for (let code = start; code <= end; code++) if (glyph + code - start !== 0) characters.add(code)
  }
}

/** Characters of the text that the font does not have; white space does not count. */
export function missingCharacters(font, text) {
  const characters = charactersOf(font)
  return [...new Set(text.replace(/\s/g, ''))].filter(character => !characters.has(character.codePointAt(0)))
}
