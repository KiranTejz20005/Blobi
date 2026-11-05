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
  /** A token is saved. Without one nothing is shown: there is no sample data. */
  configured: boolean
  /** A token is saved but GitHub could not be read (bad token, offline). */
  failed?: boolean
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
  configured: boolean
  failed?: boolean
  /** The contributions in the last year, as GitHub counts them. */
  totalContributions: number
  days: GitHubActivityDay[]
}

export interface GitRepoStatus {
  /** ready: read the repository. unset: none chosen. not-a-repo: the folder is not one. no-git: Git is not installed. */
  state: 'ready' | 'unset' | 'not-a-repo' | 'no-git'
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
