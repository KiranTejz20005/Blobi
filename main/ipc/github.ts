import { ipcMain, shell } from 'electron'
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

  ipcMain.handle('github:get-pulse', async (): Promise<GitHubPulse> => {
    const token = ((readStore().settings?.github_token as string) || process.env.GITHUB_TOKEN || '').trim()

    if (!token) {
      return {
        configured: false,
        totalStars: 42,
        myPRs: [
          {
            id: 'pr-demo-1',
            number: 9,
            title: 'feat: monetization & in-notch agent chat',
            url: 'https://github.com/KiranTejz20005/NotchForYou/pull/9',
            repo: 'KiranTejz20005/NotchForYou',
            isDraft: false,
            ci: 'success',
            updatedAt: new Date().toISOString(),
          },
        ],
        toReview: [],
        mainBranchCI: {
          repo: 'KiranTejz20005/NotchForYou',
          branch: 'master',
          state: 'success',
        },
      }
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
        totalStars: 0,
        myPRs: [],
        toReview: [],
        mainBranchCI: { repo: 'Repo', branch: 'main', state: 'unknown' },
      }
    }
  })

  ipcMain.handle('github:get-activity', async (): Promise<GitHubActivity> => {
    const token = ((readStore().settings?.github_token as string) || process.env.GITHUB_TOKEN || '').trim()

    if (!token) {
      // Return simulated 23-week preview pattern
      const days: GitHubActivityDay[] = []
      const now = new Date()
      for (let i = 160; i >= 0; i--) {
        const d = new Date(now)
        d.setDate(d.getDate() - i)
        const count = ((i % 5 === 0 ? 3 : 0) + (i % 7 === 1 ? 5 : 0)) % 7
        const level = count >= 5 ? 4 : count >= 3 ? 3 : count >= 1 ? 2 : (i % 2 === 0 ? 1 : 0)
        days.push({
          date: d.toISOString().split('T')[0],
          count,
          level: level as 0 | 1 | 2 | 3 | 4,
          weekday: d.getDay(),
        })
      }
      return { totalContributions: 248, days }
    }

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
        totalContributions: cal?.totalContributions || 0,
        days: days.slice(-161), // Keep last 23 weeks (23 * 7 = 161 days)
      }
    } catch {
      return { totalContributions: 0, days: [] }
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
    const cwd = process.cwd()
    const repoName = path.basename(cwd)
    try {
      const statusRaw = await new Promise<string>((resolve) => {
        execFile('git', ['status', '--porcelain=v1', '-b'], { cwd, timeout: 4000, windowsHide: true }, (err, stdout) => {
          resolve(err ? '' : stdout)
        })
      })

      if (!statusRaw) {
        return {
          repoName,
          branch: 'main',
          clean: true,
          modifiedCount: 0,
          stagedCount: 0,
          untrackedCount: 0,
          ahead: 0,
          behind: 0,
        }
      }

      const lines = statusRaw.split(/\r?\n/).filter(Boolean)
      const headLine = lines.shift() ?? ''
      const branchMatch = /^## ([^\.\s]+)/.exec(headLine)
      const branch = branchMatch ? branchMatch[1] : 'main'

      const aheadMatch = /ahead (\d+)/.exec(headLine)
      const ahead = aheadMatch ? parseInt(aheadMatch[1], 10) : 0

      const behindMatch = /behind (\d+)/.exec(headLine)
      const behind = behindMatch ? parseInt(behindMatch[1], 10) : 0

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

      const clean = lines.length === 0

      const commitRaw = await new Promise<string>((resolve) => {
        execFile('git', ['log', '-1', '--format=%h|%s|%cr'], { cwd, timeout: 4000, windowsHide: true }, (err, stdout) => {
          resolve(err ? '' : stdout.trim())
        })
      })

      let lastCommit: GitRepoStatus['lastCommit']
      if (commitRaw) {
        const [hash, message, relativeTime] = commitRaw.split('|')
        lastCommit = { hash: hash || '', message: message || '', relativeTime: relativeTime || '' }
      }

      return {
        repoName,
        branch,
        clean,
        modifiedCount,
        stagedCount,
        untrackedCount,
        ahead,
        behind,
        lastCommit,
      }
    } catch {
      return {
        repoName,
        branch: 'main',
        clean: true,
        modifiedCount: 0,
        stagedCount: 0,
        untrackedCount: 0,
        ahead: 0,
        behind: 0,
      }
    }
  })
}
