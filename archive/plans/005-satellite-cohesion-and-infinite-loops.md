# 005 — Satellite cohesion: bounce, scale(0), infinite rings

- **Status**: TODO
- **Commit**: 263e8c8
- **Severity**: MEDIUM
- **Category**: Cohesion / Interruptibility / Accessibility
- **Estimated scope**: 1–3 files (`Satellite.tsx`, optionally `CompanionTile.tsx`, `CollapsedStatus.tsx` Spinner)

## Problem

The product motion language in `renderer/lib/motion.ts` is critically damped / low-bounce (`notch`, `pop`, `glyphSwap` with `bounce: 0`). Satellite agent UI uses visible bounce and infinite loops that keep running on the collapsed chrome — a jank and vestibular risk.

```tsx
/* renderer/components/notch/Satellite.tsx:284 — current */
transition={{ type: 'spring', bounce: 0.45, duration: 0.5, delay: 0.08 }}
```

```tsx
/* renderer/components/notch/Satellite.tsx:303-309 — current */
animate={{ scale: 1.7, opacity: 0 }}
transition={{ duration: 1.5, repeat: Infinity, ease: 'easeOut' }}
```

```tsx
/* renderer/components/notch/CollapsedStatus.tsx:731-732 — Spinner always rotates */
animate={{ rotate: 360 }}
transition={{ duration: 0.9, repeat: Infinity, ease: 'linear' }}
```

`Satellite.tsx` already has `calm` in places (`~96`) but the asking ring and some loaders do not use it.

## Target

- Agent done check: `transition={pop}` or `glyphSwap` (no `bounce: 0.45`).
- Count badge: enter/exit `scale: 0.9` + opacity (after plan 003 floor).
- Asking ring: if `calm`, static halo (`opacity: 0.35`, no repeat); else keep pulse but prefer finite or slower opacity-only.
- Spinner: accept `calm` prop — when calm, render static partial arc (no rotate).

```tsx
/* target — asking ring */
{needs && (
  <motion.span
    className="absolute inset-0 rounded-full"
    style={{ boxShadow: `inset 0 0 0 1.5px ${ASKING}` }}
    animate={calm ? { scale: 1.15, opacity: 0.35 } : { scale: 1.7, opacity: 0 }}
    transition={calm ? { duration: 0 } : { duration: 1.5, repeat: Infinity, ease: 'easeOut' }}
  />
)}
```

## Repo conventions to follow

- Springs: import `pop` / `glyphSwap` from `renderer/lib/motion.ts`.
- Exemplar reduced-motion rings: `CollapsedStatus.tsx:757-768` (REC halo already calm-branches).

## Steps

1. In `Satellite.tsx`, replace bounce `0.45` spring with `pop` or `glyphSwap`.
2. Gate infinite asking pulse with existing `calm`.
3. Pass `calm` into `Spinner` in `CollapsedStatus.tsx` (or inline static SVG when calm).
4. Optional same-pass: `CompanionTile.tsx` colon blink — static opacity `1` when calm.

## Boundaries

- Do NOT redesign agent satellite layout or colors.
- Do NOT remove asking affordance entirely — keep a still tint when calm.

## Verification

- **Mechanical**: `npm run typecheck`.
- **Feel check**: Trigger agent “asking” with reduced motion on — no expanding ring. Complete agent — checkmark settles without rubber bounce. Slow-mo Animations panel: no infinite rotate on spinner when calm.
- **Done when**: No `bounce: 0.45` in Satellite; infinite loops honor `calm`.
