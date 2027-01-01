# Gallery bug triage (2027-01-01)

Fast triage of bugs found by hand in the gallery on `unestable-dev` (tip `8a0d777`).
Each row gives where to look first and the likely cause. These are hypotheses from
reading code, not confirmed root causes.

Paths are relative to `crates/`. UI = `greece-ui/src/components`.

| # | Bug | Where to look | Likely cause |
|---|-----|---------------|--------------|
| 1 | ~~Scrolling a child that also scrolls moves the parent~~ FIXED (ca9138a): GPUI's built-in overflow scroll never calls stop_propagation; added `consume_wheel` on the viewport in scroll_area.rs | `UI/scroll/scroll_area.rs` ~205-255 (wheel handler) | At the inner edge it returns early without `stop_propagation`, or the parent's handler runs first. Check bubble order. |
| 2 | ~~Toggles: live value overlaps a long label~~ FIXED (54c9adf) | `UI/controls/toggle.rs`, `greece-gallery/src/demos/toggles.rs` | Label has no `min_w_0` / shrink / wrap, so the value row lands on top. Likely demo layout. |
| 3 | ~~Text Entry tab crashes: `te-live-input` has no spoken name~~ FIXED (41e4da3, 04e0cbc) | `greece-gallery/src/demos/text_entry.rs:37` `bound()` and the `debug_assert!` in `UI/controls/text_input.rs:239` | New rule asserts a spoken name; the demo never sets `.aria_label(..)`. Demo bug. |
| 4 | ~~Popup: any button panics `gpui/src/window.rs:6541:26: this method can only be called during request_layout, prepaint, or paint`~~ FIXED (cad4e92) | `UI/overlay/popup.rs` ~115-165 | A `window.*` element-state call (keyed state / bounds) runs inside a click or out-click handler. Move it to render or keep the value in an entity. |
| 5 | ~~Submenu should open on hover of its parent row~~ FIXED (c61954e) | `UI/overlay/menu/row.rs:155` `on_hover` | Hover only sets the highlight; opening is click / Right arrow. Add open-on-hover after a short delay. |
| 6 | ~~Submenu overlaps the menu; does not close when the mouse leaves it~~ FIXED (c61954e) | `UI/overlay/menu/mod.rs` (submenu placement) | Placed with a fixed absolute offset instead of the parent row bounds + menu width. No leave handler / grace area. |
| 7 | ~~Click outside a menu does not close it~~ FIXED (82962a2) | `UI/overlay/menu/mod.rs` | Popover and Popup use `on_mouse_down_out`; Menu has none. |
| 8 | ~~Scroll stops while the mouse is over a menu~~ FIXED (4b3756a) | `UI/overlay/menu/mod.rs:436` `.occlude()` | `occlude` blocks wheel too. Decide if intended for menus. |
| 9 | Same on Modal (KEPT: blocking page scroll behind a modal is intended) over the translucent scrim | `UI/overlay/modal.rs` (scrim) | Same `.occlude()`. Blocking page scroll under a modal is common; decide. |
| 10 | ~~Dropdown (extra large, long description) grows without limit after select~~ FIXED (07f2470) | `UI/overlay/dropdown.rs:362` | `.truncate()` is on the label, but the trigger has no `max_w` / `min_w_0`, so truncate never triggers. Add max width + ellipsis. |
| 11 | ~~Panel: resizable edge looks wrong~~ FIXED (fa70790) | `UI/structure/panel.rs` | Handle styling (hit width, hover line, tokens). Compare with the shell kit `Resize` module. |
| 12 | ~~PageDots: Tab does not move across dots; focus in general~~ FIXED (50e3262) | `UI/structure/page_dots.rs` | No `focus_handle` / `tab_stop` in the file, so dots are not focusable. Same class as the Dropdown/Slider tab-stop bug. |
| 13 | ~~NavBar: groups cannot be collapsed~~ FIXED (68a48fb) | `UI/structure/nav_bar.rs` | Not built; only the whole bar collapses to icons. Feature, not bug. |
| 14 | ~~ClippedText: the fade shows as a gray block~~ FIXED (91efa97) | `UI/text/clipped_text.rs` (`fade_to`, default `surface`) | Fades to `surface` while the card background is another token, so a box appears. Fade to the real parent background, or use a mask. |
| 15 | ~~Swipe does not work unless the page scroll is at its end~~ FIXED (19af7b9) | `UI/interaction/swipe.rs` | A scroll area above eats the wheel first (same event order as #1). Probably intended; document it. |
| 16 | ~~Horizontal scroll shows no scrollbar~~ FIXED (19af7b9) | `UI/scroll/scroll_area.rs` (`horizontal` flag), `UI/scroll/scrollbar.rs` | Scrollbar supports `Axis::Horizontal`, but the area may only build the vertical bar. Check where the bar is created. |

## Suggested order

- Small, good first fixes: #3, #7, #10.
- One shared cause (scroll event order): #1, #15, #16.
- Focus / tab stops: #12 (see how Dropdown and Slider were fixed in `ui/fix-tabstops`).
- Menu behaviour: #5, #6, #7, #8.

## Parked (found while fixing)

- No shared building blocks for common component parts (resize grip, floating
  shield, delayed hover timer, "flex child must shrink" label cell). Each
  component rebuilds them (e.g. Panel grip vs shell `ResizeHandleStyle`,
  Popup shield, `after()` in menu vs long_press vs ticker). Address later as
  its own refactor.

## Found while fixing (2027-01-01 afternoon)

- Dropdown fast reopen kept the old MenuState (never refocused). Fixed in
  b6ce905 by keying the menu per opening. Other menus with the same
  reopen-during-fade pattern (Popup, Tabs "More") were not checked.
