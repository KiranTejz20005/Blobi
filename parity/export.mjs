// Writes scenarios.json, which the native parity check reads: `node export.mjs`.
import { writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { scenarios } from './scenarios.mjs'
writeFileSync(fileURLToPath(new URL('scenarios.json', import.meta.url)), JSON.stringify(scenarios, null, 1) + '\n')
