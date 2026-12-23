# Porting a React component to `blobi-views`

The native UI must be the Electron app's UI, pixel for pixel: same layout, colours, type, wording,
motion. Port what the component does; do not redesign, tidy its look, or fix its design. A bug in
behaviour may be fixed when the audit lists it (`audit-*.md`); say so in your report.

## Working copy

```bash
. "<scratchpad>/tools/w.sh" NAME   # your own copy of blobi-ui, blobi-views and parity; you are now in it
b check -p blobi-views; errs       # compile
par --tell widget-calendar         # draw and compare; `par widget-calendar-L` for one
b test -p blobi-views --lib; errs
pull                               # what others published, merged into yours
publish                            # pull, build, test, and copy your changes to the real tree
```

Each shell call starts afresh, so begin every command with the `. w.sh NAME` line. Edit files in your
copy (`<scratchpad>/ws/NAME/crates/…`), never in the real tree. Publish each time a component is good,
not once at the end. The original is in the real tree under `renderer/`.

## The pattern

Read `crates/blobi-views/src/views/widgets/clock.rs` beside `ClockWidget` in
`renderer/components/widgets/DeviceWidgets.tsx:88`. In short:

| React | Here |
| --- | --- |
| `<div className="…">` | `div("…")`, the class string copied verbatim |
| `style={{ width: 5 }}` | `.css("width:5px")`, any CSS declarations |
| `cn('a', on && 'b')` | `div("a").class_if(on, "b")` |
| `{ok && <X/>}` | `.child(ok.then(\|\| x()))` |
| `{list.map(...)}` with `key` | `.children(list.iter().map(\|i\| … .key(&i.id)))` |
| `{text}{number}` | one `.child(format!(…))` per run of text |
| `<Icon size={14} strokeWidth={2}/>` (lucide) | `icon("Icon", 14.0)`, `icon_stroke("Icon", 14.0, 2.0)` |
| `<svg viewBox>` | `svg(class).view(0.,0.,w,h).size(w,h)`, `shape::path().attr("d", …)`; names in kebab case |
| `useState` | `cx.state(\|\| …)` → `State`: `.get() .set() .put() .update() .quiet() .with()` |
| `useRef` | `cx.state` with `.quiet(…)` (does not rebuild) |
| `useEffect(f, deps)` | `cx.effect(deps, move \|\| …)`; return a closure to clean up |
| `useMemo` | `cx.memo(deps, \|deps\| …)` |
| `setInterval` | `cx.interval(deps, secs, f)`; `setTimeout` is `cx.app().after(secs, f)` |
| `useNow` / a clock | `cx.now(Every::Second)` or `Every::Minute` |
| context | `cx.give(value)` and `cx.given::<T>()` |
| `<AnimatePresence mode="wait">` | `presence(Leave::…)`, keyed children |
| `motion.div initial/animate/exit/transition` | `.initial(pose()…) .animate(…) .exit(…) .transition(spring(…)/tween(…))` |
| `whileTap`, `whileHover`, `layout`, `layoutId` | `.while_tap .while_hover .layout() .shared(id)` |
| `useMotionValue`/`useSpring` | `cx.motion(v)`, `app.glide(&mv, to, &trans)`, `.bind(Prop::X, &mv)`, `cx.follow(&mv)` |
| `<canvas>` | `canvas(class, live, \|c, rect, secs\| …)`; `live` only while it truly moves |
| `<input>`, `<textarea>` | `input(value, class).placeholder().on_change()`, `textarea(value, rows, class)` |
| `aria-label`, `title`, `disabled` | `.label() .title() .disabled()` |
| `window.bridge.invoke(ch, …)` | `cx.app().invoke(ch, vec![…])`, or `.ask(ch, args, \|answer\| …)` |
| `window.bridge.on(ch)` | `data::on_event::<T>(cx, ch, f)` |

Shared pieces are in `src/kit` (tile, parts, ring, orb, motion presets, time and number formatting,
`picture` for data URLs, calculator, sun) and hooks in `src/data` (one module per topic; same names as
the React hooks in snake case). Look there before writing anything. `docs/rust-rewrite/audit-*.md`
describes every component and its known faults, and `notes-for-the-ui.md` the channels.

## Rules that bite

- **State is found by its line in the source and its scope.** Every component starts with
  `let cx = &cx.scope("Name");`, a list item's with `cx.scope(format!("row {id}"))`, and a hook under
  an `if` with its own `cx.scope("…")`. Never call one hook in a loop without a scope for each turn.
- Classes exist only when the compiled stylesheet has them. The parity tool prints the missing ones;
  a typo or an unsupported one shows there. Use `.css()` for what a class cannot say.
- CSS the toolkit lacks: `backdrop-filter`, `mix-blend-mode`, `filter: contrast()`, `clip-path` on
  boxes. If you need one of these, or find a fault in `blobi-ui`, fix it there with a small general
  change and a test, publish it by itself at once, and mention it in your report. Read the code
  around it first, and re-run `par widget-clock widget-worldclock` as well as your own: text and
  layout there are known to be right.
- Whitespace: JSX drops line breaks between elements; `{' '}` is a real space.
- Numbers and dates: `kit::js` for `toFixed`, `Math.round`, `String(n)`; `kit::time::say` for
  `toLocale…`. Never `format!("{:.1}")` where the original has `toFixed`.
- Nothing may keep a timer, a frame loop or a poll going when it is not on screen, and nothing may
  run faster than what it shows changes. Idle CPU near zero is a goal of the rewrite. Where the
  original animates for ever, do the same only while it is visible, and stop when `cx.calm()`.
- No mocked data, no `todo!()`, no `unwrap()` on anything that comes from outside.
- No new dependencies without a strong reason. `unsafe` needs a `// SAFETY:` line.
- Comments say why, in plain words, briefly. Tests for logic (sums, labels, sorting), not for looks.
- Name things for what they are. Match the style of `clock.rs`: long lines are fine, no banner
  comments beyond what is there.

## When is it done

`par` says `good` for every picture: text within half a pixel, under 0.5 % of pixels off by more than
32, mean under 1. Look at the pictures too (`out/NAME.png`: ours, the original, the difference), with
`--zoom x,y,w,h` where something is off. A picture that cannot be good (a random or moving part) gets
an explanation in the report.

Components without a picture of their own are compared with their place in a whole-window picture: add
a row to `examples/parts/mod.rs`. Where no picture shows the state you need, add a scenario to
`parity/scenarios.mjs` **in the real tree** and photograph the original:
`node blobi-rs/parity/capture.mjs NAME && node blobi-rs/parity/export.mjs` (headless Chrome; runs by
itself). Sample data is in `parity/fixtures.mjs`; add to it rather than changing what is there,
because all the pictures are made from it.

Behaviour that a picture cannot show (clicks, keys, drags, timers, what is sent to the app) is tested
with a `Page` and a fake `Bridge` where it carries logic worth guarding; see the tests in
`crates/blobi-ui/src/ui/page.rs`.

## Safety

Never start the Electron app, the Tauri app or `blobi-shell` outside its sandbox: they would write to
the user's `%APPDATA%\Blobi`, `~/.claude` and the registry. Do not touch the mouse, other programs,
or git. Do not commit.
