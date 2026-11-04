export type CIState = 'success' | 'pending' | 'failure' | 'unknown'

export interface GitHubPR {
  id: string
  number: number
  title: string
  url: string
  repo: string
  isDraft: boolean
  ci: CIState
  updatedAt: string
}

export interface GitHubRepoCI {
  repo: string
  branch: string
  state: CIState
  commitSha?: string
}

export interface GitHubPulse {
  configured: boolean
  login?: string
  totalStars: number
  myPRs: GitHubPR[]
  toReview: GitHubPR[]
  mainBranchCI: GitHubRepoCI
}

export interface GitHubActivityDay {
  date: string
  count: number
  level: 0 | 1 | 2 | 3 | 4
  weekday: number
}

export interface GitHubActivity {
  totalContributions: number
  days: GitHubActivityDay[]
}

export interface GitRepoStatus {
  repoName: string
  branch: string
  clean: boolean
  modifiedCount: number
  stagedCount: number
  untrackedCount: number
  ahead: number
  behind: number
  lastCommit?: {
    hash: string
    message: string
    relativeTime: string
  }
}
