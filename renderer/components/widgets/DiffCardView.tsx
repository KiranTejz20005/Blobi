import React, { useState } from 'react'
import { motion } from 'motion/react'
import { ChevronLeft, ExternalLink, FileCode, Check, Copy } from 'lucide-react'
import type { FileDiff, DiffLine } from '../../../shared/types/diff'

interface DiffCardViewProps {
  diffs: FileDiff[]
  initialIndex?: number
  onBack: () => void
  onOpenFile?: (path: string, line?: number) => void
}

const appleSpring = { type: 'spring' as const, stiffness: 420, damping: 30 }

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
          className="mt-4 px-3 py-1.5 text-xs bg-white/10 hover:bg-white/15 text-white rounded-full transition-colors"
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
      transition={appleSpring}
      className="flex flex-col h-full w-full max-h-[380px] text-white select-none overflow-hidden"
    >
      {/* Top Header Bar */}
      <div className="flex items-center justify-between gap-2 px-3 py-2.5 border-b border-white/[0.08] bg-[#141418]/90 backdrop-blur-2xl shrink-0">
        <div className="flex items-center gap-2 min-w-0">
          <button
            onClick={onBack}
            className="flex items-center gap-1 px-2.5 py-1 rounded-full text-[11px] font-medium text-white/75 bg-white/[0.06] hover:bg-white/[0.12] hover:text-white active:scale-95 transition-all cursor-pointer"
            title="Back to Agent view"
          >
            <ChevronLeft className="w-3.5 h-3.5" />
            <span>Back</span>
          </button>

          <div className="h-3.5 w-px bg-white/15" />

          <div className="flex items-center gap-1.5 min-w-0">
            <div className="w-5 h-5 rounded-md bg-blue-500/15 border border-blue-500/25 flex items-center justify-center shrink-0">
              <FileCode className="w-3 h-3 text-blue-400" />
            </div>
            <span className="font-semibold text-[12px] tracking-tight truncate text-white" title={activeDiff.path}>
              {activeDiff.fileName}
            </span>
          </div>

          <div className="flex items-center gap-1 shrink-0 font-mono text-[10.5px] font-semibold">
            {activeDiff.added > 0 && (
              <span className="px-1.5 py-0.2 rounded-full bg-emerald-500/15 text-emerald-400 border border-emerald-500/25">
                +{activeDiff.added}
              </span>
            )}
            {activeDiff.removed > 0 && (
              <span className="px-1.5 py-0.2 rounded-full bg-rose-500/15 text-rose-400 border border-rose-500/25">
                −{activeDiff.removed}
              </span>
            )}
          </div>
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          <button
            onClick={handleCopyPath}
            className="flex items-center gap-1 px-2.5 py-1 rounded-full text-[11px] font-medium text-white/60 bg-white/[0.04] hover:bg-white/[0.1] hover:text-white transition-all cursor-pointer"
            title="Copy file path"
          >
            {copied ? <Check className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5" />}
            <span>{copied ? 'Copied' : 'Path'}</span>
          </button>

          {onOpenFile && (
            <button
              onClick={() => onOpenFile(activeDiff.path)}
              className="flex items-center gap-1.5 px-3 py-1 rounded-full text-[11px] font-semibold bg-white text-black hover:bg-white/90 active:scale-95 transition-all shadow-xs cursor-pointer"
              title="Open file in Visual Studio Code"
            >
              <span>VS Code</span>
              <ExternalLink className="w-3 h-3" />
            </button>
          )}
        </div>
      </div>

      {/* Multi-file selector tabs if more than 1 file changed */}
      {diffs.length > 1 && (
        <div className="flex items-center gap-1.5 px-2.5 py-1.5 overflow-x-auto border-b border-white/[0.06] bg-black/30 shrink-0 no-scrollbar">
          {diffs.map((d, idx) => {
            const isSelected = idx === selectedIndex
            return (
              <button
                key={d.id || idx}
                onClick={() => setSelectedIndex(idx)}
                className={`flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium transition-all shrink-0 cursor-pointer ${
                  isSelected
                    ? 'bg-white/15 text-white shadow-xs border border-white/20'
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
      <div className="flex-1 overflow-y-auto overflow-x-auto font-mono text-[11.5px] leading-relaxed p-2.5 select-text bg-[#0c0c0e] divide-y divide-white/[0.04]">
        {activeDiff.tooLarge ? (
          <div className="flex flex-col items-center justify-center p-8 text-center">
            <span className="text-white/90 font-medium mb-1">Large file diff</span>
            <p className="text-white/50 text-xs max-w-sm mb-3">
              This change exceeds the in-notch live viewer limit ({activeDiff.added} additions, {activeDiff.removed} deletions).
            </p>
            {onOpenFile && (
              <button
                onClick={() => onOpenFile(activeDiff.path)}
                className="px-3.5 py-1.5 bg-white text-black rounded-full text-xs font-semibold hover:bg-white/90 active:scale-95 transition-all shadow-xs"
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
              <div key={hIdx} className="mb-3 last:mb-0 rounded-[10px] overflow-hidden border border-white/[0.06]">
                {/* Hunk Header */}
                <div className="px-2.5 py-1 bg-white/[0.04] text-white/40 text-[10px] font-mono select-none">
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
