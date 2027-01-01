# Greece framework gaps

Known gaps found while building and fixing the design system (2026-12-31 to
2027-01-01, branch `unestable-dev`). Each entry: what is missing, where it
shows today, and a direction. Not a plan yet; pick items into a plan first.

Paths are relative to `crates/`. UI = `greece-ui/src`.

## 1. No shared building blocks layer

Components rebuild the same parts, so the same bug appears in several places
(the `min_w_0` bug hit the shell, Toggle and Dropdown).

| Block | Rebuilt in | Direction |
|-------|-----------|-----------|
| Shrinkable text cell (`flex_1` + `min_w_0` + truncate) | controls/toggle.rs, overlay/dropdown.rs, shell kit middle row | one helper for "a label that may be cut" |
| Outside click / click shield | overlay/popup.rs (shield), overlay/popover.rs, overlay/menu (close_on_outside_click), interaction/long_press.rs | one dismiss layer used by every floating surface |
| Delayed timer with cancel (generation counter) | overlay/menu (`after`, hover_gen), interaction/long_press.rs, feedback/ticker.rs | one timer helper in motion or a util module |
| Resize grip | structure/panel.rs, greece-core shell/resizer.rs (share `surface::ResizeHandleStyle` only) | one grip element, not just one style |
| Roving focus / single tab stop | structure/page_dots.rs, controls/radio.rs, structure/tabs.rs, overlay/dropdown.rs, controls/slider | one roving-focus helper (arrows, Home/End, tab stop) |
| Key-to-intent tables | scroll (ScrollKey), list, radio, menu, tabs, slider, text input | one shared key intent enum |

Direction: a `UI/blocks/` layer between foundations and components. Components
use blocks; blocks use foundations only.

## 2. State conventions are not written down

- Controlled (caller owns the value, `on_change`) vs keyed state
  (`window.use_keyed_state((id, ..))`) is decided per component. Example:
  Dropdown open/closed is keyed, NavBar folded groups are controlled.
  Direction: a rule, e.g. "the value is controlled, transient UI is keyed".
- No shared disclosure state (open/closed + delays + focus return). Menu,
  Popup, Dropdown, Popover and NavBar groups each implement it.
- No reset story for keyed state: it lives as long as the id is reused. The
  Dropdown fast-reopen bug (b6ce905) came from stale MenuState. Popup and the
  Tabs "More" menu may have the same reopen-during-fade bug (not checked).
- `use_keyed_state` panics inside event handlers (only valid in
  layout/prepaint/paint). Nothing prevents the mistake; gallery overlays hit
  it (cad4e92). Direction: document it, or a helper that returns the entity in
  render for handlers to capture.

## 3. Store

- `Store::deps()` exists but `#[derive(Store)]` has no attribute for it (only
  `init` and `on_session_end` are parsed, greece-macros/src/store.rs). A store
  that needs another one must hand-write the trait impl.
- No persistence: stores live in memory for one session.
- No typed events: readers observe the whole store or poll it.

## 4. Accessibility and i18n

- A `Field` labels its group, not its control. `Field::labelled` +
  `FieldControl` (04e0cbc) fixes TextInput and OtpInput only; other controls
  inside a Field still need their own name.
- RTL is not handled in the new NavBar foldable groups (chevron direction,
  arrow keys). Other components were not audited for RTL.
- `debug_assert!` on missing spoken names crashes demos in debug builds; good
  for catching bugs, but every demo input must be named.

## 5. Overlays

- Popup, Dropdown, Popover and LongPress each decide occlude / outside click
  / close-on-leave separately (flags added: `Menu::occlude`,
  `close_on_outside_click`, `close_on_leave`). See section 1 (dismiss layer).
- Right-click outside an open Popup only closes it; it does not reopen at the
  new point.

## 6. Housekeeping

- 67 clippy warnings on the workspace (final check, 2026-12-31).
- `resize_handle_hover` theme token is unused since fa70790.
- Gallery `Entry::planned()` is dead code (catalog.rs).
- Build tooling lives in /tmp scripts (`greece-cargo`, `greece-land.sh`,
  `greece-enqueue.sh`, `greece-lander.sh`, `greece-status`); not in the repo
  and lost on reboot. Direction: move to `scripts/` if kept.
