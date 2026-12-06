# 003 — Replace `transition-all` and `scale(0)` entrances

- **Status**: TODO
- **Commit**: 263e8c8
- **Severity**: HIGH
- **Category**: Performance / Physicality
- **Estimated scope**: ~8 files, property-list edits only

## Problem

`transition-all` animates unintended layout/paint properties. `scale: 0` entrances read as appearing from nowhere. Both violate the motion bar and cause jank on busy surfaces (companion, toggles, satellite).

Confirmed sites:

```tsx
/* renderer/components/widgets/ReferenceWidgets.tsx:236 — current */
<motion.span initial={{ scale: 0 }} animate={{ scale: 1 }} ...>
```

```tsx
/* renderer/components/widgets/ReferenceWidgets.tsx:313 — current */
className={`... transition-all duration-150 ${...}`}
```

```tsx
/* renderer/components/settings/controls.tsx:24 — current */
className={`... transition-all duration-200 ...`}
```

```tsx
/* renderer/components/notch/Satellite.tsx:155,318-320 — current */
initial={{ scale: 0 }}
initial={{ scale: 0, opacity: 0 }} / exit={{ scale: 0, opacity: 0 }}
```

Also heavy `transition-all` usage in `renderer/pages/desktop-companion.tsx` (many controls) and `renderer/pages/settings.tsx:123,133`.

## Target

- Never `transition-all`. List only changing properties, e.g. `transition-[background-color,border-color,color,box-shadow,transform] duration-150 ease-out`.
- Never enter/exit from `scale: 0`. Floor at `0.9`–`0.95` with opacity:

```tsx
/* target */
initial={{ opacity: 0, scale: 0.92 }}
animate={{ opacity: 1, scale: 1 }}
exit={{ opacity: 0, scale: 0.92 }}
```

Strong ease-out when using CSS durations: `cubic-bezier(0.23, 1, 0.32, 1)` (already `easeOut` in `renderer/lib/motion.ts`).

## Repo conventions to follow

- Prefer tokens from `renderer/lib/motion.ts` (`pop`, `glyphSwap`, `press`) for Motion springs.
- Exemplar scoped transition: `ViewSwitcher.tsx:56` already uses `transition-[transform,background-color,color]`.

## Steps

1. `ReferenceWidgets.tsx`: change Tasks empty-state check from `scale: 0` → `opacity: 0, scale: 0.92`; change toggle `transition-all` → `transition-[background-color,border-color,box-shadow,color,transform]`.
2. `controls.tsx` Switch: replace `transition-all` with `transition-[background-color,box-shadow] duration-200 ease-out`. Leave thumb animation for plan 005 if needed; do not introduce new springs here beyond property lists.
3. `Satellite.tsx`: success check and agent count badge — floor scale at `0.9` with opacity on enter/exit.
4. `settings.tsx` Export/Import chips: replace `transition-all` with explicit color/border/transform properties.
5. `desktop-companion.tsx`: replace every `transition-all` with the same explicit property list (search-replace carefully; keep hover color classes).

## Boundaries

- Do NOT change notch shell morph or layout packing.
- Do NOT delete MediaControls AnimatePresence (plan 004).
- Do NOT add new CSS frameworks.

## Verification

- **Mechanical**: `rg "transition-all" renderer` should return zero (or only comments). `rg "scale:\\s*0" renderer` should return zero for Motion initial/exit (allow math like `Math.max(0,`).
- **Feel check**: Toggle Wi-Fi style buttons, open Settings switches, finish a timer/agent success glyph — elements ease in from ~92% scale, no pop-from-void. Spamming toggles does not animate width/padding.
- **Done when**: No `transition-all` and no UI `scale: 0` entrances remain in the listed files.
