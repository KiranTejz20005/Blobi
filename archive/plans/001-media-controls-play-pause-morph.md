# 001 — Morphing Play/Pause State Transition in MediaControls

- **Status**: COMPLETED
- **Commit**: 3f72eb5
- **Severity**: MEDIUM
- **Category**: State indication / Missed opportunities
- **Estimated scope**: 1 file (`renderer/components/notch/MediaControls.tsx`), ~20 lines modified

## Problem

In [MediaControls.tsx](file:///c:/Users/kooth/Downloads/my-projects/NotchForYou/renderer/components/notch/MediaControls.tsx), the primary media playback disc abruptly teleports between the `Play` and `Pause` SVG icons using a raw JSX ternary. The rest of the notch shell and widget cards expand with fluid spring physics, making this instantaneous boolean glyph swap feel unpolished and jarring in the app's central surface.

```tsx
/* renderer/components/notch/MediaControls.tsx:55-57 — current */
    <ControlButton label={isPlaying ? 'Pause' : 'Play'} solid onClick={onPlayPause}>
      {isPlaying ? <Pause size={19} {...glyph} /> : <Play size={19} {...glyph} />}
    </ControlButton>
```

## Target

The glyph transition should feel like Apple's Dynamic Island media controls: the exiting glyph scales down and dissolves while the entering glyph springs in from `scale: 0.72` to `1`, retaining direct physical continuity. The animation must be interruptible (`mode="popLayout"`), using the repository's native `pop` spring token (`stiffness: 520, damping: 22`).

```tsx
/* target */
    <ControlButton label={isPlaying ? 'Pause' : 'Play'} solid onClick={onPlayPause}>
      <AnimatePresence mode="popLayout" initial={false}>
        <motion.span
          key={isPlaying ? 'pause' : 'play'}
          initial={{ opacity: 0, scale: 0.72 }}
          animate={{ opacity: 1, scale: 1 }}
          exit={{ opacity: 0, scale: 0.72 }}
          transition={pop}
          className="grid place-items-center"
        >
          {isPlaying ? (
            <Pause size={19} {...glyph} />
          ) : (
            <Play size={19} {...glyph} className="translate-x-[1px]" />
          )}
        </motion.span>
      </AnimatePresence>
    </ControlButton>
```

## Repo conventions to follow

- Motion spring tokens are centralized in [renderer/lib/motion.ts](file:///c:/Users/kooth/Downloads/my-projects/NotchForYou/renderer/lib/motion.ts). Small glyph arrivals use the `pop` token:
  ```ts
  export const pop = { type: 'spring' as const, stiffness: 520, damping: 22 }
  ```
- Motion components import from `'motion/react'`.
- Optical alignment: The Lucide `Play` triangle has its center of visual weight shifted left, so an optical nudge of `translate-x-[1px]` keeps it visually centered inside the circular white disc.
- Exemplar: [GlanceTiles.tsx:337](file:///c:/Users/kooth/Downloads/my-projects/NotchForYou/renderer/components/widgets/GlanceTiles.tsx#L337) uses `<AnimatePresence>` with spring transitions for task checkmark state indications.

## Steps

1. In [renderer/components/notch/MediaControls.tsx](file:///c:/Users/kooth/Downloads/my-projects/NotchForYou/renderer/components/notch/MediaControls.tsx#L2):
   Update the Motion import to include `AnimatePresence`:
   ```tsx
   import { AnimatePresence, motion } from 'motion/react'
   ```
2. In [renderer/components/notch/MediaControls.tsx](file:///c:/Users/kooth/Downloads/my-projects/NotchForYou/renderer/components/notch/MediaControls.tsx#L4):
   Import the `pop` spring token from motion library:
   ```tsx
   import { pop } from '../../lib/motion'
   ```
3. In [renderer/components/notch/MediaControls.tsx](file:///c:/Users/kooth/Downloads/my-projects/NotchForYou/renderer/components/notch/MediaControls.tsx#L55-L57):
   Replace the raw ternary inside the solid `ControlButton` with `<AnimatePresence mode="popLayout" initial={false}>` and `<motion.span>` wrapper as specified in the Target section.

## Boundaries

- Do NOT touch `ControlButtonProps` or the outer `ControlButton` implementation.
- Do NOT touch `SkipBack` or `SkipForward` buttons.
- Do NOT add new dependencies.
- Do NOT alter any SMTC or playback hook logic in `useNowPlaying`.
- If the file has drifted from commit `3f72eb5`, stop and report before applying.

## Verification

- **Mechanical**:
  - Run `npx tsc --noEmit` from the project root and confirm zero TypeScript errors.
- **Feel check**:
  - Open the notch while audio is playing (or simulated).
  - Rapidly click the Play/Pause button: confirm the animation retargets seamlessly mid-flight without snapping or layout jank.
  - In DevTools, slow animations to 10% (Rendering -> Animations):
    - Confirm the exiting icon cleanly dissolves and scales down.
    - Confirm the entering icon smoothly blooms outward into place.
    - Confirm neither icon overflows or distorts the 40px circular disc.
  - Toggle `prefers-reduced-motion`: verify the transition remains a smooth, comfortable fade.
- **Done when**: Toggling playback causes the Play and Pause icons to morph via the spring curve rather than abruptly jumping.
