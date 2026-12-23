# 006 — Move live meters off layout (`height`) onto `scaleY`

- **Status**: TODO
- **Commit**: 263e8c8
- **Severity**: MEDIUM
- **Category**: Performance
- **Estimated scope**: 2–3 files

## Problem

Live audio and screen-time bars animate `height`, forcing layout on a hot path while the capsule/widget is visible.

```tsx
/* renderer/components/notch/FlowCapsule.tsx:92-93 — pattern */
animate={{ height: `${height}px` }}
transition={{ duration: 0.07, ease: 'linear' }}
```

```tsx
/* renderer/components/widgets/SystemWidgets.tsx:216-221 — pattern */
initial={{ height: 2 }}
animate={{ height: `${Math.max(3, (day.ms / max) * 100)}%` }}
```

(Confirm exact FlowCapsule lines at edit time.)

NotchChassis shell `width`/`height` morph is **out of scope** — it is the product’s Dynamic Island metaphor and is documented in `renderer/lib/motion.ts` (`notch` / `notchMomentum`). Do not “fix” the shell morph in this plan.

## Target

Fixed outer height; animate `transform: scaleY(...)` with `origin-bottom` (or `origin-left` for horizontal meters already using `scaleX` — keep those).

```tsx
/* target — vertical meter */
<div className="h-full w-full flex items-end">
  <motion.div
    className="w-full origin-bottom rounded-[4px]"
    style={{ height: '100%', background: '...' }}
    initial={false}
    animate={{ transform: `scaleY(${Math.max(0.03, day.ms / max)})` }}
    transition={glide}
  />
</div>
```

For FlowCapsule bars: parent sets max height in px; child `scaleY` from 0–1 with `transform-origin: bottom center`. Duration stays ~70ms linear for audio responsiveness, or use `glide` for screen-time.

## Repo conventions to follow

- Horizontal meters already use `scaleX` (`SystemWidgets.tsx` app bars, `ReferenceWidgets` progress) — copy that pattern for vertical.
- Prefer `transform` string over Motion `scaleY` shorthand when on a busy path (AUDIT.md performance note).

## Steps

1. `FlowCapsule.tsx`: refactor meter bars to fixed height + `scaleY`.
2. `SystemWidgets.tsx` ScreenWeekWidget day bars: same.
3. Grep `animate={{ height` under `renderer/components` and fix any other live meters (not NotchChassis shell).

## Boundaries

- Do NOT change `NotchChassis.tsx` widthMV/heightMV/radiusMV/barMV.
- Do NOT change packing math in WidgetsView.

## Verification

- **Mechanical**: `npm run typecheck`.
- **Feel check**: Start Flow dictation — bars pump without stuttering the capsule chrome. Open Screen time widget — week bars grow via scale, layout of labels stable. Performance: no constant layout thrash in DevTools Performance while meter runs.
- **Done when**: No live meter uses animated `height` outside NotchChassis.
