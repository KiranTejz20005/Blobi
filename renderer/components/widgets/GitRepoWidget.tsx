import React, { useEffect, useState } from 'react'
import { ArrowDown, ArrowUp, CheckCircle2, FolderGit2, GitBranch, GitCommit } from 'lucide-react'
import type { GitRepoStatus } from '../../../shared/types/github'
import { GitHeader, GitNeeds, GitPill } from './GitParts'

/**
 * The repository you chose in Settings, 4 × 2: its name and branch on top, what has changed
 * in the middle (three counts in three equal columns, so they never reflow as numbers
 * change), and the last commit along the bottom. It never claims a clean tree it could
 * not read: no folder, no Git, or a folder that is not a repository each say so.
 */
export const GitRepoWidget: React.FC = () => {
  const [repo, setRepo] = useState<GitRepoStatus | null>(null)

  useEffect(() => {
    let active = true
    const load = () => void window.bridge?.invoke<GitRepoStatus>('github:get-local-repo').then((r) => active && r && setRepo(r))
    load()
    const timer = setInterval(load, 5000)
    return () => {
      active = false
      clearInterval(timer)
    }
  }, [])

  const mark = <FolderGit2 size={12} strokeWidth={2.2} className="text-ios-purple" />
  const tint = 'bg-ios-purple/15'
  if (!repo) return <GitNeeds busy icon={mark} title="Local Git">Reading the repository…</GitNeeds>
  if (repo.state === 'unset') return <GitNeeds icon={mark} title="Local Git">Choose a repository in Settings to see its branch and changes.</GitNeeds>
  if (repo.state === 'no-git') return <GitNeeds icon={mark} title={repo.repoName || 'Local Git'}>Git isn't installed, or isn't on your PATH.</GitNeeds>
  if (repo.state === 'not-a-repo') return <GitNeeds icon={mark} title={repo.repoName || 'Local Git'}>That folder isn't a Git repository. Choose another in Settings.</GitNeeds>

  const counts = [
    { value: repo.modifiedCount, label: 'Modified', tone: 'text-ios-orange' },
    { value: repo.stagedCount, label: 'Staged', tone: 'text-ios-green' },
    { value: repo.untrackedCount, label: 'Untracked', tone: 'text-white' },
  ]

  return (
    <div className="flex h-full select-none flex-col justify-between text-white">
      <GitHeader
        icon={mark}
        tint={tint}
        title={repo.repoName}
        trailing={
          <>
            {repo.ahead > 0 && (
              <GitPill tone="blue" title={`${repo.ahead} to push`}>
                <ArrowUp size={11} strokeWidth={2.6} />
                {repo.ahead}
              </GitPill>
            )}
            {repo.behind > 0 && (
              <GitPill tone="orange" title={`${repo.behind} to pull`}>
                <ArrowDown size={11} strokeWidth={2.6} />
                {repo.behind}
              </GitPill>
            )}
            <GitPill mono title={repo.branch}>
              <GitBranch size={11} strokeWidth={2.4} className="shrink-0 text-ios-purple" />
              <span className="max-w-[84px] truncate">{repo.branch}</span>
            </GitPill>
          </>
        }
      />

      {repo.clean ? (
        <div className="flex items-center gap-2.5 self-stretch rounded-[10px] bg-ios-green/10 px-3 py-2">
          <CheckCircle2 size={18} strokeWidth={2.2} className="shrink-0 text-ios-green" />
          <div className="min-w-0">
            <span className="t-body block !font-semibold !leading-tight text-ios-green">Working tree clean</span>
            <span className="t-caption block !leading-tight">Nothing to commit</span>
          </div>
        </div>
      ) : (
        <div className="grid grid-cols-3 self-stretch rounded-[10px] bg-white/[0.05] py-2">
          {counts.map((c, i) => (
            <div key={c.label} className={`flex flex-col items-center ${i > 0 ? 'border-l border-white/[0.08]' : ''}`}>
              <span className={`t-headline ${c.value > 0 ? c.tone : 'text-white/35'}`}>{c.value}</span>
              <span className="t-caption mt-1 !leading-none">{c.label}</span>
            </div>
          ))}
        </div>
      )}

      <div className="flex h-5 items-center gap-1.5 border-t border-white/[0.08] pt-1.5">
        <GitCommit size={13} strokeWidth={2.2} className="shrink-0 text-white/55" />
        {repo.lastCommit ? (
          <>
            <span className="t-mono shrink-0 text-[11px] font-semibold text-white/75">{repo.lastCommit.hash}</span>
            <span className="t-callout min-w-0 flex-1 truncate !font-normal text-white/85">{repo.lastCommit.message}</span>
            <span className="t-caption shrink-0 tabular-nums !leading-none">{repo.lastCommit.relativeTime}</span>
          </>
        ) : (
          <span className="t-caption">No commits yet</span>
        )}
      </div>
    </div>
  )
}
