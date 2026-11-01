/**
 * Plan limits for AI coding tools — the same percentages Claude Code's /usage,
 * Codex's /status and Cursor's usage panel show. Each is read with the login
 * that tool already keeps on disk; tokens never leave the main process except
 * to their own provider.
 *
 * ponytail: no token refresh here — refreshing rotates the token the tool itself
 * relies on. The tool refreshes it next time it runs; the file is re-read each poll.
 */
import { app, dialog, ipcMain } from 'electron'
import fs from 'fs'
import os from 'os'
import path from 'path'
import { readStore, writeStore } from '../store'
import { announceStore } from './store'

export interface Limit {
  label: string
  /** Percent of the limit used, 0–100. */
  used: number
  resetsAt: string | null
}

export type ProviderLimits =
  | { name: string; limits: Limit[] }
  | { name: string; error: 'expired' | 'unavailable' }

/** Names a window by its length, so every provider reads the same way. */
const windowLabel = (seconds: number) =>
  seconds <= 86400 ? 'SESSION' : seconds <= 7 * 86400 ? 'WEEK' : 'MONTH'

const clamp = (value: number) => Math.min(100, Math.max(0, value ?? 0))

const readJson = async (file: string) =>
  JSON.parse(await fs.promises.readFile(path.join(os.homedir(), file), 'utf8'))

/** Last good reading per tool. A failed or rate-limited check shows this
 *  instead of an error, and checks closer than MIN_GAP reuse it outright — the
 *  endpoints rate-limit, and Claude Code polls the same one. */
const lastGood = new Map<string, { at: number; value: ProviderLimits }>()
const MIN_GAP = 60_000

/** Last good readings are kept on disk too, so a restart shows numbers at once
 *  instead of "unavailable" while the endpoint is rate-limiting. */
const CACHE = () => path.join(app.getPath('userData'), 'limits-cache.json')
let loaded = false
const loadCache = async () => {
  if (loaded) return
  loaded = true
  try {
    const saved = JSON.parse(await fs.promises.readFile(CACHE(), 'utf8')) as Record<string, { at: number; value: ProviderLimits }>
    for (const [name, entry] of Object.entries(saved)) if (!lastGood.has(name)) lastGood.set(name, entry)
  } catch {
    // No cache yet.
  }
}
const saveCache = () => fs.promises.writeFile(CACHE(), JSON.stringify(Object.fromEntries(lastGood))).catch(() => {})

/** A tool that answered "too many requests" is left alone until this time.
 *  Claude's usage endpoint allows only a few calls, shared with Claude Code. */
const BACKOFF = 5 * 60_000
const blockedUntil = new Map<string, number>()

/** `force`: someone pressed retry, so the back-off is skipped. */
async function cached(name: string, read: () => Promise<ProviderLimits | null>, force = false) {
  await loadCache()
  const previous = lastGood.get(name)
  if (previous && Date.now() - previous.at < MIN_GAP) return previous.value
  if (!force && (blockedUntil.get(name) ?? 0) > Date.now()) return previous?.value ?? { name, error: 'unavailable' as const }
  const value = await read()
  if (value && 'limits' in value) {
    lastGood.set(name, { at: Date.now(), value })
    void saveCache()
    return value
  }
  if (value && 'error' in value && value.error === 'unavailable') blockedUntil.set(name, Date.now() + BACKOFF)
  // A signed-out tool (null) drops out; any other failure keeps the last reading.
  return value && previous ? previous.value : value
}

/** Fetches with the tool's token; null when that tool is not signed in. */
async function fetchLimits(
  name: string,
  request: () => Promise<Response | null>,
  parse: (body: any) => Limit[],
): Promise<ProviderLimits | null> {
  let response: Response | null
  try {
    response = await request()
  } catch {
    // A missing or unreadable credentials file means the tool is not in use.
    return null
  }
  if (!response) return null
  if (response.status === 401 || response.status === 403) return { name, error: 'expired' }
  if (!response.ok) return { name, error: 'unavailable' }
  try {
    return { name, limits: parse(await response.json()) }
  } catch {
    return { name, error: 'unavailable' }
  }
}

