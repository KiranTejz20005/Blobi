import React, { useState } from 'react'
import { Check, Copy } from 'lucide-react'

interface MarkdownTextProps {
  content: string
  className?: string
}

/**
 * Cleanly formats markdown into Apple HIG dark mode elements.
 * Handles headings, bold, italics, inline code, code blocks, lists, quotes, and links.
 */
export const MarkdownText: React.FC<MarkdownTextProps> = ({ content, className = '' }) => {
  // Strip raw system prompt tags and truncation markers
  const cleaned = content
    .replace(/<USER_REQUEST>([\s\S]*?)<\/USER_REQUEST>/g, '$1')
    .replace(/<truncated\s+\d+\s+bytes>/gi, '')
    .trim()

  const blocks = parseBlocks(cleaned)

  return (
    <div className={`space-y-2 text-[12.5px] leading-relaxed text-white/90 break-words ${className}`}>
      {blocks.map((block, idx) => (
        <BlockRenderer key={idx} block={block} />
      ))}
    </div>
  )
}

interface Block {
  type: 'heading' | 'code' | 'list' | 'ordered-list' | 'quote' | 'paragraph' | 'divider'
  level?: number
  items?: string[]
  language?: string
  text?: string
}

function parseBlocks(markdown: string): Block[] {
  const lines = markdown.split(/\r?\n/)
  const blocks: Block[] = []
  let i = 0

  while (i < lines.length) {
    const line = lines[i]

    // Empty lines
    if (!line.trim()) {
      i++
      continue
    }

    // Horizontal rule
    if (/^(---|___|\*\*\*)$/.test(line.trim())) {
      blocks.push({ type: 'divider' })
      i++
      continue
    }

    // Code block: ```lang ... ```
    if (line.trim().startsWith('```')) {
      const language = line.trim().slice(3).trim()
      const codeLines: string[] = []
      i++
      while (i < lines.length && !lines[i].trim().startsWith('```')) {
        codeLines.push(lines[i])
        i++
      }
      if (i < lines.length && lines[i].trim().startsWith('```')) {
        i++
      }
      blocks.push({ type: 'code', language, text: codeLines.join('\n') })
      continue
    }

    // Headings: #, ##, ###, ####
    const headingMatch = line.match(/^(#{1,6})\s+(.+)$/)
    if (headingMatch) {
      blocks.push({
        type: 'heading',
        level: headingMatch[1].length,
        text: headingMatch[2].trim(),
      })
      i++
      continue
    }

    // Blockquote: > text
    if (line.startsWith('>')) {
      const quoteLines: string[] = [line.replace(/^>\s?/, '')]
      i++
      while (i < lines.length && lines[i].startsWith('>')) {
        quoteLines.push(lines[i].replace(/^>\s?/, ''))
        i++
      }
      blocks.push({ type: 'quote', text: quoteLines.join('\n') })
      continue
    }

    // Unordered list: - or *
    if (/^\s*[-*]\s+/.test(line)) {
      const items: string[] = []
      while (i < lines.length && /^\s*[-*]\s+/.test(lines[i])) {
        items.push(lines[i].replace(/^\s*[-*]\s+/, '').trim())
        i++
      }
      blocks.push({ type: 'list', items })
      continue
    }

    // Ordered list: 1. or 2.
    if (/^\s*\d+\.\s+/.test(line)) {
      const items: string[] = []
      while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) {
        items.push(lines[i].replace(/^\s*\d+\.\s+/, '').trim())
        i++
      }
      blocks.push({ type: 'ordered-list', items })
      continue
    }

    // Regular paragraph: gather consecutive lines
    const pLines: string[] = [line]
    i++
    while (
      i < lines.length &&
      lines[i].trim() &&
      !lines[i].trim().startsWith('```') &&
      !lines[i].startsWith('#') &&
      !lines[i].startsWith('>') &&
      !/^\s*[-*]\s+/.test(lines[i]) &&
      !/^\s*\d+\.\s+/.test(lines[i]) &&
      !/^(---|___|\*\*\*)$/.test(lines[i].trim())
    ) {
      pLines.push(lines[i])
      i++
    }
    blocks.push({ type: 'paragraph', text: pLines.join(' ') })
  }

  return blocks
}

const BlockRenderer: React.FC<{ block: Block }> = ({ block }) => {
  switch (block.type) {
    case 'heading': {
      if (block.level === 1) {
        return <h1 className="mt-3.5 mb-1.5 text-[15px] font-bold text-white tracking-tight">{renderInline(block.text ?? '')}</h1>
      }
      if (block.level === 2) {
        return <h2 className="mt-3 mb-1 text-[13.5px] font-semibold text-white tracking-tight">{renderInline(block.text ?? '')}</h2>
      }
      return <h3 className="mt-2 mb-0.5 text-[12.5px] font-semibold text-white/95">{renderInline(block.text ?? '')}</h3>
    }

    case 'divider':
      return <hr className="my-2 border-white/[0.08]" />

    case 'quote':
      return (
        <blockquote className="my-1.5 border-l-2 border-[#0A84FF] bg-white/[0.03] py-1 pl-2.5 pr-2 rounded-r-md text-[12px] italic text-white/70">
          {renderInline(block.text ?? '')}
        </blockquote>
      )

    case 'list':
      return (
        <ul className="my-1 space-y-1 pl-1">
          {block.items?.map((item, idx) => (
            <li key={idx} className="flex items-start gap-2">
              <span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-white/40" />
              <span className="flex-1">{renderInline(item)}</span>
            </li>
          ))}
        </ul>
      )

    case 'ordered-list':
      return (
        <ol className="my-1 space-y-1 pl-1">
          {block.items?.map((item, idx) => (
            <li key={idx} className="flex items-start gap-1.5">
              <span className="shrink-0 font-mono text-[11px] font-medium text-white/45 w-4 text-right">
                {idx + 1}.
              </span>
              <span className="flex-1">{renderInline(item)}</span>
            </li>
          ))}
        </ol>
      )

    case 'code':
      return <CodeBlock code={block.text ?? ''} language={block.language} />

    case 'paragraph':
    default:
      return <p className="leading-relaxed">{renderInline(block.text ?? '')}</p>
  }
}

const CodeBlock: React.FC<{ code: string; language?: string }> = ({ code, language }) => {
  const [copied, setCopied] = useState(false)

  const handleCopy = () => {
    void navigator.clipboard.writeText(code)
    setCopied(true)
    setTimeout(() => setCopied(false), 1600)
  }

  return (
    <div className="my-2 overflow-hidden rounded-[10px] border border-white/[0.08] bg-black/60 shadow-sm">
      <div className="flex items-center justify-between border-b border-white/[0.06] bg-white/[0.03] px-3 py-1 text-[10.5px] font-medium text-white/50">
        <span className="font-mono">{language || 'text'}</span>
        <button
          type="button"
          onClick={handleCopy}
          className="flex items-center gap-1 hover:text-white transition-colors"
        >
          {copied ? (
            <>
              <Check size={11} className="text-[#34C759]" />
              <span className="text-[#34C759]">Copied</span>
            </>
          ) : (
            <>
              <Copy size={11} />
              <span>Copy</span>
            </>
          )}
        </button>
      </div>
      <pre className="p-2.5 font-mono text-[11px] leading-relaxed text-white/85 overflow-x-auto whitespace-pre [scrollbar-width:none]">
        <code>{code}</code>
      </pre>
    </div>
  )
}

/**
 * Parses inline formatting: `code`, **bold**, *italic*, [link](url)
 */
function renderInline(text: string): React.ReactNode[] {
  const elements: React.ReactNode[] = []
  // Tokenize regex matching inline code, bold, italic, links
  const regex = /(`[^`]+`|\*\*[^*]+\*\*|\*[^*]+\*|\[[^\]]+\]\([^)]+\))/g

  let lastIndex = 0
  let match: RegExpExecArray | null

  while ((match = regex.exec(text)) !== null) {
    if (match.index > lastIndex) {
      elements.push(text.slice(lastIndex, match.index))
    }

    const token = match[0]

    if (token.startsWith('`') && token.endsWith('`')) {
      // Inline code
      const code = token.slice(1, -1)
      elements.push(
        <code
          key={match.index}
          className="rounded-[4px] border border-white/[0.08] bg-white/[0.08] px-1 py-0.5 font-mono text-[11px] text-[#64D2FF]"
        >
          {code}
        </code>
      )
    } else if (token.startsWith('**') && token.endsWith('**')) {
      // Bold
      elements.push(
        <strong key={match.index} className="font-semibold text-white">
          {token.slice(2, -2)}
        </strong>
      )
    } else if (token.startsWith('*') && token.endsWith('*')) {
      // Italic
      elements.push(
        <em key={match.index} className="italic text-white/85">
          {token.slice(1, -1)}
        </em>
      )
    } else if (token.startsWith('[') && token.includes('](')) {
      // Link
      const linkMatch = token.match(/^\[([^\]]+)\]\(([^)]+)\)$/)
      if (linkMatch) {
        elements.push(
          <span key={match.index} className="text-[#0A84FF] underline underline-offset-2">
            {linkMatch[1]}
          </span>
        )
      } else {
        elements.push(token)
      }
    } else {
      elements.push(token)
    }

    lastIndex = regex.lastIndex
  }

  if (lastIndex < text.length) {
    elements.push(text.slice(lastIndex))
  }

  return elements
}

