import path from 'path'
import type { Configuration, RuleSetRule } from 'webpack'

const config = {
  webpack: (defaultConfig: Configuration, _env: 'development' | 'production') => {
    // Add the SMTC worker as a second entry so webpack compiles it to app/smtc-worker.js.
    const entry = defaultConfig.entry as Record<string, string>
    entry['smtc-worker'] = path.join(process.cwd(), 'main', 'smtc-worker.ts')

    // Allow webpack to process TypeScript files from shared/ and main/
    if (defaultConfig.module?.rules) {
      for (const rule of defaultConfig.module.rules as RuleSetRule[]) {
        if (rule && typeof rule === 'object' && rule.test instanceof RegExp && rule.test.test('sample.ts')) {
          const sharedPath = path.join(process.cwd(), 'shared')
          if (Array.isArray(rule.include)) {
            if (!rule.include.includes(sharedPath)) {
              rule.include.push(sharedPath)
            }
          } else if (rule.include) {
            rule.include = [rule.include as string, sharedPath]
          }
        }
      }
    }

    return defaultConfig
  },
}

export default config
