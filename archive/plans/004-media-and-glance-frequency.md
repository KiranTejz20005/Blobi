# 004 — Tone down high-frequency media / glance motion

- **Status**: TODO
- **Commit**: 263e8c8
- **Severity**: HIGH
- **Category**: Purpose & frequency
- **Estimated scope**: 2 files

## Problem

Plan 001 added a play/pause glyph morph. That is fine as occasional delight, but play/pause is hit tens of times per day. Combined with `whileTap` scale and no reduced-motion branch, the transport disc feels busy. Glance art also scales on every `isPlaying` flip.

```tsx
/* renderer/components/notch/MediaControls.tsx:25,54-60 — current */
whileTap={{ scale: 0.9 }}
...
<motion.span
  key={isPlaying ? 'pause' : 'play'}
  initial={{ opacity: 0, scale: 0.88 }}
  animate={{ opacity: 1, scale: 1 }}
  exit={{ opacity: 0, scale: 0.88 }}
  transition={glyphSwap}
```

```tsx
/* renderer/components/widgets/GlanceTiles.tsx — art reacts to isPlaying */
animate={{ scale: media.isPlaying ? 1 : 0.94, opacity: media.isPlaying ? 1 : 0.7 }}
```

(Confirm exact GlanceTiles line numbers at edit time; stamp commit is `263e8c8`.)

## Target

- **Reduced motion / calm**: instant icon swap (`key` change without AnimatePresence motion, or `transition={instant}`), no `whileTap` scale.
- **Default**: keep a light opacity crossfade only (no scale), duration ≤160ms, ease `[0.23, 1, 0.32, 1]`. Prefer deleting scale on the glyph.
- **Glance art**: static scale `1`; optionally opacity `0.7` when paused without animating scale. No continuous retarget on every pause.

```tsx
/* target — MediaControls glyph */
const calm = useReducedMotion()
// ...
{calm ? (
  isPlaying ? <Pause .../> : <Play .../>
) : (
  <AnimatePresence mode="popLayout" initial={false}>
    <motion.span
      key={isPlaying ? 'pause' : 'play'}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.12, ease: [0.23, 1, 0.32, 1] }}
      className="grid place-items-center"
    >
      ...
    </motion.span>
  </AnimatePresence>
)}
```

Press feedback: `whileTap={calm ? undefined : { scale: 0.97 }}` (0.97, not 0.9 — press token subtlety).

## Repo conventions to follow

- `instant`, `glyphSwap`, `press`, `easeOut` live in `renderer/lib/motion.ts`.
- Exemplar calm branch: `CollapsedStatus.tsx` barSlot / activity rings.

## Steps

1. Edit `MediaControls.tsx` as in Target.
2. Edit `GlanceTiles.tsx` media art: remove scale animation tied to `isPlaying`; keep optional static opacity or a single opacity transition ≤150ms.
3. Do not revert plan 001’s structure entirely under non-calm — only drop scale and shorten.

## Boundaries

- Do NOT touch NotchChassis or ViewSwitcher (plan 002).
- Do NOT change SMTC IPC.

## Verification

- **Mechanical**: `npm run typecheck`.
- **Feel check**: Mash play/pause 10× quickly — no scale morph fighting itself; calm OS setting → instant glyph. Pause track on glance: art does not pulse/scale.
- **Done when**: Glyph motion is opacity-only (or instant when calm); glance art no longer scales on transport state.
