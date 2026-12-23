import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { charactersOf, missingCharacters } from '../lib/font.mjs'

const font = readFileSync(new URL('../../../assets/fonts/Cantarell-Regular.otf', import.meta.url))
const sample = readFileSync(new URL('../src/sample.txt', import.meta.url), 'utf8')

test('the character map holds letters and accents but no Chinese', () => {
  const characters = charactersOf(font)
  for (const character of 'AzÈàù€«') assert.ok(characters.has(character.codePointAt(0)), character)
  assert.ok(!characters.has('漢'.codePointAt(0)))
  assert.ok(characters.size > 500)
})

test('missing characters are named once', () => {
  assert.deepEqual(missingCharacters(font, 'più 漢字 漢\n'), ['漢', '字'])
})

test('the sample has every Italian letter and sign, and the font has them all', () => {
  const needed = 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789àèéìíîòóùúÀÈÉÌÍÎÒÓÙÚ.,;:!?…«»“”‘’\'"()[]-–—€%°ªº/&@#*+=×÷'
  for (const character of needed) assert.ok(sample.includes(character), character)
  assert.deepEqual(missingCharacters(font, sample), [])
})
