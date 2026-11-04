import React, { useState } from 'react'
import { motion } from 'framer-motion'
import { ChevronLeft, ExternalLink, FileCode, Check, Copy } from 'lucide-react'
import type { FileDiff, DiffLine } from '../../../shared/types/diff'

interface DiffCardViewProps {
  diffs: FileDiff[]
  initialIndex?: number
  onBack: () => void
  onOpenFile?: (path: string, line?: number) => void
}

export const DiffCardView: React.FC<DiffCardViewProps> = ({
  diffs,
  initialIndex = 0,
  onBack,
  onOpenFile,
}) => {
  const [selectedIndex, setSelectedIndex] = useState(
    Math.min(Math.max(0, initialIndex), Math.max(0, diffs.length - 1))
  )
  const [copied, setCopied] = useState(false)

  const activeDiff = diffs[selectedIndex]

  const handleCopyPath = () => {
    if (!activeDiff) return
    navigator.clipboard?.writeText(activeDiff.path)
    setCopied(true)
    setTimeout(() => setCopied(false), 2000)
  }

  if (!activeDiff) {
    return (
      <div className="flex flex-col items-center justify-center h-64 text-center px-4">
        <FileCode className="w-8 h-8 text-white/30 mb-2" />
        <p className="text-sm font-medium text-white/70">No file diffs available</p>
        <button
          onClick={onBack}
          className="mt-4 px-3 py-1.5 text-xs bg-white/10 hover:bg-white/15 text-white rounded-lg transition-colors"
        >
          Go Back
        </button>
      </div>
    )
  }

  const allLines: DiffLine[] = activeDiff.hunks.flatMap((h) => h.lines)

  return (
    <motion.div
      initial={{ opacity: 0, y: 10, scale: 0.98 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      exit={{ opacity: 0, y: -10, scale: 0.98 }}
      transition={{ duration: 0.22, ease: [0.16, 1, 0.3, 1] }}
      className="flex flex-col h-full w-full max-h-[380px] text-white select-none overflow-hidden"
    >
      {/* Top Header Bar */}
      <div className="flex items-center justify-between gap-2 px-3 py-2 border-b border-white/[0.08] bg-black/40 backdrop-blur-md shrink-0">
        <div className="flex items-center gap-2 min-w-0">
          <button
            onClick={onBack}
            className="flex items-center gap-1 px-2 py-1 rounded-md text-xs font-medium text-white/70 hover:text-white hover:bg-white/10 active:scale-95 transition-all"
            title="Back to Agent view"
          >
            <ChevronLeft className="w-4 h-4" />
            <span>Back</span>
          </button>

          <div className="h-3.5 w-px bg-white/15" />

          <div className="flex items-center gap-1.5 min-w-0">
            <FileCode className="w-3.5 h-3.5 text-blue-400 shrink-0" />
            <span className="font-semibold text-xs tracking-tight truncate text-white" title={activeDiff.path}>
              {activeDiff.fileName}
            </span>
          </div>

          <div className="flex items-center gap-1 shrink-0 font-mono text-[11px] font-semibold">
            {activeDiff.added > 0 && (
              <span className="px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-400 border border-emerald-500/25">
                +{activeDiff.added}
              </span>
            )}
            {activeDiff.removed > 0 && (
              <span className="px-1.5 py-0.5 rounded bg-rose-500/15 text-rose-400 border border-rose-500/25">
                −{activeDiff.removed}
              </span>
            )}
          </div>
        </div>

        <div className="flex items-center gap-1 shrink-0">
          <button
            onClick={handleCopyPath}
            className="flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-medium text-white/60 hover:text-white hover:bg-white/10 transition-colors"
            title="Copy file path"
          >
            {copied ? <Check className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5" />}
            <span>{copied ? 'Copied' : 'Path'}</span>
          </button>

          {onOpenFile && (
            <button
              onClick={() => onOpenFile(activeDiff.path)}
              className="flex items-center gap-1 px-2.5 py-1 rounded-md text-[11px] font-medium bg-blue-500/20 text-blue-300 hover:bg-blue-500/30 border border-blue-500/30 active:scale-95 transition-all"
              title="Open file in Visual Studio Code"
            >
              <span>Open in VS Code</span>
              <ExternalLink className="w-3 h-3" />
            </button>
          )}
        </div>
      </div>

      {/* Multi-file selector tabs if more than 1 file changed */}
      {diffs.length > 1 && (
        <div className="flex items-center gap-1 px-2 py-1.5 overflow-x-auto border-b border-white/[0.06] bg-black/20 shrink-0 no-scrollbar">
          {diffs.map((d, idx) => {
            const isSelected = idx === selectedIndex
            return (
              <button
                key={d.id || idx}
                onClick={() => setSelectedIndex(idx)}
                className={`flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11px] font-medium transition-all shrink-0 ${
                  isSelected
                    ? 'bg-white/15 text-white shadow-sm border border-white/20'
                    : 'text-white/60 hover:text-white hover:bg-white/5 border border-transparent'
                }`}
              >
                <span className="truncate max-w-[120px]">{d.fileName}</span>
                <span className="font-mono text-[10px] text-emerald-400">+{d.added}</span>
                <span className="font-mono text-[10px] text-rose-400">−{d.removed}</span>
              </button>
            )
          })}
        </div>
      )}

      {/* Diff Content View */}
      <div className="flex-1 overflow-y-auto overflow-x-auto font-mono text-[11.5px] leading-relaxed p-2 select-text bg-[#0a0a0c]/80 divide-y divide-white/[0.04]">
        {activeDiff.tooLarge ? (
          <div className="flex flex-col items-center justify-center p-8 text-center">
            <span className="text-amber-400 font-medium mb-1">Large file diff</span>
            <p className="text-white/60 text-xs max-w-sm mb-3">
              This change exceeds the in-notch live viewer limit ({activeDiff.added} additions, {activeDiff.removed} deletions).
            </p>
            {onOpenFile && (
              <button
                onClick={() => onOpenFile(activeDiff.path)}
                className="px-3 py-1.5 bg-blue-500/20 text-blue-300 rounded-lg text-xs font-medium border border-blue-500/30 hover:bg-blue-500/30 transition-all"
              >
                Open in Editor to view full diff
              </button>
            )}
          </div>
        ) : allLines.length === 0 ? (
          <div className="flex items-center justify-center p-8 text-center text-white/50 text-xs">
            No line changes recorded for this file
          </div>
        ) : (
          <div className="min-w-full">
            {activeDiff.hunks.map((hunk, hIdx) => (
              <div key={hIdx} className="mb-3 last:mb-0 rounded-md overflow-hidden border border-white/[0.06]">
                {/* Hunk Header */}
                <div className="px-2 py-0.5 bg-white/[0.04] text-white/40 text-[10px] font-mono select-none">
                  @@ -{hunk.origStart} +{hunk.newStart} @@
                </div>

                {/* Hunk Lines */}
                {hunk.lines.map((line, lIdx) => {
                  const isAdd = line.kind === 'added'
                  const isRem = line.kind === 'removed'

                  return (
                    <div
                      key={lIdx}
                      className={`flex items-start px-2 py-0.5 transition-colors ${
                        isAdd
                          ? 'bg-emerald-500/12 text-emerald-200'
                          : isRem
                          ? 'bg-rose-500/12 text-rose-200'
                          : 'text-white/75 hover:bg-white/[0.02]'
                      }`}
                    >
                      {/* Line numbers gutter */}
                      <span className="w-8 shrink-0 text-right pr-2 text-white/25 select-none text-[10px]">
                        {line.origLine > 0 ? line.origLine : ''}
                      </span>
                      <span className="w-8 shrink-0 text-right pr-2 text-white/25 select-none text-[10px]">
                        {line.newLine > 0 ? line.newLine : ''}
                      </span>

                      {/* Diff symbol */}
                      <span
                        className={`w-4 shrink-0 text-center select-none font-bold ${
                          isAdd ? 'text-emerald-400' : isRem ? 'text-rose-400' : 'text-white/20'
                        }`}
                      >
                        {isAdd ? '+' : isRem ? '−' : ' '}
                      </span>

                      {/* Code line content */}
                      <span className="flex-1 whitespace-pre-wrap break-all pr-2 font-mono">
                        {line.text || ' '}
                      </span>
                    </div>
                  )
                })}
              </div>
            ))}
          </div>
        )}
      </div>
    </motion.div>
  )
}
