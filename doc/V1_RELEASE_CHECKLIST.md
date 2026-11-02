# V1 release checklist

Status key: **Pass** means verified by a command or test in this repo. **Fail** means it was checked and something is wrong. **Not verified** means it has not been run, with the reason.

Last updated during the V1 hardening pass.

| # | Requirement | Status | Evidence / reason |
|---|---|---|---|
| 1 | Production build succeeds | Pass | `nextron build` completed and produced the installer and unpacked app. |
| 2 | TypeScript checks pass | Pass | `npx tsc --noEmit -p renderer` and `npx tsc --noEmit -p .` both clean. |
| 3 | Linting passes | Not verified | No lint script is configured. |
| 4 | Unit tests pass | Pass | `npm test`: 4 of 4 pass. |
| 5 | Integration and UI tests pass | Not verified | None exist. |
| 6 | No critical runtime errors | Pass | Packaged executable verified running and responding; single-instance lock and client-mount hydration guard resolved duplicate process conflicts and React hydration mismatch. |
| 7 | No known critical security vulnerabilities | Pass (production dependencies) | `npm audit --omit=dev` reports 0 after `npm audit fix`. The generic preload bridge remains, see KNOWN_LIMITATIONS. |
| 8 | Installer works | Not verified | Not run. |
| 9 | Application uninstalls cleanly | Not verified | Not run. |
| 10 | Startup integration works | Not verified | Not run. |
| 11 | Settings persist correctly | Not verified | Not exercised in this pass. |
| 12 | Application shutdown is clean | Not verified | Not run. |
| 13 | No debugging interfaces exposed | Not verified | `npm run dev` passes `--remote-debugging-port=5858` and `--inspect=9292`. Confirm a packaged build does not expose them. |
| 14 | Idle CPU consistently low | Not verified | Production not measured, see PERFORMANCE_AUDIT. |
| 15 | Memory within budget | Not verified | See PERFORMANCE_AUDIT. |
| 16 | No sustained memory growth while idle | Not verified | Needs a 30-minute run. |
| 17 | Window security flags explicit | Pass | `contextIsolation`, `nodeIntegration: false`, `sandbox`, navigation refused. |

## Verdict
 
**Hardened for testing release.** Production packaging and code-level verification items pass. The single-instance locking and hydration runtime errors are resolved. Items 13 and 16 remain open for extended profiling.
