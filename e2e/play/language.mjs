// The languages of the game and the texts of each, from assets/i18n.
import { readFileSync, readdirSync } from 'node:fs'
import { readTexts } from './helpers.mjs'

/** What a browser asks for to get a language of the game. */
export const LOCALES = { it: 'it-IT', en: 'en-US', es: 'es-ES' }

/** All texts of the game in one language, by their names. */
export function textsIn(language) {
  if (!LOCALES[language]) throw new Error(`no language ${language}; there are ${Object.keys(LOCALES).join(', ')}`)
  const folder = new URL(`../../assets/i18n/${language}/`, import.meta.url)
  return readTexts(...readdirSync(folder).filter(file => file.endsWith('.ftl')).map(file => readFileSync(new URL(file, folder), 'utf8')))
}

/** The other languages in the order in which a click in the options goes through them, and at last the first one again. */
export function roundFrom(language) {
  const all = Object.keys(LOCALES)
  const from = all.indexOf(language) + 1
  return [...all.slice(from), ...all.slice(0, from)]
}

/** Which of the words on the screen belong to one language and not to the other. Names that are the same in both do not count. */
export function wordsLeft(shown, before, now) {
  const [old, own] = [before, now].map(texts => new Set(Object.values(texts)))
  return shown.map(({ text }) => text).filter(text => old.has(text) && !own.has(text))
}
