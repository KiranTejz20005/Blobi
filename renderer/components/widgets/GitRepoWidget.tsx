import React, { useEffect, useState } from 'react'
import { motion } from 'motion/react'
import { GitBranch, GitCommit, CheckCircle2, AlertCircle, ArrowUp, ArrowDown, FolderGit2 } from 'lucide-react'
import type { GitRepoStatus } from '../../../shared/types/github'

const spring = { type: 'spring' as const, stiffness: 450, damping: 32 }

export const GitRepoWidget: React.FC = () => {
  const [repo, setRepo] = useState<GitRepoStatus | null>(null)

  useEffect(() => {
    let active = true
    const load = () => {
      window.bridge?.invoke<GitRepoStatus>('github:get-local-repo').then((r) => {
        if (active && r) setRepo(r)
      })
    }

    load()
    const interval = setInterval(load, 5000)
    return () => {
      active = false
      clearInterval(interval)
    }
  }, [])

  if (!repo) {
    return (
      <div className="flex h-full w-full items-center justify-center gap-2 text-white/40 text-xs">
        <FolderGit2 className="w-3.5 h-3.5 animate-pulse text-[#0A84FF]" />
        <span className="font-medium tracking-tight">Checking local Git repository…</span>
      </div>
    )
  }

  const isClean = repo.clean && repo.modifiedCount === 0 && repo.stagedCount === 0 && repo.untrackedCount === 0

  return (
    <div className="flex h-full w-full select-none flex-col justify-between p-3 text-white">
      {/* ── Top Bar: Repo Name & Branch ── */}
      <div className="flex items-center justify-between h-[22px] shrink-0">
        <motion.div
          whileHover={{ scale: 1.03 }}
          transition={spring}
          className="flex items-center gap-1.5 min-w-0"
        >
          <div className="w-5 h-5 rounded-[6px] bg-purple-500/15 border border-purple-500/30 flex items-center justify-center shrink-0 text-purple-400">
            <FolderGit2 className="w-3 h-3" />
          </div>
          <span className="font-semibold text-[11.5px] tracking-tight text-white/95 truncate">
            {repo.repoName}
          </span>
        </motion.div>

        <div className="flex items-center gap-1">
          {repo.ahead > 0 && (
            <span className="flex items-center gap-0.5 px-1.5 py-0.2 rounded-full bg-blue-500/15 text-blue-400 border border-blue-500/25 text-[9.5px] font-semibold tabular-nums">
              <ArrowUp className="w-2.5 h-2.5" />
              <span>{repo.ahead}</span>
            </span>
          )}
          {repo.behind > 0 && (
            <span className="flex items-center gap-0.5 px-1.5 py-0.2 rounded-full bg-amber-500/15 text-amber-400 border border-amber-500/25 text-[9.5px] font-semibold tabular-nums">
              <ArrowDown className="w-2.5 h-2.5" />
              <span>{repo.behind}</span>
            </span>
          )}

          <motion.div
            whileHover={{ scale: 1.05 }}
            transition={spring}
            className="flex items-center gap-1 px-1.5 py-0.5 rounded-full bg-white/[0.08] border border-white/10 text-[10px] text-white/90 font-mono font-medium max-w-[90px] truncate"
          >
            <GitBranch className="w-2.5 h-2.5 text-purple-400 shrink-0" />
            <span className="truncate">{repo.branch}</span>
          </motion.div>
        </div>
      </div>

      {/* ── Center: Repository State ── */}
      <div className="flex flex-col gap-1.5 my-auto">
        {isClean ? (
          <div className="flex items-center gap-2 px-2.5 py-1.5 rounded-[10px] bg-emerald-500/10 border border-emerald-500/20 text-emerald-400">
            <CheckCircle2 className="w-3.5 h-3.5 shrink-0" />
            <div className="flex flex-col min-w-0">
              <span className="text-[11px] font-semibold leading-tight">Working Tree Clean</span>
              <span className="text-[9.5px] text-emerald-400/70 leading-tight">All changes committed locally</span>
            </div>
          </div>
        ) : (
          <div className="flex items-center gap-2 px-2.5 py-1.5 rounded-[10px] bg-amber-500/10 border border-amber-500/20 text-amber-400">
            <AlertCircle className="w-3.5 h-3.5 shrink-0" />
            <div className="flex items-center gap-1.5 text-[10.5px] font-semibold tabular-nums flex-wrap">
              {repo.modifiedCount > 0 && (
                <span className="px-1.5 py-0.2 rounded bg-amber-500/20 text-amber-300">
                  {repo.modifiedCount} modified
                </span>
              )}
              {repo.stagedCount > 0 && (
                <span className="px-1.5 py-0.2 rounded bg-emerald-500/20 text-emerald-300">
                  {repo.stagedCount} staged
                </span>
              )}
              {repo.untrackedCount > 0 && (
                <span className="px-1.5 py-0.2 rounded bg-white/15 text-white/80">
                  {repo.untrackedCount} untracked
                </span>
              )}
            </div>
          </div>
        )}
      </div>

      {/* ── Bottom: Last Commit ── */}
      <div className="flex items-center justify-between gap-1.5 h-[18px] shrink-0 text-[10px] text-white/50 border-t border-white/[0.05] pt-1">
        <div className="flex items-center gap-1.5 min-w-0 flex-1">
          <GitCommit className="w-3 h-3 text-white/40 shrink-0" />
          {repo.lastCommit ? (
            <>
              <span className="font-mono text-white/70 font-semibold shrink-0">
                {repo.lastCommit.hash}
              </span>
              <span className="truncate text-white/80">
                {repo.lastCommit.message}
              </span>
            </>
          ) : (
            <span className="truncate">No commits recorded</span>
          )}
        </div>
        {repo.lastCommit?.relativeTime && (
          <span className="text-[9px] text-white/40 shrink-0 tabular-nums">
            {repo.lastCommit.relativeTime}
          </span>
        )}
      </div>
    </div>
  )
}
