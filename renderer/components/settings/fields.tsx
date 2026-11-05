import React, { useEffect, useState } from 'react'
import type { Place } from '../../hooks/useWeather'
import { halt } from './controls'

/** The Weather widget's city: type, then pick. Nothing is sent until there are two letters to look up. */
/**
 * A link field that commits when you leave it or press Enter, not on every keystroke:
 * a half-typed address must never go out to the network. Clearing it turns the widget off.
 */
export const LinkField: React.FC<{ value?: string; label: string; placeholder: string; onCommit: (value: string) => void; webcal?: boolean }> = ({ value = '', label, placeholder, onCommit, webcal }) => {
  const [draft, setDraft] = useState(value)
  useEffect(() => setDraft(value), [value])
  const trimmed = draft.trim()
  const valid = trimmed === '' || /^https:\/\//i.test(trimmed) || (webcal === true && /^webcals?:\/\//i.test(trimmed))
  const commit = () => {
    if (trimmed !== value && valid) onCommit(trimmed)
  }
  return (
    <div className="w-full">
      <input
        aria-label={label}
        aria-invalid={!valid}
        value={draft}
        spellCheck={false}
        onClick={halt}
        onKeyDown={(event) => {
          event.stopPropagation()
          if (event.key === 'Enter') commit()
        }}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={commit}
        placeholder={placeholder}
        className={`h-[28px] w-full rounded-[8px] bg-white/[0.08] px-2.5 text-[12px] text-white outline-none placeholder:text-white/45 focus:bg-white/[0.12] ${valid ? '' : 'shadow-[inset_0_0_0_1.5px_var(--color-ios-red)]'}`}
      />
      {!valid && <p className="mt-1 px-1 text-[11px] text-ios-red">The link has to start with https://</p>}
    </div>
  )
}

export const CitySearch: React.FC<{ place?: Place | null; onPick: (place: Place) => void }> = ({ place, onPick }) => {
  const [query, setQuery] = useState('')
  const [results, setResults] = useState<Place[]>([])
  React.useEffect(() => {
    const text = query.trim()
    if (text.length < 2) {
      setResults([])
      return
    }
    let cancelled = false
    const timer = setTimeout(() => {
      void window.bridge?.invoke<Place[]>('weather:search', text).then((found) => !cancelled && setResults(found ?? []))
    }, 350)
    return () => {
      cancelled = true
      clearTimeout(timer)
    }
  }, [query])
  return (
    <>
      <input
        aria-label="Search for a city"
        value={query}
        maxLength={80}
        onClick={halt}
        onChange={(event) => setQuery(event.target.value)}
        placeholder={place?.name ?? 'Search for a city'}
        className="h-[26px] w-full rounded-[8px] bg-white/[0.08] px-2.5 text-[12px] text-white outline-none placeholder:text-white/50 focus:bg-white/[0.12]"
      />
      {results.length > 0 && (
        <div className="mt-1 flex flex-col">
          {results.map((result) => (
            <button
              key={`${result.lat},${result.lon}`}
              type="button"
              onClick={(event) => {
                halt(event)
                onPick(result)
                setQuery('')
              }}
              className="truncate rounded-[7px] px-2.5 py-1.5 text-left text-[12px] text-white/85 transition-colors hover:bg-white/[0.1]"
            >
              {result.name}
            </button>
          ))}
        </div>
      )}
    </>
  )
}
