// Up to Node 26.7, `node --test <this package>` runs the package's entry point: this file, which loads every test beside it.
// From 26.8 on it searches the package for tests, as `node --test` without an argument does in every version.
// Do not call this folder `test`: a search takes every script below that name, so this file would run each test again.
import { readdirSync } from 'node:fs'

for (const name of readdirSync(import.meta.dirname).sort()) {
  if (name.endsWith('.test.mjs')) await import(`./${name}`)
}