const claude = (force?: boolean) =>
  cached('Claude', () => fetchLimits(
    'Claude',
    async () => {
      const oauth = (await readJson('.claude/.credentials.json')).claudeAiOauth
      if (!oauth?.accessToken) return null
      return fetch('https://api.anthropic.com/api/oauth/usage', {
        headers: {
          Authorization: `Bearer ${oauth.accessToken}`,
          'anthropic-beta': 'oauth-2025-04-20',
        },
      })
    },
    (body) =>
      [
        body.five_hour && { label: 'SESSION', used: clamp(body.five_hour.utilization), resetsAt: body.five_hour.resets_at },
        body.seven_day && { label: 'WEEK', used: clamp(body.seven_day.utilization), resetsAt: body.seven_day.resets_at },
      ].filter(Boolean) as Limit[],
  ), force)

const codex = (force?: boolean) =>
  cached('Codex', () => fetchLimits(
    'Codex',
    async () => {
      const tokens = (await readJson('.codex/auth.json')).tokens
      if (!tokens?.access_token) return null
      return fetch('https://chatgpt.com/backend-api/wham/usage', {
        headers: {
          Authorization: `Bearer ${tokens.access_token}`,
          'chatgpt-account-id': tokens.account_id,
          'User-Agent': 'codex_cli_rs',
        },
      })
    },
    // Plans differ: Go has one 30-day window, Plus and Pro a 5-hour and a weekly one.
    (body) =>
      [body.rate_limit?.primary_window, body.rate_limit?.secondary_window]
        .filter(Boolean)
        .map((window: any) => ({
          label: windowLabel(window.limit_window_seconds),
          used: clamp(window.used_percent),
          resetsAt: window.reset_at ? new Date(window.reset_at * 1000).toISOString() : null,
        })),
  ), force)

/** Cursor keeps its OAuth token in the editor's global-state SQLite, same path
 *  VS Code uses. Copy first: Cursor is often open and the DB is in WAL mode. */
const cursorStateDb = () => {
  const base =
    process.platform === 'darwin'
      ? path.join(os.homedir(), 'Library', 'Application Support')
      : process.platform === 'win32'
        ? process.env.APPDATA ?? path.join(os.homedir(), 'AppData', 'Roaming')
        : process.env.XDG_CONFIG_HOME ?? path.join(os.homedir(), '.config')
  return path.join(base, 'Cursor', 'User', 'globalStorage', 'state.vscdb')
}

const cursorAuthJson = () => {
  if (process.platform === 'win32') {
    const roaming = process.env.APPDATA ?? path.join(os.homedir(), 'AppData', 'Roaming')
    return path.join(roaming, 'Cursor', 'auth.json')
  }
  if (process.platform === 'darwin') return path.join(os.homedir(), '.cursor', 'auth.json')
  return path.join(process.env.XDG_CONFIG_HOME ?? path.join(os.homedir(), '.config'), 'cursor', 'auth.json')
}

const readCursorAccessToken = (): string | null => {
  try {
    const auth = JSON.parse(fs.readFileSync(cursorAuthJson(), 'utf8')) as { accessToken?: string }
    if (auth.accessToken && !auth.accessToken.startsWith('cursor-safe-storage:')) return auth.accessToken
  } catch {
    // CLI auth is optional; the editor login below is the usual path.
  }

  const file = cursorStateDb()
  if (!fs.existsSync(file)) return null
  const copy = path.join(app.getPath('temp'), `desknotch-cursor-${process.pid}.vscdb`)
  try {
    fs.copyFileSync(file, copy)
    for (const suffix of ['-wal', '-shm'] as const) {
      if (fs.existsSync(file + suffix)) fs.copyFileSync(file + suffix, copy + suffix)
    }
    // getBuiltinModule: the main bundle's webpack does not know node:sqlite.
    const { DatabaseSync } = process.getBuiltinModule('node:sqlite') as typeof import('node:sqlite')
    const db = new DatabaseSync(copy, { readOnly: true })
    try {
      const row = db.prepare(`SELECT value FROM ItemTable WHERE key = 'cursorAuth/accessToken'`).get() as
        | { value?: string | Buffer }
        | undefined
      let token = row?.value
      if (token == null) return null
      if (Buffer.isBuffer(token)) token = token.toString('utf8')
      // Some builds store the JWT as UTF-16; reading as UTF-8 puts a null after every char.
      if (token.includes('\u0000')) token = Buffer.from(token, 'utf16le').toString('utf8').replace(/\0/g, '')
      if (!token || token.startsWith('cursor-safe-storage:')) return null
      return token
    } finally {
      db.close()
    }
  } catch {
    return null
  } finally {
    for (const side of [copy, copy + '-wal', copy + '-shm']) {
      try {
        fs.unlinkSync(side)
      } catch {
        // Temp cleanup is best-effort.
      }
    }
  }
}

