# 002 — Gate reduced motion on primary notch surfaces

- **Status**: TODO
- **Commit**: 263e8c8
- **Severity**: HIGH
- **Category**: Accessibility
- **Estimated scope**: 4 files, ~40 lines

## Problem

Several high-visibility surfaces always run positional motion (`y` / `scale`) and ignore `prefers-reduced-motion`, while sibling notch code already branches on `useReducedMotion()` (`MacControlCenter.tsx`, `NotchChassis.tsx`, `CollapsedStatus.tsx`).

```tsx
/* renderer/pages/home.tsx:1041-1047 — current */
<AnimatePresence mode="wait">
  <motion.div
    key={view}
    initial={{ opacity: 0, y: 6 }}
    animate={{ opacity: 1, y: 0 }}
    exit={{ opacity: 0, y: -6 }}
    transition={{ duration: 0.16 }}
```

```tsx
/* renderer/components/notch/ControlCenterPanel.tsx:78-81 — current pattern */
initial={{ opacity: 0, y: 8, scale: 0.96 }}
animate={{ opacity: 1, y: 0, scale: 1 }}
```

Same pattern in `NotificationCenterPanel.tsx:44-46`. `ViewSwitcher.tsx` RailButton always uses `whileTap={{ scale: 0.88 }}` with no calm branch (`ViewSwitcher.tsx:50`).

## Target

When `useReducedMotion()` is true:

- View swaps and flyouts: opacity-only, `calmTween` from `renderer/lib/motion.ts` (`{ duration: 0.15, ease: [0.23, 1, 0.32, 1] }`), no `y`/`scale`.
- Rail press: no scale; keep color/background feedback only (or `whileTap={undefined}` / `false`).

```tsx
/* target — home view shell */
const calm = useReducedMotion()
// ...
initial={calm ? { opacity: 0 } : { opacity: 0, y: 6 }}
animate={{ opacity: 1, y: calm ? undefined : 0 }}
exit={calm ? { opacity: 0 } : { opacity: 0, y: -6 }}
transition={calm ? calmTween : { duration: 0.16, ease: [0.23, 1, 0.32, 1] }}
```

## Repo conventions to follow

- Import `useReducedMotion` from `motion/react` and `calmTween` / `instant` from `renderer/lib/motion.ts`.
- Exemplar: `renderer/components/notch/MacControlCenter.tsx:218` and `NotchAnchoredPanel.tsx:30` already calm-branch panel motion.

## Steps

1. In `renderer/pages/home.tsx`, import `useReducedMotion` and `calmTween`; inside `HomePage`, `const calm = useReducedMotion()`; replace the expandedContent `motion.div` initial/animate/exit/transition as in Target.
2. In `ControlCenterPanel.tsx` and `NotificationCenterPanel.tsx`, add `const calm = useReducedMotion()` and branch enter/exit to opacity + `calmTween` (mirror `MacControlCenter`).
3. In `ViewSwitcher.tsx` `RailButton` and `AgentChatRailButton`, call `useReducedMotion()`; set `whileTap={calm ? undefined : { scale: 0.88 }}` and drop CSS `active:scale-[0.88]` / hover scale when calm (keep `transition-[transform,background-color,color]` for non-calm only, or leave color transitions).
4. Do not change layout sizes or dock tokens in this plan.

## Boundaries

- Do NOT rewrite NotchChassis shell width/height springs.
- Do NOT change MediaControls glyph morph (plan 004).
- Do NOT add dependencies.

## Verification

- **Mechanical**: `npm run typecheck`.
- **Feel check**: Toggle Windows/OS reduced motion (or DevTools Rendering → emulate `prefers-reduced-motion: reduce`). Open Home ↔ Widgets, Control Center, Notification Center: only opacity fades, no slide/scale. Spam rail buttons: no scale bounce.
- **Done when**: All four files branch on `calm` / `useReducedMotion`, and non-calm behavior is unchanged.
