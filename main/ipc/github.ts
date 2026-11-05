import { dialog, ipcMain, shell } from 'electron'
import { execFile } from 'node:child_process'
import path from 'node:path'
import { readStore, writeStore } from '../store'
import type { GitHubPulse, GitHubActivity, CIState, GitHubPR, GitHubActivityDay, GitRepoStatus } from '../../shared/types/github'

const GRAPHQL_ENDPOINT = 'https://api.github.com/graphql'

function parseCIState(state: string | null | undefined): CIState {
  if (!state) return 'unknown'
  const upper = state.toUpperCase()
  if (upper === 'SUCCESS') return 'success'
  if (upper === 'PENDING' || upper === 'EXPECTED') return 'pending'
  if (upper === 'FAILURE' || upper === 'ERROR') return 'failure'
  return 'unknown'
}

function parseLevel(lvl: string | null | undefined): 0 | 1 | 2 | 3 | 4 {
  switch (lvl) {
    case 'FIRST_QUARTILE':
      return 1
    case 'SECOND_QUARTILE':
      return 2
    case 'THIRD_QUARTILE':
      return 3
    case 'FOURTH_QUARTILE':
      return 4
    default:
      return 0
  }
}

/** Runs git in `cwd`. `missing` means Git itself is not installed (as opposed to a command that failed). */
const git = (cwd: string, args: string[]) =>
  new Promise<{ ok: boolean; out: string; missing: boolean }>((resolve) => {
    execFile('git', args, { cwd, timeout: 4000, windowsHide: true }, (error, stdout) => {
      resolve({ ok: !error, out: error ? '' : stdout, missing: (error as NodeJS.ErrnoException | null)?.code === 'ENOENT' })
    })
  })

const emptyRepo = (state: GitRepoStatus['state'], repoName = ''): GitRepoStatus => ({
  state,
  repoName,
  branch: '',
  clean: true,
  modifiedCount: 0,
  stagedCount: 0,
  untrackedCount: 0,
  ahead: 0,
  behind: 0,
})

