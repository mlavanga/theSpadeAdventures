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