/** Account id for the dashboard cookie: the tail of the JWT `sub` after `|`. */
const cursorUserId = (jwt: string) => {
  try {
    const payload = JSON.parse(Buffer.from(jwt.split('.')[1]!.replace(/-/g, '+').replace(/_/g, '/'), 'base64').toString())
    const sub = String(payload.sub ?? '')
    return sub.includes('|') ? sub.slice(sub.lastIndexOf('|') + 1) : sub
  } catch {
    return null
  }
}

const epochMs = (value: unknown) => {
  if (typeof value === 'number' && Number.isFinite(value)) return value
  if (typeof value === 'string' && value.trim()) {
    const asNumber = Number(value)
    if (Number.isFinite(asNumber)) return asNumber
    const asDate = Date.parse(value)
    if (Number.isFinite(asDate)) return asDate
  }
  return null
}

/** Cursor's included usage: a weekly pool on current plans, or Cursor-models /
 *  other-models pools on legacy ones — surfaced as the same SESSION / WEEK /
 *  MONTH chips Claude and Codex use. */
const parseCursorLimits = (body: any, planInfo?: any): Limit[] => {
  if (body?.enabled === false) return []
  const plan = body?.planUsage ?? body?.individualUsage?.plan
  if (!plan || plan.enabled === false) return []

  const start = epochMs(body.billingCycleStart)
  const end = epochMs(body.billingCycleEnd) ?? epochMs(planInfo?.planInfo?.includedUsageResetsAt)
  const resetsAt = end != null ? new Date(end).toISOString() : null
  const seconds = start != null && end != null ? (end - start) / 1000 : null

  const period = planInfo?.planInfo?.includedUsagePeriod
  const weekly =
    period === 'INCLUDED_USAGE_PERIOD_WEEKLY' ||
    period === 2 ||
    (seconds != null && seconds > 86_400 && seconds <= 7.5 * 86_400)

  const auto = typeof plan.autoPercentUsed === 'number' ? plan.autoPercentUsed : null
  const api = typeof plan.apiPercentUsed === 'number' ? plan.apiPercentUsed : null
  const total = typeof plan.totalPercentUsed === 'number' ? plan.totalPercentUsed : null

  if (weekly) {
    const used = total ?? auto
    return used == null ? [] : [{ label: 'WEEK', used: clamp(used), resetsAt }]
  }

  // Legacy dual pool: Cursor models as the short chip, other models as the week chip —
  // the same pairing other usage monitors use for these two percentages.
  const label = seconds != null ? windowLabel(seconds) : 'MONTH'
  const limits: Limit[] = []
  const primary = auto ?? total
  if (primary != null) {
    limits.push({ label: api != null ? 'SESSION' : label, used: clamp(primary), resetsAt })
  }
  if (api != null) limits.push({ label: 'WEEK', used: clamp(api), resetsAt })
  return limits
}