export function registerGitHubIpc() {
  ipcMain.handle('github:get-token', () => {
    return (readStore().settings?.github_token as string) || process.env.GITHUB_TOKEN || ''
  })

  ipcMain.handle('github:set-token', (_event, token: unknown) => {
    if (typeof token === 'string') {
      const s = readStore()
      writeStore({ ...s, settings: { ...s.settings, github_token: token.trim() } })
      return true
    }
    return false
  })

  /** Whether a token is saved, so Settings can say so without the token ever coming back to the page. */
  ipcMain.handle('github:has-token', () => Boolean(((readStore().settings?.github_token as string) || process.env.GITHUB_TOKEN || '').trim()))

  /** The repository the Local Git widget reads, or ''. */
  ipcMain.handle('github:get-repo-path', () => (readStore().settings?.gitRepoPath as string) || '')

  ipcMain.handle('github:pick-repo', async (): Promise<string | null> => {
    const picked = await dialog.showOpenDialog({ title: 'Choose a Git repository', properties: ['openDirectory'] })
    if (picked.canceled || !picked.filePaths[0]) return null
    const store = readStore()
    writeStore({ ...store, settings: { ...store.settings, gitRepoPath: picked.filePaths[0] } })
    return picked.filePaths[0]
  })

  ipcMain.handle('github:clear-repo', () => {
    const store = readStore()
    writeStore({ ...store, settings: { ...store.settings, gitRepoPath: '' } })
    return true
  })

  ipcMain.handle('github:get-pulse', async (): Promise<GitHubPulse> => {
    const token = ((readStore().settings?.github_token as string) || process.env.GITHUB_TOKEN || '').trim()

    // No token, nothing to show: the widget says what to do instead of inventing a PR.
    if (!token) {
      return { configured: false, totalStars: 0, myPRs: [], toReview: [], mainBranchCI: { repo: '', branch: '', state: 'unknown' } }
    }

    const query = `
      query {
        viewer {
          login
          repositories(first: 50, ownerAffiliations: OWNER) {
            nodes { stargazerCount defaultBranchRef { name target { ... on Commit { statusCheckRollup { state } } } } }
          }
          pullRequests(first: 15, states: OPEN, orderBy: {field: UPDATED_AT, direction: DESC}) {
            nodes {
              id number title url isDraft updatedAt
              repository { nameWithOwner }
              commits(last: 1) {
                nodes { commit { statusCheckRollup { state } } }
              }
            }
          }
        }
        search(query: "is:pr is:open review-requested:@me", type: ISSUE, first: 10) {
          nodes {
            ... on PullRequest {
              id number title url isDraft updatedAt
              repository { nameWithOwner }
              commits(last: 1) {
                nodes { commit { statusCheckRollup { state } } }
              }
            }
          }
        }
      }
    `

    try {
      const res = await fetch(GRAPHQL_ENDPOINT, {
        method: 'POST',
        headers: {
          Authorization: `Bearer ${token}`,
          'Content-Type': 'application/json',
          'User-Agent': 'NotchForYou-Desktop',
        },
        body: JSON.stringify({ query }),
      })

      if (!res.ok) {
        throw new Error(`GitHub API error ${res.status}`)
      }

      const json = await res.json()
      const data = json.data
      const viewer = data?.viewer
      const repos = viewer?.repositories?.nodes || []

      let totalStars = 0
      let mainCI: CIState = 'unknown'
      let mainBranch = 'main'
      let firstRepoName = 'Repository'

      for (const r of repos) {
        totalStars += r?.stargazerCount || 0
        if (!mainCI || mainCI === 'unknown') {
          const state = r?.defaultBranchRef?.target?.statusCheckRollup?.state
          if (state) {
            mainCI = parseCIState(state)
            mainBranch = r.defaultBranchRef?.name || 'main'
            firstRepoName = r?.nameWithOwner || 'Repository'
          }
        }
      }

      const myPRs: GitHubPR[] = (viewer?.pullRequests?.nodes || []).map((node: any) => ({
        id: node.id,
        number: node.number,
        title: node.title,
        url: node.url,
        repo: node.repository?.nameWithOwner || '',
        isDraft: Boolean(node.isDraft),
        ci: parseCIState(node.commits?.nodes?.[0]?.commit?.statusCheckRollup?.state),
        updatedAt: node.updatedAt,
      }))

      const toReview: GitHubPR[] = (data?.search?.nodes || []).map((node: any) => ({
        id: node.id,
        number: node.number,
        title: node.title,
        url: node.url,
        repo: node.repository?.nameWithOwner || '',
        isDraft: Boolean(node.isDraft),
        ci: parseCIState(node.commits?.nodes?.[0]?.commit?.statusCheckRollup?.state),
        updatedAt: node.updatedAt,
      }))

      return {
        configured: true,
        login: viewer?.login,
        totalStars,
        myPRs,
        toReview,
        mainBranchCI: {
          repo: firstRepoName,
          branch: mainBranch,
          state: mainCI,
        },
      }
    } catch {
      return {
        configured: true,
        failed: true,
        totalStars: 0,
        myPRs: [],
        toReview: [],
        mainBranchCI: { repo: 'Repo', branch: 'main', state: 'unknown' },
      }
    }
  })

  ipcMain.handle('github:get-activity', async (): Promise<GitHubActivity> => {
    const token = ((readStore().settings?.github_token as string) || process.env.GITHUB_TOKEN || '').trim()

    if (!token) return { configured: false, totalContributions: 0, days: [] }

    const query = `
      query {
        viewer {
          contributionsCollection {
            contributionCalendar {
              totalContributions
              weeks {
                contributionDays {
                  date
                  contributionCount
                  contributionLevel
                  weekday
                }
              }
            }
          }
        }
      }
    `

    try {
      const res = await fetch(GRAPHQL_ENDPOINT, {
        method: 'POST',
        headers: {
          Authorization: `Bearer ${token}`,
          'Content-Type': 'application/json',
          'User-Agent': 'NotchForYou-Desktop',
        },
        body: JSON.stringify({ query }),
      })

      if (!res.ok) throw new Error(`HTTP ${res.status}`)
      const json = await res.json()
      const cal = json?.data?.viewer?.contributionsCollection?.contributionCalendar

      const days: GitHubActivityDay[] = []
      for (const w of cal?.weeks || []) {
        for (const d of w?.contributionDays || []) {
          days.push({
            date: d.date,
            count: d.contributionCount,
            level: parseLevel(d.contributionLevel),
            weekday: d.weekday,
          })
        }
      }

      return {
        configured: true,
        totalContributions: cal?.totalContributions || 0,
        // The last year: each widget shows as many of the latest weeks as it has room for.
        days: days.slice(-371),
      }
    } catch {
      return { configured: true, failed: true, totalContributions: 0, days: [] }
    }
  })

  ipcMain.handle('github:open-url', (_event, url: unknown) => {
    if (typeof url === 'string' && (url.startsWith('https://github.com') || url.startsWith('http://github.com'))) {
      void shell.openExternal(url)
      return true
    }
    return false
  })

  ipcMain.handle('github:get-local-repo', async (): Promise<GitRepoStatus> => {
    const chosen = readStore().settings?.gitRepoPath
    if (typeof chosen !== 'string' || !chosen) return emptyRepo('unset')
    const repoName = path.basename(chosen)

    // Is it a repository at all, and is Git even installed? Neither is a clean tree.
    const inside = await git(chosen, ['rev-parse', '--is-inside-work-tree'])
    if (inside.missing) return emptyRepo('no-git', repoName)
    if (!inside.ok || inside.out.trim() !== 'true') return emptyRepo('not-a-repo', repoName)

    const status = await git(chosen, ['status', '--porcelain=v1', '-b'])
    const lines = status.out.split(/\r?\n/).filter(Boolean)
    const headLine = lines.shift() ?? ''
    // "## main...origin/main [ahead 1, behind 2]", "## No commits yet on main", "## HEAD (no branch)".
    const head = headLine.replace(/^## /, '').replace(/^(No commits yet|Initial commit) on /, '')
    const branch = head.split('...')[0].replace(/ \[.*\]$/, '').trim() || 'HEAD'
    const ahead = Number(/ahead (\d+)/.exec(headLine)?.[1] ?? 0)
    const behind = Number(/behind (\d+)/.exec(headLine)?.[1] ?? 0)

    let modifiedCount = 0
    let stagedCount = 0
    let untrackedCount = 0
    for (const line of lines) {
      const x = line[0]
      const y = line[1]
      if (x === '?' && y === '?') untrackedCount++
      else {
        if (x !== ' ' && x !== '?') stagedCount++
        if (y !== ' ' && y !== '?') modifiedCount++
      }
    }

    const commit = await git(chosen, ['log', '-1', '--format=%h|%s|%cr'])
    let lastCommit: GitRepoStatus['lastCommit']
    if (commit.ok && commit.out.trim()) {
      const [hash, ...rest] = commit.out.trim().split('|')
      // The subject may itself hold a "|"; the time is always the last part.
      const relativeTime = rest.pop() ?? ''
      lastCommit = { hash: hash || '', message: rest.join('|'), relativeTime }
    }

    return { state: 'ready', repoName, branch, clean: lines.length === 0, modifiedCount, stagedCount, untrackedCount, ahead, behind, lastCommit }
  })
}