const cursor = (force?: boolean) =>
  cached('Cursor', async () => {
    const token = readCursorAccessToken()
    if (!token) return null

    const headers = {
      Authorization: `Bearer ${token}`,
      'Content-Type': 'application/json',
      'Connect-Protocol-Version': '1',
    }

    try {
      const [periodRes, planRes] = await Promise.all([
        fetch('https://api2.cursor.sh/aiserver.v1.DashboardService/GetCurrentPeriodUsage', {
          method: 'POST',
          headers,
          body: '{}',
        }),
        fetch('https://api2.cursor.sh/aiserver.v1.DashboardService/GetPlanInfo', {
          method: 'POST',
          headers,
          body: '{}',
        }),
      ])

      if (periodRes.status === 401 || periodRes.status === 403) return { name: 'Cursor', error: 'expired' as const }
      if (periodRes.ok) {
        const period = await periodRes.json()
        const planInfo = planRes.ok ? await planRes.json().catch(() => null) : null
        const limits = parseCursorLimits(period, planInfo)
        if (limits.length) return { name: 'Cursor', limits }
      }

      // Dashboard summary is a fallback when the application service drifts or
      // rejects the account; it can lag on weekly plans, so prefer the above.
      const userId = cursorUserId(token)
      if (!userId) return { name: 'Cursor', error: 'unavailable' as const }
      const summaryRes = await fetch('https://cursor.com/api/usage-summary', {
        headers: { Cookie: `WorkosCursorSessionToken=${userId}%3A%3A${token}` },
      })
      if (summaryRes.status === 401 || summaryRes.status === 403) return { name: 'Cursor', error: 'expired' as const }
      if (!summaryRes.ok) return { name: 'Cursor', error: 'unavailable' as const }
      const limits = parseCursorLimits(await summaryRes.json())
      return limits.length ? { name: 'Cursor', limits } : { name: 'Cursor', error: 'unavailable' as const }
    } catch {
      return { name: 'Cursor', error: 'unavailable' as const }
    }
  }, force)

/** Asks once before any login is read. Every notch shares the one question. */
let asking: Promise<boolean> | null = null
const askConsent = async () => {
  const { response } = await dialog.showMessageBox({
    type: 'question',
    title: 'NotchForYou',
    message: 'Show your Claude, Codex and Cursor usage?',
    detail:
      'NotchForYou uses the sign-in Claude Code, Codex and Cursor already keep on this PC, only to ask Anthropic, OpenAI or Cursor for your usage. ' +
      'Nothing is stored or sent anywhere else. You can turn this off in Settings.',
    buttons: ['Allow', 'Not now'],
    defaultId: 0,
    cancelId: 1,
    noLink: true,
  })
  const allowed = response === 0
  const store = readStore()
  const settings = { ...store.settings }
  if (!allowed) {
    // Declined: the AI readings go away, so switching them back on is how to be asked again.
    settings.showAiUsage = false
    if (settings.collapsedRight === 'ai') settings.collapsedRight = 'time'
  }
  writeStore({ ...store, aiConsent: allowed, settings })
  if (!allowed) announceStore('settings', settings)
  return allowed
}

/** Whether the logins may be read now, asking first when the user wants AI usage
 *  but has not said yes: on first use, or after switching it back on. */
const consented = async () => {
  const { aiConsent, settings } = readStore()
  if (aiConsent === true) return true
  const wantsAi = aiConsent === null || settings.showAiUsage === true || settings.collapsedRight === 'ai'
  if (!wantsAi) return false
  asking ??= askConsent().finally(() => (asking = null))
  return asking
}

/** Whether any supported tool has a sign-in on this PC. Only existence is checked
 *  here, never contents, so nobody is asked about a tool they do not use. */
const signedIn = () =>
  ['.claude/.credentials.json', '.codex/auth.json'].some((file) => fs.existsSync(path.join(os.homedir(), file))) ||
  fs.existsSync(cursorStateDb()) ||
  fs.existsSync(cursorAuthJson())

export function registerLimitsIpc() {
  ipcMain.handle('ai:limits', async (_event, force?: unknown) => {
    if (!signedIn() || !(await consented())) return []
    return (await Promise.all([claude(force === true), codex(force === true), cursor(force === true)])).filter(
      Boolean,
    ) as ProviderLimits[]
  })
}
