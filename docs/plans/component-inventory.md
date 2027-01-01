# greece-ui component inventory (input for the "blocks" design)

Status: research, read-only. Branch `unestable-dev`, worktree `wt-integ`, 2027-01-01.
Scope: every public component in `crates/greece-ui/src/components/**` and `surface/`, plus the helpers they share (`interactive.rs`, `components/style.rs`, `motion/*`).
Cites are `path:line`, relative to `crates/greece-ui/src/`. Per-component detail (the 8 categories, with cites) is in the Appendix. Line numbers came from seven parallel read passes; four were spot-checked (`is_menu_key`, TextInput/OTP keyed focus, Tabs `step`). One known wrong cite: the overlay appendix says `menu/nav.rs:13` for `step`; the real line is `components/overlay/menu/nav.rs:13`.
Not checked: running code, gallery demos, `greece-core`, tests, `.ftl` files.

## 0. Summary (read this first)

1. The hypothesis is **mostly right on blocks, wrong on levels.** The evidence supports a set of behavior and visual blocks. It does not support `Editable` and `Ranged` as levels (2 users each), and it splits `Toggleable` in two (toggled vs selected).
2. `Control` already exists, as a function and a macro: `interactive()` + `Interaction` + `props!` (`interactive.rs:13-119`). 24 files call `interactive()`; only 8 use `props!`. The job is to finish it, not invent it.
3. There is **no single Frame**. The code uses three disjoint surface recipes (surface card, control tint, popover surface) plus a row-tint pair. That is a `Layer` choice (plan 7.3), which exists only as tokens and `Glass` methods, not as a type.
4. Motion is not shared. Of about 75 components, 4 use a motion helper (Switch, Scrollbar, Popover, Card). `HoverFade`, `Cascade`, `Flight`, `Exit`, `motion::Smooth` have **zero** component users. `metrics.motion.hover_ms` (120) is read by no component.
5. The largest duplication is behavior, not looks: next/prev with skip-disabled written 4 times, key-to-intent tables 8+ times, outside-click/escape 5 times, delayed-timer-with-cancel 3 times, bounds-capture `canvas` 5-6 times, focus-visible ring 11+ times with two different tokens.

## 1. Matrix

Legend. Layer: `S` surface, `C` control tint, `Q` control_quiet (ground), `P` popover_surface, `R` row_hover/row_active tint, `-` none. Own: `ctl` controlled, `key` use_keyed_state, `ent` entity/handle. Focus ring: `fr` = `focus_ring` token, `bf` = `border_focused` token. Motion: `spr` Springs, `pres` Presence, `ps` PressScale, `-` none (state change is instant).

### 1.1 Controls

| Component | Visual | Parts | States | Behavior | Motion | Variants | Own | Raw gpui |
|---|---|---|---|---|---|---|---|---|
| Button | C per variant, radius_md/sm, h control_height | leading, dot, icon, label, beside, detail, aside, trailing | hover press disabled fr selected toggled expanded(aria) | click; tab stop | - | 6 variant x 3 size x 3 shape | ctl | div, Tooltip |
| IconButton | Button | icon | as Button | as Button | - | Button's | ctl | - |
| SplitButton | 2 Buttons + divider | action, divider, menu | disabled, expanded(aria) | 2 tab stops; no menu owned | - | Button's | ctl | div |
| Kbd | Q, radius_sm, hairline | key caps | - | none | - | - | - | div |
| Toggle (private) | row, radius_sm, bf | mark, label | hover press bf disabled toggled mixed | click; tab stop | - | role only | ctl | div |
| Checkbox | S box, accent on | box+glyph | as Toggle | as Toggle | - | indeterminate | ctl | - |
| Switch | track, radius_full | track, thumb | as Toggle | as Toggle | spr snappy (thumb only) | - | ctl + key `thumb` | div, rAF |
| Radio | S ring | ring, dot | as Toggle | select only | - | - | ctl | div |
| RadioGroup | none | radios | disabled, selected | roving tab stop, 4 arrows, wrap | - | horiz/vert | ctl + key `focus-{i}` | div, on_key_down |
| TextInput | S, border, radius_md, invalid=destructive | prefix, label, body, clear, suffix | hover focus(bf) disabled invalid | keys via edit model; 1 tab stop; no pointer caret | - | multiline, clearable | ctl + key `selection`, `focus` | div, on_key_down |
| OtpInput | S slots, radius_md | N slots | focus(active slot) disabled invalid | keys; 1 tab stop | - | Digits/Alnum | ctl + key `focus` | div, on_key_down |
| Form | none, gap spacing_4 | children | - | Enter=submit, Esc=dismiss | - | - | - | div, on_key_down |
| Field | none, gap spacing_1 | label, required, control, hint/error | invalid (text color) | none | - | labelled | - | div |
| Slider | track surface_active, fill progress | track, fill, handle, bubble | hover focus(fr) drag disabled | arrows/Page/Home/End, drag, a11y inc/dec; handle = tab stop | - | single | ctl + key `lane` | div, canvas, drag |
| RangeSlider | as Slider | 2 handles | as Slider | handles never cross | - | range | ctl + key `lane` | as Slider |

### 1.2 Overlay

| Component | Visual | Parts | States | Behavior | Motion | Variants | Own | Raw gpui |
|---|---|---|---|---|---|---|---|---|
| Tooltip | P, radius_sm | bubble | open (inline preview) | gpui hover + delay | delay only | - | - | div, `.tooltip` |
| Popover | P, radius_md, pad spacing_3 | trigger, surface | open, mounted | Esc, outside click, focus in, flip | pres | 6 Placements | ctl + key `popover-state` | div, canvas, anchored, deferred |
| Popovers | group | - | - | one open at a time | - | - | Rc<RefCell> | - |
| Popup | Menu | target, shield, menu | open | right click, Menu key/Shift+F10, shield | - | - | key `popup-state`, `menu` | div, canvas, anchored, deferred |
| Menu | P, radius_md, pad spacing_1 | rows, separator, heading | active checked disabled expanded | roving "active", typeahead, submenu timers, outside click, leave | timers only | flags | key `menu-state` | div, spawn |
| MenuItem row | radius_sm, row_hover active | gutter, label, shortcut, chevron | active, disabled, checked, expanded | hover->submenu, click=pick | - | check/icon/destructive/submenu | parent | div, canvas |
| Dropdown | S, border, radius_md | caption, value cell, chevron | hover press fr/bf disabled open selected | click, Up/Down open, focus return | via Popover | Field / Button look | ctl + key `select-state` | div |
| MenuButton | Dropdown Button look | same | same | same | same | - | as Dropdown | - |
| Modal | scrim + P card radius_lg | title, body, footer | opacity | Esc, scrim click, focus trap, return focus | caller Presence | S/M/L, alert | ctl | div, Occluder |
| FocusTrap | none | children | active | Tab cycle | - | - | ctl | div, on_key_down |

### 1.3 Structure

| Component | Visual | Parts | States | Behavior | Motion | Variants | Own | Raw gpui |
|---|---|---|---|---|---|---|---|---|
| Card | S, border(accent if sel), radius_md/full | media, eyebrow, title, desc, action, hover-action | hover press bf selected skeleton | click; tab stop if clickable | ps (tile only) | tile, circle | ctl + key `press` | div, mouse_down/up |
| InfoCard | S, border, radius_md, pad spacing_4 | title, facts | - | none | - | - | - | div |
| Container | none | children | - | none | - | row/col | - | div |
| OptionCard | S/surface_active, border(accent if sel), radius_md | icon, title, desc, check | hover press bf disabled selected(toggled) | select; own tab stop; no roving | - | - | ctl | div, absolute |
| NavBar | sidebar fill, R items | groups, items(icon,label) | hover press bf selected | click, Up/Down focus move | - (width jumps) | collapsed, groups | ctl | div, on_key_down |
| NavGroup heading | xs text | chevron, label | hover bf expanded | click, Up/Down | - | collapsible | ctl | div |
| PageDots | dots accent/text_disabled | dots | current, bf | roving tab stop, arrows/Home/End | - | max_visible | ctl + key `focus-{slot}` | div, on_key_down |
| SidePanel | sidebar fill | body, grip | grip bf | drag + Left/Right resize | - | side | ctl | div, drag, occlude |
| Separator | border line | line | - | none | - | orientation | - | div |
| TabBar | R tabs; Segmented (surface) / Underline | tabs, More | hover press bf selected disabled | click, Left/Right (focus_next) | - | Segmented/Underline | ctl + key `more` | div |
| Tabs | none | TabBar, panel | as TabBar | forwards | - | as TabBar | ctl | div |

### 1.4 Scroll and list

| Component | Visual | Parts | States | Behavior | Motion | Variants | Own | Raw gpui |
|---|---|---|---|---|---|---|---|---|
| ScrollArea | none, ring on focus | viewport, bars | fr | keys, wheel, no chaining | SmoothScroll (opt) | axes, mode | key `handle`, `v-state`, `h-state`, `wheel-last` | div x3, on_scroll |
| Scrollbar | scrollbar_* tokens | track, thumb | hover drag | track page, thumb drag, linger 1000 ms | spr gentle | Auto/Always/Passive | key `state` | div, drag, occlude |
| ScrollToTop | Button Secondary | button | shown | click | SmoothScroll (opt) | - | handle | - |
| SmoothScroll | - | - | animating | to/by/page | Sprung | - | Rc<RefCell> | - |
| WheelNotch | value | - | - | line->px | - | - | Copy | - |
| ScrollAnchor | none | children | - | fix offset | rAF | axis | element state | custom Element |
| Lazy | none | content/placeholder | built | near-viewport build | rAF | margin | element state | custom Element |
| VirtualList | none, ring | rows | fr | keys, 1 tab stop | - | overscan | ent | list(), on_key_down |
| Carousel | none | prev, strip, next, fades | prev/next disabled | Left/Right page | - | gap | key (handle) | div x3 |
| NavButton (private) | round, R | glyph | hover press fr disabled | click | - | - | - | div |
| EdgeFade | gradient S | strip | shown | none | - | 4 edges | - | div |

### 1.5 Feedback, text, data, interaction, surface

| Component | Visual | Parts | States | Behavior | Motion | Variants | Own | Raw gpui |
|---|---|---|---|---|---|---|---|---|
| Badge | kind tint 0.16 / Q, radius_full | icon, text | - | none | - | kind, flag | - | div |
| EmptyState | none | title, reason | - | none | - | - | - | div |
| Hint | circle, border, bf | glyph, tooltip | hover bf | tab stop | - | - | - | div |
| Notice | S, kind border, radius_md | mark, title, message | - | none | - | kind, centered | - | div |
| ToastCard | P, radius_md | mark, title, msg, action, dismiss | dismiss hover bf | click | none (stack in core) | kind | ctl | div |
| Skeleton / Initials | Q, radius_sm/full | block | - | none | ticker pulse 1400 ms | circle | key `pulse` | div |
| Spinner | 8 dots accent | ring, label | - | none | ticker 800 ms | size | key `turn` | div |
| Avatar | accent / image, radius_full | image, initials | - | none | - | Sm/Md/Lg, square | - | div, img |
| ClippedText | none + fade | text, fade, tooltip | - | tooltip if clipped | - | max_width | - | canvas |
| Icon / Image / Label | none | glyph/img/text | disabled (Label) | none | - | Sm/Md/Lg; Xs..Title | - | svg, img, div |
| Table | S border, radius_md, rows R/selection | header, rows, empty | hover selected cursor fr sorted | keys, click, sort, 1 tab stop | - | Single/Multi | ent `TableState` | list(), on_key_down |
| AppearanceSettingsPanel | none | 8 rows | disabled (opacity) | none | - | - | ctl | div |
| Draggable / DropTarget | none / accent marker | grip, child / marker | disabled / drag-over | Alt+Up/Down, drag | - | allow_into | key `drop-place` | on_drag, on_drop |
| Ghost / Grip | P / text_secondary | label / glyph | - | - | - | - | entity | div |
| Swipe | none | child | - | scroll-wheel gesture | - | - | key `swipe` | on_scroll |
| LongPress | none | child, canvas, Menu | open | 500 ms timer, slop 8, Menu key | timer | - | key `press` | canvas, spawn, anchored, deferred |
| WindowButtons | Caption / TrafficLights | 1-3 buttons | hover press bf | click, native areas | - | 2 styles | key `group` | div, group_hover |
| Tabular / Clock / DurationTotal | text, tnum | text | - | none | - | - | - | div |
| Glass / Smooth / Themed / Occluder / ResizeHandleStyle | styling traits, element, data | - | - | occlude | - | - | - | occlude |

## 2. Shared candidates (3 or more components)

"N" is the number of components found. Each row is a block candidate.

### 2.1 Visual blocks

| Candidate | What is shared | Components | N |
|---|---|---|---|
| `Layer` (surface/control/ground/popover/scrim) | fill + border + blur choice, picked by hand per component | Card, InfoCard, OptionCard, Notice, TextInput, OtpInput, Dropdown, Checkbox, Radio, TabBar segmented (`surface`); Button, Kbd, Badge, Skeleton (`control*`); Tooltip, Popover, Menu, Modal, Toast, Ghost (`popover_surface`) | 20+ |
| `Shape` (radius + border width) | `radius_sm/md/lg/full` + `border_width` | all of the above | 20+ |
| `FocusRing` | transparent border swapped on focus-visible | `focus_ring`: Button, ScrollArea, VirtualList, NavButton, Slider, Table. `border_focused`: Toggle, TextInput, Otp, Dropdown, Card, NavBar, NavGroup, OptionCard, PageDots, TabBar, Hint, Toast, WindowButtons | 19 |
| `StateStyle` (hover/pressed/disabled) | layered style | used by 7 (Button, Otp, TextInput, Toggle, Dropdown, TabBar, OptionCard); hand-written in Card, NavBar, NavGroup, PageDots, WindowButtons, Toast, Slider | 14 |
| `Size` (Sm/Md/Lg -> height, font, icon, pad) | five enums map to the same tokens | ButtonSize (`controls/button_style.rs:59-93`), AvatarSize, IconSize, LabelSize, ModalSize | 5; TextInput, Dropdown, Slider, Switch, Tabs have no size yet use `control_height_md/sm` fixed |
| `TextCell` (flex_1 + min_w_0 + truncate) | shrinkable label | Toggle label, Dropdown value cell, Menu row label, Toast message, Card title, InfoCard value, NavBar label | 7 |
| `StatusMark` / icon svg-or-img | `FeedbackKind` color + mark | Notice, Toast, Badge (own copy `feedback/badge.rs:108-119`), Icon (`text/icon.rs:170-177`), `feedback/kind.rs:78-89` | 5 |
| `RowTint` (`row_hover`/`row_active`) | row hover and press | NavBar, TabBar, Card, Table row, NavButton, Menu row | 6 |
| `FieldBox` (surface + border + invalid + disabled + focus) | text-like box | TextInput, OtpInput, Dropdown (Field look) | 3 |
| `Note` (title + message column) | layout copy | Notice, Toast (`notice.rs:99-112` = `toast.rs:160-172`) | 2 (+Modal header) |

### 2.2 Structure and identity

| Candidate | What is shared | Components | N |
|---|---|---|---|
| `Interaction` (id, a11y id, role, label, focus, disabled) | exists: `interactive()` | 24 files use it | 24 |
| same identity boilerplate by hand | `.id().accessibility_id().role().aria_label()` | SplitButton, Kbd, Badge, EmptyState, Notice, Spinner, Initials, Avatar, Icon, Image, Label, InfoCard, Separator, Panel, NavBar root, Tabular | 16 |
| `props!` builders | `disabled, aria_label, focus_handle, style` | used by 8; IconButton, MenuButton, SplitButton, Dropdown, Slider, Form, Carousel re-write them | 8 vs 7 |
| `SetPosition` (position_in_set / size_of_set) | list semantics | Toggle, OptionCard, Menu row, InfoCard, VirtualList rows | 5 |
| Child id builder | `NamedChild(Arc::new(id), "x")` | `structure/mod.rs:17` (`child_id`), `controls/button.rs:469`, `split_button.rs:166`, `toggle.rs:107`, `radio.rs:319`, `overlay/modal.rs:110`, `feedback/toast.rs:108`, `settings/rows.rs:76` | 8 |
| Callback alias `Rc<dyn Fn(.., &mut Window, &mut App)>` | type alias | `popup.rs:35`, `menu/mod.rs:48`, `popover.rs:141`, `modal.rs:114`, `focus_trap.rs:23`, `card.rs:44`, `nav_bar.rs:132`, `option_card.rs:38`, `page_dots.rs:65`, `panel.rs:84`, `tabs.rs:80`, `button.rs:44`, `split_button.rs:36` | 13 |

### 2.3 Behavior blocks

| Candidate | What is shared | Components | N |
|---|---|---|---|
| `Step` (next/prev, skip disabled, wrap or stop) | pure index math | `overlay/menu/nav.rs:13`, `structure/tabs.rs:83`, `data/selection.rs:151`, `controls/radio.rs:216-236`, `structure/page_dots.rs:47-56` | 5 |
| `KeyIntent` (arrows/Home/End/Page -> Prev/Next/First/Last/PagePrev/PageNext) | key tables | `scroll/thumb.rs:65` (ScrollKey), `slider/scale.rs:61`, `input/keys.rs:48`, `data/selection.rs` (TableKey), `menu/keys.rs`, `radio.rs key_direction`, `page_dots.rs key_target`, `panel.rs keyed_width`, `virtual_list.rs:129-145`, `carousel.rs:169` | 10 |
| `Roving` | one tab stop for a set | handle-per-item: RadioGroup, PageDots. Active-descendant: Menu, Table (cursor). `focus_next/prev`: TabBar, NavBar, NavGroup (every item is a tab stop, so not roving despite docs) | 7, three mechanisms |
| `Disclosure` (open/close + delay + focus return) | open state | Dropdown (`SelectState.open`), Popup (`at: Option<Point>`), Popover (controlled + Presence), Menu submenu, NavGroup fold, TabBar More, LongPress menu | 7, four state shapes |
| `Dismiss` (Esc, outside click, shield) | close rules | Popover `popover.rs:248-261`, Popup shield `popup.rs:200-203`, Menu `menu/mod.rs:460-471`, Modal `modal.rs:275-283`, LongPress `long_press.rs:460-482`, FocusTrap `focus_trap.rs:106-112` | 6 |
| `Floating` (deferred + anchored + snap margin) | placement | Popover `:263-270`, Popup `:208-214`, LongPress | 3 |
| `BoundsProbe` (canvas writing `Rc<Cell<Bounds>>`) | measure | Popover `:234-238`, Popup `:139-141`, Menu row `row.rs:137-147`, LongPress `:263`, Slider lane `lane.rs:236`, ClippedText | 6 |
| `Delay` (timer + generation cancel) | delay | Menu `hover_gen`, `after` (`menu/mod.rs:347-380`), LongPress `PressTracker` (`long_press.rs:60-86`), `feedback/ticker.rs:27-61` | 3 |
| `DragValue` (pointer drag maps to a value on an axis) | drag | Slider (`slider/input.rs:68`), Scrollbar thumb (`thumb.rs:49`), SidePanel grip (`panel.rs:52-64`) | 3 |
| `ScrollMath` (offset sign, page share, clamp, hidden-past-edge) | scroll arithmetic | ScrollArea, Scrollbar, SmoothScroll, ScrollToTop, Carousel, VirtualList, EdgeFade | 7 |
| `FocusClaim` (where focus goes on open) | three policies | Popover (`popover.rs:321`), Menu (`menu/mod.rs:436`), Modal (`modal.rs:220`) | 3 |
| Keyed focus handle (`use_keyed_state((id,"focus"), focus_handle)`) | own focus handle | TextInput `:330`, OtpInput `:186`, Dropdown, RadioGroup, PageDots, Slider, Table | 7 |
| Pointer press tracking (`on_mouse_down/up/up_out`) | press state | Card (`card.rs:346-357`), Scrollbar, Slider, SidePanel grip | 4 |

## 3. Proposed level tree

Rule used: a level exists only if 3 or more components sit on it **and** it owns something (a property, a part or a behavior) they share today. Blocks may be used by any level.

```
Foundations (exist)   Theme tokens, Msg, motion settings, Glass

Blocks, visual (no state, no events)
  Layer      enum Surface | Control | Ground | Popover | Scrim | Glass | Bar   -> fill, border, blur, shadow
             (turns Glass methods + plan 7.3 table into one type)
  Shape      radius + border width;   Size {Sm,Md,Lg} -> height, font, icon, pad   (promote from button_style.rs:59-93)
  FocusRing  one token, one rule      RowTint    row_hover/row_active
  TextCell   StatusMark   EdgeFade    ResizeGrip line style (surface/resize_handle.rs)

Blocks, behavior (no visuals)
  Step + KeyIntent     pure: keys -> Prev/Next/First/Last/Page, disabled skip, RTL flip
  Roving               uses Step; modes: Handles | ActiveDescendant | FocusMove
  Disclosure           open + delay + focus return + (Presence optional)
  Dismiss              Esc / outside / shield / trigger-exclusion
  Floating             deferred + anchored + BoundsProbe
  Delay                timer with generation cancel
  DragValue            pointer drag -> value on one axis
  ScrollMath           offset, page, clamp, can-scroll

Levels (struct data + trait with default methods)
  Frame                Layer + Shape + padding/gap + Size        -> every visible component
    Container: Frame   children, optional role/label             -> Card, InfoCard, Panel, Modal card, Menu box, Notice, Toast
    Control: Frame     Interaction (id, role, label, focus, disabled) + StateStyle incl. focus-visible
      Pressable: Control    click, Enter/Space, hover/pressed layer
                              -> Button, IconButton, NavButton, Toast dismiss, Tab, NavBar item, NavGroup heading,
                                 PageDots dot, WindowButtons, Dropdown trigger, sortable header
        Chosen: Pressable   one bool/tri-state `chosen`; role decides aria_toggled vs aria_selected
                              -> Checkbox, Switch, Radio, OptionCard, Tab, NavBar item, Card(selected), Button(toggled/selected)
        Row: Pressable      RowTint + SetPosition            -> NavBar item, Tab, Menu row, Table row, NavButton
      FieldBox: Control     Ground/Surface + invalid + clear + prefix/suffix -> TextInput, OtpInput, Dropdown(Field)
```

What each level owns:

| Level | Owns (property / part / behavior) |
|---|---|
| Frame | layer, radius, border, padding, gap, size, optional elevation |
| Container | child slots (header/body/footer or media/title/desc/action), optional group role |
| Control | id, role, spoken name, disabled, focus handle, tab stop, focus-visible ring, state layers |
| Pressable | `on_click` (blocked when disabled), pointer press state, Enter/Space, tooltip-as-name |
| Chosen | state value, `aria_toggled`/`aria_selected`, position-in-set, mark slot |
| Row | row tint, leading/label/trailing cells (`TextCell`), set position |
| FieldBox | invalid, prefix/suffix, label/hint hookup (`FieldControl`), disabled fill |

Composites, built from blocks and not from one level: SplitButton (2 Pressable + divider), Dropdown/MenuButton (FieldBox or Pressable + Disclosure + Floating + Menu), TabBar (Row x N + Roving + Disclosure), NavBar (Row x N + Roving + ScrollArea), Table (Row x N + Step + KeyIntent + VirtualList), Slider (DragValue + KeyIntent), Carousel (Pressable x 2 + ScrollMath), PageDots (Pressable x N + Roving).

### 3.1 Where the hypothesis is wrong

1. **`Editable` is not a level.** Only TextInput and OtpInput (2). OTP does not use the edit model (`controls/otp.rs:156-180` reimplements typing; only `clipboard_text` is shared). What they share with Dropdown is the visual box. Make it `FieldBox` (visual) and keep `input/edit.rs` + `keys.rs` as a separate model.
2. **`Ranged : Control` is not a level.** Slider and RangeSlider share one `Lane`; Scrollbar has no keys and is not a tab stop; SidePanel has keys and drag but is a splitter. Each slider handle is its own tab stop (`slider/lane.rs:74`), so a "one focus handle per Control" base breaks. The shared parts are `DragValue` + `KeyIntent`, as blocks.
3. **`Toggleable` mixes two ideas.** The code has `aria_toggled` (Checkbox, Switch, Radio, OptionCard, Button.toggled, Menu check) and `aria_selected` (Tab, NavBar item, Card, PageDots, Table row, Button.selected). OptionCard has radio semantics but looks like a card. Use one `Chosen` state; the role picks the attribute.
4. **`Control: Frame` is not a visual parent for most controls.** Button's look (`ButtonVariant` tables, `button_style.rs:137-202`) is Button-only. At least 10 Pressables (NavButton, Toast dismiss, Tab, NavBar item, NavGroup heading, PageDots, WindowButtons, Hint, sortable header, Card) hand-write hover/press/ring. Control should own behavior and state layers; the look comes from `Layer`.
5. **One `Frame` hides three recipes.** Surface card, control tint and popover surface differ in token family, not just values. Model them as `Layer`. Also TextInput uses `surface` while plan 7.3 says text fields are `ground` (`control_quiet`): code and plan disagree.
6. **`RovingFocus` is needed by fewer components than documented.** Only RadioGroup and PageDots rove; Tabs, NavBar, NavGroup and OptionCard leave every item a tab stop (`structure/tabs.rs:276-291`, `nav_bar.rs:315`). Three mechanisms exist, so the block needs modes.
7. **`ScrollChain` is not what the code needs.** ScrollArea stops wheel propagation (`scroll/scroll_area.rs:251-268`); nothing chains. The real duplication is paging and offset math (`ScrollMath`), written 5 times.
8. **`HandleLine` has one user in this crate** (SidePanel). It pairs with `greece-core` `resizer.rs` (not checked). Keep as `ResizeGrip` data in `surface/`.
9. **`Timer` is really `Delay`** (timer + cancel). Scrollbar linger is frame-clock based, not a timer; do not fold it in.
10. **Motion is not a level.** 4 of about 75 components animate. Hover and press are instant almost everywhere. Making HoverFade (at `hover_ms`) a default of `Pressable` is new behavior, not an extraction.
11. **Rust trait mechanics.** Components are `RenderOnce` structs with consuming builders. A trait `FrameProps { fn frame(&mut self) -> &mut Frame; fn padding(mut self, ..) -> Self where Self: Sized }` works, but each component must still expose the accessor, which `props!` already generates. A trait alone removes no boilerplate without a macro or derive; plan for one.

## 4. Duplications (same logic 2+ times)

Paths relative to `crates/greece-ui/src/components/` unless noted.

| # | Logic | Locations |
|---|---|---|
| 1 | `is_menu_key` (identical body) | `interaction/long_press.rs:307-309`, `overlay/popup.rs:111-113` |
| 2 | Menu overlay assembly (anchored + deferred + Menu + close) | `long_press.rs:441-483`, `popup.rs:172-198`, `overlay/dropdown.rs:246-256` |
| 3 | Keyed focus handle + `is_focused && !disabled` | `controls/text_input.rs:330-335`, `controls/otp.rs:186-192` (identical) |
| 4 | `invalid ? destructive : border` + surface/radius/disabled recipe | `text_input.rs:258-280`, `otp.rs:133-151` |
| 5 | `FieldControl::named_by_field` body | `text_input.rs:499-505`, `otp.rs:275-281` |
| 6 | Next/prev skipping disabled | `overlay/menu/nav.rs:13`, `structure/tabs.rs:83`, `data/selection.rs:151`, `controls/radio.rs:216-236` |
| 7 | Windowing that keeps current visible | `structure/page_dots.rs:37-44`, `structure/tabs.rs:96-107` |
| 8 | Toggle mark StateStyle (hover border, pressed bg, disabled bg) | `controls/checkbox.rs:102-109`, `switch.rs:133-139`, `radio.rs:100-106` |
| 9 | Re-declared forwarding builders | `controls/icon_button.rs:71-125` (vs `props!(delegate)` at `interactive.rs:66-87`), `overlay/menu_button.rs:38-83` vs `overlay/dropdown.rs:105-185` |
| 10 | Focus ring (transparent border, then `focus_visible` border) | `structure/card.rs:183`, `nav_bar.rs:301,314`, `nav_group.rs:73-80`, `option_card.rs:210`, `page_dots.rs:170,185`, `tabs.rs:205`, `scroll/scroll_area.rs:440-443`, `list/virtual_list.rs:222-224`, `list/carousel.rs:262-264`, `feedback/toast.rs:135`, `interaction/window_controls.rs:259` |
| 11 | Hover/active row tint hand-written | `structure/nav_bar.rs:326-328`, `tabs.rs:260-261,308`, `card.rs:344-345`; `StateStyle` used only by OptionCard `:217` and TabBar `:206` |
| 12 | Escape `on_key_down` + `stop_propagation` | `overlay/popover.rs:248-256`, `modal.rs:278-283`, `focus_trap.rs:106-112`, `menu/keys.rs:355-359` |
| 13 | "After delay, read hover flags, act" | `overlay/menu/mod.rs:363-380`, `menu/row.rs:193-235` |
| 14 | Close, refocus, refresh closures | `overlay/dropdown.rs:293-297`, `modal.rs:242-247`, `popup.rs:163-169`, `popover.rs:334-342` |
| 15 | Paging maths | `scroll/thumb.rs:100-117` (0.9), `scrollbar.rs:330`, `smooth_scroll.rs:102-104`, `list/virtual_list.rs:135-145` (viewport minus row), `list/carousel.rs:39` (0.8) |
| 16 | Offset sign and jump helpers | `scroll/scroll_area.rs:162-169`, `scrollbar.rs:131-153`, `smooth_scroll.rs:77-78`, `scroll_to_top.rs:84-86` |
| 17 | Hand-written Element with `with_element_state` + `request_animation_frame` | `list/lazy.rs:86-182`, `list/scroll_anchor.rs:84-143` |
| 18 | Keyed ScrollHandle fallback | `scroll/scroll_area.rs:339-344`, `list/carousel.rs:120-125` |
| 19 | Initials algorithm (blank gives "" vs "?") | `feedback/skeleton.rs:117-128`, `text/avatar.rs:43-49` |
| 20 | svg-or-img icon match | `feedback/badge.rs:108-119`, `feedback/kind.rs:78-89`, `text/icon.rs:170-177` |
| 21 | Title + message column | `feedback/notice.rs:99-112`, `feedback/toast.rs:160-172` |
| 22 | Settings change closure x8; enum-to-TabBar mapping x3 | `settings/rows.rs:97-316`; `:85-103,217-233,302-317` |
| 23 | `duration_short` vs `duration_spoken` (same body, other keys); `Clock` vs `DurationTotal` identical structs | `interaction/format.rs:70-96`; `:182-251` |
| 24 | Opaque fallback `popover.alpha(1.0)` written 3 ways | `surface/glass.rs:41,78` (under `crates/greece-ui/src/`), `surface/mod.rs:35` |
| 25 | Empty state vs table empty body | `feedback/empty_state.rs`, `data/table.rs:426-434` |
| 26 | Edge fade: canvas gradient vs `EdgeFade` | `text/clipped_text.rs:99-130`, `list/edge_fade.rs` (used at `data/table.rs:443`) |
| 27 | `HoverFade`, `PressScale`, `Presence` share `advance/request_frame/resting` over `Ramp`; `Entrance`/`Exit` share ~90% of builder surface | `motion/hover.rs:45-58`, `press.rs:68-81`, `presence.rs:57-65`, `effects.rs:100-243` vs `:261-380` |
| 28 | Card and Popover each own `FrameClock` + `MotionSettings::from_app` + `request_frame` | `structure/card.rs:40-41,319-327`, `overlay/popover.rs:219,282-310` |
| 29 | Two `Smooth` names, both `pub` | `surface/smooth.rs:18` (corner trait), `motion/smooth.rs:31` (layout spring) |
| 30 | Constant ids: Tabs panel `"greece-tab-panel"`, Separator `"greece-separator"` collide if used twice | `structure/tabs.rs:450`, `structure/separator.rs` |

Keyed-state key names are ad hoc: `selection`, `focus`, `lane`, `handle`, `state`, `v-state`, `h-state`, `wheel-last`, `popover-state`, `popup-state`, `menu-state`, `select-state`, `press`, `more`, `pulse`, `turn`, `thumb`, `swipe`, `drop-place`, `group`, `focus-{i}`. `use_keyed_state` appears 24 times under `components/`. TextInput and OtpInput both use the key `"focus"`, safe only because their ids differ.

## 5. Components that fit no level

| Component | Why |
|---|---|
| `Themed` | custom `Element` that swaps a global during layout and paint; no div, no id |
| `Lazy`, `ScrollAnchor` | hand-written `Element`; no style, no children API |
| `Occluder`, `Glass`, `Smooth` (surface), `ResizeHandleStyle` | styling trait, passthrough div, plain data |
| Motion helpers (`HoverFade`, `PressScale`, `Presence`, `Springs`, `Cascade`, `Flight`, `Entrance`, `Exit`, `Sprung`) | caller-owned animation values, no element |
| `SmoothScroll`, `WheelNotch`, `SwipeTracker`, `PressTracker`, `SortState`, `Selection`, `ColumnSpec`, `TableDelegate`, `AppearanceSettings`, `FeedbackKind`, `ticker` | data or logic only |
| `Swipe` | gesture recognizer; input is scroll-wheel events; no visuals |
| `LongPress` | window-level mouse listeners, timer, optional Menu; press+hold, no click |
| `Draggable`, `DropTarget`, `Ghost` | drive gpui's typed drag system; generic over payload |
| `Tooltip` | gpui-native hover tooltip; not focusable |
| `FocusTrap`, `Form` | behavior wrappers, no look |
| `Table` | collection with its own cursor model, virtualization, selection; only rows and header cells are Pressables |
| `Menu` | container plus active-descendant nav plus timers; fits `Container` + blocks |
| `Modal`, `Popover`, `Popup` | overlay hosts: Floating + Dismiss + Disclosure + FocusClaim, with a `popover` Layer box inside |
| `ClippedText`, `Spinner`, `Skeleton`, `Initials` | display only; need canvas or ticker; at most Frame |
| `SidePanel` | drag+key resize of a width; fits the `DragValue` block only |
| `Scrollbar` | drags a value, but no keys and not focusable |
| `Kbd`, `Badge`, `Avatar`, `Icon`, `Image`, `Label`, `EmptyState`, `Notice`, `InfoCard`, `Separator`, `Tabular`, `Clock`, `DurationTotal` | display only; Frame/Container at most; their only gap is identity boilerplate (section 2.2) |

## 6. Open questions for the owner

1. **Layer for text fields.** Plan 7.3 says text fields sit on `ground` (`control_quiet`); code uses `surface`. Which is intended? This decides the `Layer` of FieldBox.
2. **Focus token.** `focus_ring` (6 components) or `border_focused` (13)? One token, or two with a rule (ring for scroll/list containers, border for controls)?
3. **Selected vs toggled.** Merge into one `Chosen` state and let the role pick the aria attribute? OptionCard and Card(selected) would change vocabulary.
4. **Roving.** Should Tabs, NavBar and OptionCard become true roving (one tab stop)? That changes Tab-key behavior for users.
5. **Motion default.** Should Pressable gain HoverFade (120 ms) and springs by default, or stay instant? No component reads `hover_ms` today.
6. **Sizes.** Should TextInput, Dropdown, Slider, Switch and Tabs get `Size {Sm,Md,Lg}` like Button? Today they fix `control_height_md/sm`.
7. **Trait vs macro.** `FrameProps` needs an accessor per component. Accept a derive/`macro_rules`, or keep `props!`-style macros and add a trait only for builder methods?
8. **Overlay level.** Popover, Popup, Modal and LongPress have no place in the control tree. Add a parallel `Overlay` level (Floating + Dismiss + Disclosure + FocusClaim), or blocks only?
9. **Disclosure state.** Four shapes of open state exist (keyed bool, `Option<Point>`, controlled bool + Presence, fold list). Unify to one controlled `open` with a keyed default, as framework-gaps section 2 suggests?
10. **Modal and Presence.** Popover owns its Presence; Modal takes opacity from the caller. Pick one.
11. **Public API.** May private pieces (`Toggle`, `NavButton`, `menu/nav.rs`, `KeyCtx`) become public blocks? Plan section 5 has no block layer.
12. **greece-core.** Shell `resizer.rs` and the shell middle row rebuild `TextCell` and the grip (framework-gaps section 1). Should blocks live in `greece-ui` and be used by `greece-core` (allowed by principle 8)?

---

# Appendix: per-component detail

Written by seven read passes. Each component block lists Visual, Parts, States, Behavior, Motion, Variants, State ownership, Raw gpui, Shares-with, with cites relative to the directory named at the top of each part.


### Part: controls-a inventory (crates/greece-ui/src/components/controls/, cites = file:line)

Shared plumbing (outside group, cited): `interactive()`+`Interaction`+`props!` at ../../interactive.rs:29-55, :66-125; `StateStyle`/`apply_state_style` at ../style.rs:167-193 (default layer refined, disabled layer replaces hover/active; hover via `.hover`, press via `.active`).

#### Button (button.rs)
1 Visual: fill/text/border from `ButtonVariant::state_style` tokens (button_style.rs:137-202). Border always `metrics.border_width` (button.rs:324), radius `radius_md`, or `radius_sm` for Row/Barred (:313-317); gap `spacing_2` (:322); height `control_height_{sm,md,lg}` as min_h (:327, button_style.rs:59-66); font `font_size_{sm,md,lg}` (:68-75); pad_x `spacing_2/3/4` (:77-84), py `spacing_1` (:341); icon `icon_size_{sm,md,lg}` (:86-93). Barred px=`spacing_2` (:336). No elevation; optional glass fill via `.frosted()` -> `element.glass(cx)` (:459-462). Detail text `font_size_sm` + `text_secondary`/`text_disabled` (:403-431).
2 Parts (order, :416-437): leading(AnyElement), status dot (size=icon*0.5, :408-414), icon, label cell (optional invisible "ghost" of widest reserved label, :280-300), beside, detail, aside (`ml_auto`), trailing icon. Optional Tooltip wrapper (:466-475).
3 States: hover, pressed, disabled via StateStyle (:458); focus-visible border `theme.focus_ring` (:457); selected (bg `sidebar_accent`, aria_selected; button_style.rs:263-265, button.rs:381); toggled (bg `control_active`/`accent_hover`, aria_toggled; :266-268, button.rs:375); expanded (aria_expanded only, no visual; :378). invalid/open/checked: none.
4 Behavior: on_click only if not disabled (:384-388). Enter/Space via GPUI click-on-focus (doc :11-13). Tab stop via `interactive` (`focusable: true`, not when disabled; interactive.rs:40-44) or caller FocusHandle. No key handlers, no timers. Tooltip text doubles as accessible name (:267-277).
5 Motion: none (doc :9). No HoverFade/PressScale; state change is instant.
6 Variants: ButtonVariant Primary/Secondary(default)/Ghost/Quiet/Destructive/Outline; ButtonSize Small/Default/Large; ButtonShape Standard/Row/Barred (button_style.rs:18-56). Look overrides: `tint`, `fill`, `text_color`, `frosted`, `backgroundless`, `hoverless`; `extent(px)` fixed square; icon-only -> square min_w=height (:330-332); `reserve(labels)` fixed width.
7 State ownership: fully controlled, stateless (selected/toggled/expanded are bool props; RenderOnce). No use_keyed_state. Focus handle optional caller-owned.
8 Raw gpui: `div()` root + flex layout (:318-327, label cell :283-298, dot :409); `Tooltip::with_id` wrapper; `gpui::Role::Button`. No canvas/anchored/on_key_*/on_mouse_*.
9 Shares with: IconButton and SplitButton wrap it (composition, no duplication). Same `interactive()`+`apply_state_style`+`props!` skeleton as Toggle (toggle.rs:110-148). `Handler` type alias duplicated in split_button.rs:36 (button.rs:44). Focus-visible uses `focus_ring` token vs Toggle `border_focused` (toggle.rs:130) – same mechanism, different token.

#### ButtonVariant / ButtonSize / ButtonShape + resolve_style (button_style.rs)
1 Visual: pure token tables, no element. Primary: accent/accent_hover, Destructive: destructive/danger_hover, Secondary: control/control_hover/control_active, Ghost/Outline: transparent with surface_hover/surface_active, Quiet: control_quiet (:137-202). Disabled: text_disabled, + `surface_hover` fill and border for filled/Secondary (:138-139, 153, 162, 190), border cleared for Ghost/Quiet (:168, 177).
2 Parts: n/a (style data). `Look` (:207-217), `Flags` (:221-226), `resolve_style` layering variant -> tint/fill -> selected/toggled -> frosted -> hoverless -> text (:228-286).
3 States: four layers default/hover/pressed/disabled (:201). selected/toggled fold into default fill (:263-268).
4-5 Behavior/Motion: none. Hover step `lighten` +0.06 L (:12-14, 96-101).
6 Variants: the three enums; `filled()` (:114), `foreground()` (:119), `divider()` (:128, used by SplitButton).
7 State ownership: stateless pure functions.
8 Raw gpui: `StyleRefinement`, `transparent_black` only (:7).
9 Shares with: the layered `StateStyle` build pattern repeated as per-component inline `StateStyle::new().default().hover().pressed().disabled()` in checkbox.rs:88-109, switch.rs:117-139, radio.rs:87-106 (not via a shared helper). `lighten`, `clear`, `layer` are `pub(super)` helpers (:96, 104, 108).

#### IconButton (icon_button.rs)
1 Visual: none of its own; delegates to Button (Ghost variant default, :38/:52). `size(px)` -> `extent` (:59-62); `control_size` -> ButtonSize (:65-68).
2 Parts: one icon; name from aria_label (`new`, :30-42) or tooltip (`msg`, :45-56).
3 States: disabled, toggled (:83-86), hover/press/focus-visible via Button. selected/expanded not exposed.
4 Behavior: as Button; forwards on_click (:119-125), focus_handle (:101).
5 Motion: none.
6 Variants: any ButtonVariant (:71), ButtonSize (:65), custom icon color (:77).
7 State ownership: stateless wrapper; holds a `Button`.
8 Raw gpui: none.
9 Shares with: pure forwarding duplicates Button's builder methods (disabled, focus_handle, aria_label, style, on_click, tooltip, toggled, variant) one by one (:71-125) instead of using `props!(delegate button)` (which exists at interactive.rs:66-87 and would cover disabled/aria_label/focus_handle/style). Helper fn `icon_button` (:135).

#### SplitButton (split_button.rs)
1 Visual: two Buttons in a flex row `items_stretch` (:199-201) joined by a divider div width `border_width`, bg `variant.divider(theme)` (:204-208). Inner corners squared via `flat()` StateStyle default layer (:150-159, applied :171, :184). Size/variant shared by both halves. Menu half default glyph `"\u{25BE}"` label (:34, :187) or `menu_icon`.
2 Parts: action Button (label, optional icon), divider, menu Button (chevron, aria `menu_label`, default key `greece-split-button-menu`, :64).
3 States: disabled (both halves, :170, :181); expanded on menu half (aria only, :182); hover/press/focus via Button. No checked/selected/invalid; `open` is announced but not visualized.
4 Behavior: `on_click` on action, `on_menu` on menu (:175-191). Two tab stops (one per half); `focus_handle` attaches only to action (:174). Does not own or open a menu, no dismiss/keys.
5 Motion: none.
6 Variants: ButtonVariant + ButtonSize (:95-104).
7 State ownership: controlled (`expanded: bool`); stateless. Child ids via `ElementId::NamedChild(parent,"action"/"menu")` (:166, :178).
8 Raw gpui: `div()` group root with `.id().accessibility_id().role(Role::Group).aria_label()` written by hand (:194-198) instead of `interactive()`; divider div (:204).
9 Shares with: the manual id/accessibility_id/role/aria_label sequence duplicates `interactive()` (interactive.rs:36-40) and Kbd (kbd.rs:110-114), RadioGroup root uses `interactive` with `focusable:false` (radio.rs:279-295). `Handler` alias duplicates button.rs:44. `NamedChild(Arc::new(id), ...)` duplicated in button.rs:469, toggle.rs:107, radio.rs:319.

#### Kbd (kbd.rs)
1 Visual: row gap `spacing_1` (:118); each cap: min_w and h = `icon_size_lg` (:124-125), px `spacing_1`, radius_sm, border `border_width` `theme.border`, bg `control_quiet`, text `text_secondary`, `font_size_xs` (:120-133). No elevation.
2 Parts: list of key caps only. Tokens parsed from `"A+B"` with `+` trailing as plus key (:63-82); known names -> i18n keys `greece-kbd-*` (:40-60), `Mod` = meta on macOS else ctrl via `cfg!(target_os)` (:106); other keys uppercased literal.
3 States: none (not interactive, doc :7).
4 Behavior: none. Accessible label = names joined with translated plus (`greece-kbd-plus`, :108), role Group.
5 Motion: none.
6 Variants: none.
7 State ownership: stateless.
8 Raw gpui: `div()` only (:110-134); `Role::Group`.
9 Shares with: none for visuals. Label-chip look (border+control_quiet+radius_sm) resembles a badge/chip elsewhere (not in this group). Group-root id boilerplate same as SplitButton (split_button.rs:194-198).

#### Toggle (toggle.rs) – pub(super), not exported; core of Checkbox/Switch/Radio
1 Visual: row `flex_row items_center gap(spacing_2)`, `radius_sm`, `border_width` transparent border (:111-119) that turns `border_focused` on focus-visible (:130). Label `text_primary`/`text_disabled`, `font_size_md`, `flex_1 min_w_0` (:151-165). Mark `flex_none` (:149).
2 Parts: mark (child supplied by caller via `fill_mark`), optional label. Mark id `NamedChild(id, mark_name)` (:107).
3 States: hover/pressed/disabled applied to the mark via `apply_state_style` (:145); focus-visible on the row; checked via `aria_toggled(state)` incl. `Toggled::Mixed` (:129, :65-70); disabled -> aria_disabled, no on_change (:137). position_in_set/size_of_set (:131-135). invalid/expanded/open: none.
4 Behavior: click reports `next = state != Toggled::True` (mixed->true) (:139-140). Enter/Space via GPUI click-on-focus. Tab stop via `interactive` or caller handle; no own key handlers.
5 Motion: none.
6 Variants: none (role passed in: CheckBox/Switch/RadioButton).
7 State ownership: controlled; value arrives as `on: bool`; reports via `OnChange`. No keyed state.
8 Raw gpui: `div()` row + `div().id(mark_id)` mark, `transparent_black` (:111-119, 145).
9 Shares with: is the dedupe of Checkbox/Switch/Radio; their `props!(delegate toggle)` + `label` + `on_change`/`on_toggle` wrappers are still repeated per component (checkbox.rs:53-78, switch.rs:79-96, radio.rs:56-62). Row skeleton duplicates Button skeleton (`interactive` + `apply_state_style` + focus-visible border) at button.rs:446-458.

#### Checkbox (checkbox.rs)
1 Visual: box `size(font_size_lg)`, `radius_sm`, `border_width`, border/bg `accent` when checked or mixed else `border`/`surface`, text `accent_foreground`, `font_size_sm` (:88-101); hover border `border_focused` (:102); pressed bg `surface_active` (:103); disabled bg `surface_hover`, border `border`, text `text_disabled` (:104-108).
2 Parts: box mark + glyph `✓` / `–` (:28-30, :113-117), label via Toggle.
3 States: hover, pressed, focus-visible (Toggle), disabled, checked, indeterminate. invalid: none.
4 Behavior: click/Space/Enter toggles; indeterminate -> true (toggle.rs:139). Tab stop.
5 Motion: none.
6 Variants: none.
7 State ownership: controlled `checked: bool`, `indeterminate: bool`; app stores `next`.
8 Raw gpui: none directly (StyleRefinement only). Glyph text, not svg icon.
9 Shares with: Switch and Radio duplicate the `.hover(border_focused).pressed(bg surface_active).disabled(bg surface_hover, border)` StateStyle (checkbox.rs:102-109, switch.rs:133-139 [switch no disabled text], radio.rs:100-106). `on_toggle` alias duplicated checkbox.rs:76, switch.rs:94.

#### Switch (switch.rs)
1 Visual: track w=`control_height_sm*2`, h=`control_height_sm`, `radius_full`, `border_width`; on: accent border+bg, off: `border` border + `surface_active` bg (:114-131); hover border `border_focused`; pressed bg `surface_active`; disabled bg `surface_hover`/border `border` (:133-139). Thumb size = height - 2*border, `radius_full`, bg `accent_foreground` or `text_disabled` when disabled (:116, :155-160).
2 Parts: track mark, thumb child, label via Toggle.
3 States: hover, pressed, focus-visible, disabled, on/off (aria_toggled). Pressed bg equals off-state bg (no visible change when off).
4 Behavior: click/Space/Enter flips (Toggle). Tab stop.
5 Motion: thumb position via `Springs::snappy` `Settling` + `FrameClock`, `MotionSettings::from_app`, `window.request_animation_frame()` while not resting; jumps when reduced motion (:30-54, :105-110, test :186-198). Thumb left = linear interpolate margin-left (:57-59, :150-154). Track colors do NOT animate.
6 Variants: none.
7 State ownership: value controlled `on: bool`; animation in `use_keyed_state((id, "thumb"), ThumbState)` (:101-104) holding Settling + FrameClock; id key name `"thumb"`.
8 Raw gpui: `div()` thumb with `.ml()`; `window.request_animation_frame` (:109).
9 Shares with: same spring+FrameClock+keyed-state+request_animation_frame pattern likely elsewhere (outside this group; not verified). StateStyle block duplicate with Checkbox/Radio (above).

#### Radio (radio.rs)
1 Visual: ring `size(font_size_lg)`, `radius_full`, `border_width`, border `accent` if selected else `border`, bg `surface` (:86-99); hover border `border_focused`, pressed bg `surface_active`, disabled bg `surface_hover`/border `border` (:100-106). Dot = ring*0.5 (`DOT_RATIO`, :36), `accent` or `text_disabled` (:114-123).
2 Parts: ring mark, dot child when selected, label via Toggle.
3 States: hover, pressed, focus-visible, disabled, selected (aria_toggled). 
4 Behavior: `on_select` fires only when next==true, so clicking a selected radio is a no-op (:71-77). Tab stop set by group.
5 Motion: none.
6 Variants: none.
7 State ownership: controlled `selected: bool`. No keyed state.
8 Raw gpui: `div()` dot.
9 Shares with: Checkbox/Switch StateStyle (above). `in_set` -> Toggle.position_in_set.

#### RadioGroup (radio.rs:139-330)
1 Visual: flex container `gap(spacing_2)`, row or column (`horizontal()`, :280-286). No border/fill.
2 Parts: list of `Radio`s built from `RadioOption{label,disabled}` (:134-137, :317-329); group label (aria only).
3 States: disabled (whole group or per option, :263); selected index. No invalid/open.
4 Behavior: roving tab stop: `tab_stop_index` (selected if enabled else first enabled, :209-213), applied with `handle.tab_stop(bool)` each render (:268-271). Arrow keys Up/Down/Left/Right move+select, wrap, skip disabled (`key_direction`, `step_enabled`, :216-236, handler :299-313), `window.focus` + on_change + `stop_propagation`. Space/click via Radio. Handler attached only when `on_change` is set. Focus not wired for Home/End; no typeahead.
5 Motion: none.
6 Variants: vertical (default) / horizontal.
7 State ownership: controlled `selected: Option<usize>`; focus handles in `use_keyed_state((id, "focus-{i}"), cx.focus_handle())` (:245) — key names `"focus-0"`, `"focus-1"`, …. Child radio ids `NamedChild(id,"radio-{i}")` (:319).
8 Raw gpui: `div()`, `root.on_key_down` (:299) because no shared arrow-key list nav; `window.focus`, `FocusHandle::tab_stop`, `is_focused`, `cx.stop_propagation()`.
9 Shares with: roving-tab-stop + wrapping-enabled-step navigation is a generic list/tabs/segmented logic (likely duplicated in other controls e.g. tabs/menus outside this group; not verified). `interactive()` with `focusable:false` (:287-294).

##### Reusable public helpers/traits/enums
- `ButtonVariant`, `ButtonSize`, `ButtonShape` (button_style.rs:18,36,48; re-exported button.rs:32); `button()` (button.rs:480), `icon_button()` (icon_button.rs:135), `checkbox()` (checkbox.rs:124), `switch()` (switch.rs:169).
- pub(super) only (not public): `Toggle`, `OnChange` (toggle.rs:21,24); `Look`, `Flags`, `resolve_style`, `lighten`, `clear`, `layer` (button_style.rs); pure fns `tab_stop_index`, `step_enabled`, `key_direction` (radio.rs:209-236), `thumb_left`, `ThumbState` (switch.rs), `parse`/`named`/`KeyCap` (kbd.rs).
- Crate-level: `interactive()`, `Interaction`, `props!` (interactive.rs), `StateStyle`, `apply_state_style` (../style.rs).
- No traits in the group.

##### Group duplications
- Per-component mark StateStyle hover/pressed/disabled: checkbox.rs:102-109 ≈ switch.rs:133-139 ≈ radio.rs:100-106.
- `on_toggle` alias + `label` + `on_change` forwarders: checkbox.rs:55-78 ≈ switch.rs:81-96 (≈ radio label radio.rs:58-62).
- Forwarding builders instead of `props!(delegate …)`: icon_button.rs:71-125 (mirrors button.rs builders).
- `Handler = Rc<dyn Fn(&ClickEvent,&mut Window,&mut App)>`: button.rs:44 = split_button.rs:36.
- `NamedChild(Arc::new(id), "…")` child-id construction: button.rs:469, split_button.rs:166/178, toggle.rs:107, radio.rs:319.
- Manual group root (`.id().accessibility_id().role().aria_label()`) vs `interactive()`: split_button.rs:194-198, kbd.rs:110-114 vs interactive.rs:36-40.
- Focus-visible border + interactive + apply_state_style root skeleton: button.rs:446-458 ≈ toggle.rs:110-130 (tokens differ: `focus_ring` vs `border_focused`).
- "Disabled -> text_disabled, else token" color choice repeated: button.rs:359, :403-407; toggle.rs:158-162; switch.rs:156-160; radio.rs:118-122.
- Hover lightness helper `lighten` only in button_style.rs:96 (no duplicate in group).

##### Misfits
- Kbd: non-interactive, no focus/state; would not fit Pressable/Toggleable; only a Frame-like display chip with group role.
- SplitButton: composite of two Pressables with shared variant and a divider; a single Pressable base does not model it. Menu ownership is external, so no Disclosure base either (expanded is aria-only).
- RadioGroup: container with roving focus and arrow-key selection; needs a Frame plus a list-navigation/selection-group behavior, not Toggleable (its radios are Toggleable).
- Switch: Toggleable with animated Settling state in keyed state (only one in group using it); a base Toggleable must allow per-mark animated children.
- Button frame: variants, Row/Barred shapes, reserve-width ghost, frosted glass and slots (leading/beside/detail/aside/trailing) make it a Pressable with its own content slot model; IconButton is just a preset of it.
- Toggle, Checkbox, Radio, IconButton: fit a shared Pressable/Toggleable base directly (Toggle already is it).

### Part: controls-b inventory
Base: /home/humbe/workplace/wt-integ/crates/greece-ui/src/components/controls/ (cites relative to it). No motion helper (HoverFade/PressScale/Springs/Presence/Entrance) is used anywhere in this group (grep: none). Tokens come from `cx.theme()` / `theme.metrics`.

#### TextInput (text_input.rs)
1 Visual: bg `theme.surface` (:268 region, `.default(...)` in `frame` 248-320), text `text_primary`, border `theme.border` (`destructive` if invalid) width `metrics.border_width`, radius `radius_md`, text `font_size_md`; px `spacing_3`, py `spacing_2`, gap `spacing_2` (:289); `w_full`, `min_h = max(control_height_md, line_height*rows)` (:291). Caret = `focus_ring_width` wide div of `text_primary` (line() ~:441); selection bg `theme.selection`. No elevation/blur.
2 Parts: prefix slot (:131), label (inside field, `text_secondary`, :372), text body (lines split on \n, :384), clear button "×" (:460, shown if clearable && non-empty && on_change), suffix slot (:137). Placeholder in `text_secondary` (:398).
3 States: hover (border -> `border_focused`, :274), focus (`.focus(border_focused)` :319 via gpui focus style; also drives caret `focused` :335), disabled (bg `surface_hover`, `text_disabled`, cursor OperationNotAllowed :294, no key handler :350), invalid (border color :258). No press, selected, checked, open. Hover style comes from `StateStyle.hover`; `.style()` overlay (:277).
4 Behavior: single tab stop via `Interaction{focusable:true, focus}` (:301-308). Keys via `on_key_down` -> `KeyContext::handle` (:172-220): `action_for` maps; Submit -> on_submit (Enter or ctrl-Enter multiline); Copy/Cut/Paste through clipboard helpers; edits go through pure `apply` and are reported with `on_change`; Move/SelectAll update selection entity only. Read-only when no on_change (:205). stop_propagation on handled keys. Tab/Escape untouched. No mouse caret placement (shortcut comment :17), no blink, no timers, no drag. Clear button: click -> selection caret(0) + on_change("").
5 Motion: none.
6 Variants: single vs multiline (`multiline(rows)`, rows>=2, :119); `clearable`, `invalid`, `disabled`. No size variants (always `control_height_md`/`font_size_md`).
7 State ownership: value controlled (caller, `on_change`); caret/selection = `window.use_keyed_state((id,"selection"))` Entity<Selection> (:328); focus handle = keyed state `(id,"focus")` (:330) unless `.focus_handle()` given.
8 Raw gpui: `div()` layout (:286), `on_key_down` (:353), `cursor(IBeam)` (:294), manual caret/selection rendering with div pieces (:420-455). `interactive()` wraps a11y node; Role TextInput / MultilineTextInput (:296); `aria_value`, `aria_placeholder`, `aria_description` (:312-318).
9 Shares with: OtpInput (same `(id,"focus")` keyed focus + `focus.is_focused`, same `invalid` border color, same surface/border/radius_md recipe and `StateStyle`+`apply_state_style`, same `clipboard_text` paste, same `FieldControl` impl :499, same `Interaction{Role::TextInput}` + `aria_value` + `on_key_down` + `stop_propagation` shape). Also Field/Form (description/hint).

#### text_input() (text_input.rs:495)
Convenience fn returning TextInput. Everything else: none.

#### FieldControl for TextInput (text_input.rs:499)
Impl of trait; sets `aria_label` from the field label if unset.

#### OtpInput (otp.rs)
1 Visual: N slots each `control_height_lg` square (:239, `.size(slot_size)` :248), bg `surface`, text `text_primary`, border `theme.border`/`destructive` if invalid (:137), radius `radius_md`, border `border_width`, text `font_size_lg` (:144); row gap `spacing_2` (:207). Disabled: bg `surface_hover`, `text_disabled` (:146). Active slot border -> `border_focused` (:249).
2 Parts: root row + slot divs (id `"{id}-slot-{i}"` :244), one char each. No label/prefix/suffix/caret.
3 States: focus (active slot = min(len(chars), len-1), :200, only slot border), disabled, invalid. No hover, press, selected, open.
4 Behavior: one tab stop + one a11y node (:206-217, Role::TextInput). `on_key_down` on root (:223) only when enabled AND on_change set: `next_code` (:156): backspace pops last char, ctrl/cmd-v pastes via `clipboard_text`, other ctrl/cmd/alt ignored, typed `key_char` appended; filtered by `Charset` (:32) and capped at `len` (`accept` :49). `on_complete` when length == len (:231). Focus never moves between slots (no per-slot focus). No click on slots.
5 Motion: none.
6 Variants: Digits (default) / Alphanumeric (`alphanumeric()` :93); `len` (>=1); `invalid`; `disabled`. Single size.
7 State ownership: value controlled; focus handle keyed `(id,"focus")` (:187) or `.focus_handle()`. No selection state.
8 Raw gpui: `div()` slots, `on_key_down`. Slot style via `apply_state_style` (:253).
9 Shares with: TextInput (see above: focus keyed state :186-192 == text_input.rs:330-335; invalid border :137 == text_input.rs:258; clipboard paste; `FieldControl` :275; slot style recipe == TextInput frame style). Module doc (:4) says typed chars use shared `input` helpers, but only `clipboard_text` is used; it has its own `next_code`/`accept` instead of `keys::action_for`/`edit::apply`.

#### FieldControl for OtpInput (otp.rs:275)
Same impl as TextInput (duplicate).

#### Form (form.rs)
1 Visual: flex column, gap `spacing_4` (:94,98). No fill/border/radius/padding.
2 Parts: children only (ParentElement :86). Label is a11y only.
3 States: none visual.
4 Behavior: `on_key_down` (:108): ignores if any modifier; "enter" -> on_submit, "escape" -> on_dismiss; stop_propagation only if handler exists. Not focusable (:105). Fields that handle Enter themselves stop propagation first, so form submit fires only for fields that do not (TextInput only stops when on_submit set, :178-181; note TextInput with no on_submit leaves Enter to bubble).
5 Motion: none.
6 Variants: none.
7 State ownership: none (callbacks only).
8 Raw gpui: `div()` column, `on_key_down`. `interactive()` with Role::Form (:97-107).
9 Shares with: Field (same `interactive(div().flex().flex_col().gap..., Interaction{focusable:false})` shell :216 vs :97); any other dismiss/submit key handler elsewhere (outside group).

#### Field (form.rs:131)
1 Visual: column gap `spacing_1` (:217); label `font_size_sm` `text_secondary` (:233); required marker `destructive` (:236); note `font_size_xs`, `destructive` if error else `text_secondary` (:211, 241).
2 Parts: label row (label + required marker), control (built from `ControlBuilder`), hint/error note (error replaces hint :205).
3 States: invalid via error only (color). No hover/focus/disabled.
4 Behavior: none; passive. Role::Group a11y node with description = note (:227). `debug_assert` label present (:206).
5 Motion: none.
6 Variants: `Field::new` (control must self-name) vs `Field::labelled` (FieldControl gets field label as name, :149); `required`, `error`/`error_if`.
7 State ownership: stateless.
8 Raw gpui: `div()` only.
9 Shares with: label/hint/error text pattern likely repeated in other form-like components outside this group; TextInput has its own `label`/`description` inside the box (text_input.rs:101-109) overlapping Field's label/hint.

#### FieldControl (form.rs:40, pub trait)
`named_by_field(self, Msg) -> Self`; implemented by TextInput and OtpInput only (Slider/RangeSlider do not implement, they use `.label()`).

#### Slider (slider.rs)
1 Visual (via Lane, slider/lane.rs): root `w_full`, `h control_height_sm`, px thumb/2 (:113-117). Thumb diameter = `control_height_sm * 0.6` (THUMB_SHARE :27), radius_full, border `border_width*2` `theme.progress` (disabled `text_disabled`), bg `surface` (disabled `surface_hover`) (:192-200). Track height `spacing_1`, radius_full, bg `surface_active` (:157); fill bg `theme.progress` (disabled `text_disabled`) (:141-167). Bubble: `popover` bg, `popover_foreground`, border `border`, `radius_sm`, px `spacing_2`, py `spacing_1`, `font_size_sm`, offset `thumb+spacing_1` above (:246-270). No elevation/shadow.
2 Parts: track, fill, handle(s), optional value bubble on handle, hidden `canvas` measurer (:236).
3 States: hover (handle bg `surface_hover` :225), focus-visible (`focus_ring` border + `progress` bg :226), pressed/dragging (only bubble shown, `drag == Some(i)` :104; no pressed style), disabled (colors + no wiring, :220). No checked/selected/invalid/open.
4 Behavior: each handle is its own tab stop (`cx.focus_handle().tab_stop(true)` :74), key handler `wire_handle` (input.rs:45): right/up +step, left/down -step, pageup/pagedown, home/end (`Scale::key_target` scale.rs:61); a11y Increment/Decrement actions (input.rs:54). Pointer `wire_pointer` (input.rs:68): mouse down picks `nearest` handle, focuses it, jumps unless press is within thumb/2 of handle; drag via `on_drag_move::<SliderDrag>` + `on_drag(SliderDrag, empty view)`; mouse_up / mouse_up_out end drag. Horizontal only. Values snapped in `Common::lane` (slider.rs:95). Pointer/keys wired only if enabled and on_change set (lane.rs:119). No timers.
5 Motion: none (handle jumps, no animation).
6 Variants: `Slider` single value; `RangeSlider` two handles (separate struct). Options `range`, `step`, `page_step`, `label`, `disabled`, `bubble`, `value_text` (macro `common_builders!` :108). No size variants.
7 State ownership: value controlled (`on_change` with snapped f32, slider.rs:180); `LaneState { bounds, drag, focus: Vec<FocusHandle> }` in `window.use_keyed_state((id,"lane"))` (lane.rs:71). Caller cannot supply focus handles or style (no `props!()`: no `aria_label`, `focus_handle`, `style`).
8 Raw gpui: `div()` absolute layout, `canvas` to measure bounds (lane.rs:236, why: get lane bounds for pointer->value), `on_mouse_down/up/up_out`, `on_drag_move`, `on_drag`, `on_key_down`, `on_a11y_action`, `cursor_pointer`, `.hover`, `.focus_visible` (direct, not `StateStyle`/`apply_state_style`). `interactive()` with Role::Slider per handle (lane.rs:186).
9 Shares with: RangeSlider (everything; literally the same `Lane`). `Interaction`/aria setup shape same as TextInput/OtpInput. Uses `focus_visible` while TextInput uses `focus`.

#### RangeSlider (slider.rs:200)
Same as Slider via shared `Lane`. Differences: two handles, names from keys `greece-range-slider-low/high` with `label` arg (:236), `high = max(high, low)` (:214), handles clamped between neighbours by `limits` (scale.rs:81, input.rs:30) so never cross, `on_change(low, high)` built by closure over the unchanged other value (:241). Handle ids `"{id}/handle-{i}"` (lane.rs:274); single uses lane id. `nearest` tie-break toward the press side (scale.rs:89).

#### Lane (slider/lane.rs:47, pub(super))
Internal shared renderer; not public API. Holds `Scale`, values, names, bubble flag, `ValueText`.

#### Reusable helpers / traits / enums (non-public unless stated)
- `FieldControl` trait (form.rs:40, pub).
- `props!` macro (crate::interactive, used by TextInput :142 and OtpInput :110): disabled, aria_label, focus_handle, style. Not used by Slider, Form, Field.
- `interactive()` / `Interaction` (crate::interactive): a11y node + focus; used by all components here.
- `StateStyle` / `apply_state_style` (components/style.rs:167): used by TextInput, OtpInput; not by Slider (direct `.hover/.focus_visible` in lane.rs:225).
- `input::edit`: `Selection` (clamp/range/caret/END), `Motion`, `Command`, `apply` (pure text model, input/edit.rs). pub(crate).
- `input::keys`: `KeyAction`, `action_for(keystroke, multiline)` (input/keys.rs:48). pub(crate).
- `input::{clipboard_text, set_clipboard_text}` (input/mod.rs:14, 20). pub(crate). input/* has no UI (no component).
- slider `Scale` (new/snap/fraction/at_fraction/key_target), `limits`, `nearest` (slider/scale.rs). pub(super) pure math.
- slider `OnChange`, `ValueText`, `SliderDrag`, `LaneState`, `Shared` type aliases/structs (lane.rs, input.rs).
- `common_builders!` macro and `Common` struct (slider.rs:54-153).
- `Charset`/`accept` (otp.rs:32-54), private to OTP.
- `spoken_name` (text_input.rs:232) and `Common::name` (slider.rs:81) and OTP name fallback (otp.rs:193-198): three variants of "aria_label -> label -> default" resolution with a `debug_assert`.

##### Group duplications
- Keyed focus handle + `is_focused && !disabled`: text_input.rs:330-335 vs otp.rs:186-192.
- `invalid ? destructive : border` border color: text_input.rs:258-262 vs otp.rs:137-141.
- Surface/border/radius_md/border_width/disabled(`surface_hover`,`text_disabled`) `StateStyle` recipe: text_input.rs:263-280 vs otp.rs:133-151.
- `FieldControl::named_by_field` body identical: text_input.rs:499-505 vs otp.rs:275-281.
- Keydown shell (enabled guard, `on_key_down`, `stop_propagation`, compare-then-`on_change`): text_input.rs:172-220 vs otp.rs:219-237 (also slider input.rs:47-53).
- Paste handling: text_input.rs:200 (`clipboard_text`) vs otp.rs:167-173; OTP reimplements typing/backspace instead of reusing `edit::apply`/`keys::action_for` (otp.rs:156-180 vs input/keys.rs:48-85).
- `Interaction{..., focusable:true}` + aria_value assembly: text_input.rs:283-312 vs otp.rs:206-217 vs lane.rs:186-219.
- Name resolution with `debug_assert`: text_input.rs:232-243, slider.rs:81-84, form.rs:206 (Field).
- Column-with-gap `interactive(div().flex().flex_col().gap(..), Interaction{focusable:false})`: form.rs:97-107 vs form.rs:216-226.
- Label + hint/error text (TextInput `label`/`description`, text_input.rs:101-109) vs `Field` label/hint/error (form.rs:170-191).
- Focus style written two ways: `.focus(border_focused)` (text_input.rs:319, otp.rs:249 by manual index) vs `.focus_visible(focus_ring)` (lane.rs:226).
- Hover/disabled colors hand-coded in `hover(|s| ...)` on slider (lane.rs:225) rather than through `StateStyle`.
- Two `Lane`-side duplications: `(0..n)` disabled color selection `theme.text_disabled` vs `theme.progress` twice (lane.rs:89-93 and 141-145).

##### Misfits
- Slider/RangeSlider/Lane: a ranged, draggable, multi-handle control with its own per-handle focus handles (`Vec<FocusHandle>`), `canvas` bounds measurement, drag payload and a11y Slider role. Does not fit Pressable/Toggleable; fits a hypothetical `Ranged`. Multi-tab-stop inside one component breaks a "one focus handle per control" Control base. No `props!()` (no `style`, `aria_label`, `focus_handle`).
- TextInput: `Editable` only. Owns caret/selection entity, key-driven editing, multi-line body, clear button (a nested Button-like `interactive` at text_input.rs:467 with `focus: None`, `focusable: true` that is not wired to a focus handle), prefix/suffix slots. Not Pressable (click does not place the caret).
- OtpInput: `Editable`-like, but N visual slots under one focus/node; no selection model; own charset filter. Closer to a composite of fixed cells than a Frame.
- Form: pure layout + key dispatcher, not a Control (no focus, no state). Field: pure layout container (`Container`), with a closure `ControlBuilder` rather than children, so it is not a `ParentElement`.
- `input/*`: no UI. Logic only (model + key map + clipboard); would be a separate `Editable` trait/model, not a Frame.

### Part: Overlay group inventory (components/overlay/*)
Paths relative to crates/greece-ui/src/components/overlay/. Read-only; no repo edits.

#### Tooltip (tooltip.rs)
1 Visual: bubble = `popover_surface` (popover fill+blur, popover_foreground, border_width hairline, drop shadow) :41; radius_sm :40; px spacing_2, py spacing_1 :38-39; max_w = control_height_md*8 :30,37; text font_size_sm :42. No size variants.
2 Parts: trigger child + bubble (single text `Msg`); wrapper div role Tooltip (:143). No icon/arrow.
3 States: open (forced inline via `.open(true)`, :138). No hover/press/focus/disabled styling (tooltip not focusable, :11).
4 Behavior: GPUI native hover tooltip `.tooltip(..).tooltip_show_delay(delay)` :157-161; delay = `.delay()` or `motion.tooltip_delay_ms` :133. No keys, no focus, no dismiss logic.
5 Motion: none of our helpers; only the show delay (GPUI owns it). No fade.
6 Variants: none (inline preview `open`, custom delay).
7 State ownership: stateless. Private `TooltipSurface` entity created per hover via `cx.new` :159 (holds Msg only).
8 Raw gpui: `div()` wrapper, `.tooltip()` on Stateful div (GPUI builtin), a11y `.role/.aria_label/.accessibility_id` :140-144. Inline mode draws bubble in a flex_col with spacing_1 gap :145-151 (not floating).
9 Shares with: Popover/Menu/Modal bubble look (`popover_surface`, same surface layer). `Button::tipped` at controls/button.rs:469 builds tooltip ids (NamedChild "tip"). Exports `Tipped` trait (:173), fn `tooltip()` (:168).

#### Popover (popover.rs) + Popovers (group) + Placement
1 Visual: `surface()` :346: `popover_surface`, radius_md :363, padding spacing_3 :362, opacity from Presence :361; gap to trigger spacing_1 :244, window margin spacing_2 :245. No size variants; width is content's.
2 Parts: relative root div (:231) with trigger child + hidden measuring `canvas` (:234) + deferred/anchored surface (role Dialog :357) holding caller `content`.
3 States: open (caller flag or group), mounted (fading out). Escape and outside-click dismissal. No hover/press/disabled.
4 Behavior: focus moves into surface on open edge (`advance` :299-325, `focused` flag); Escape on surface dismisses+stop_propagation :248-256; `on_mouse_down_out` dismisses unless click inside trigger bounds :257-261; flips via GPUI `snap_to_window_with_margin` :268; `Popovers` group = one-open-at-a-time (Rc<RefCell<Option<ElementId>>> :91), `toggle/open/close/is_open/current`. Trigger click toggling is caller's. No focus trap, no return focus (Dropdown does it).
5 Motion: `Presence::new(false, enter_ms, exit_ms)` :282 + `FrameClock` :283 + `MotionSettings::from_app` :305, `presence.request_frame` :310; reduced motion inside Presence. Opacity fade only.
6 Variants: `Placement` enum (BottomStart/End, TopStart/End, Start, End) with `corners()` :63 and `offset(gap)` :76 (public).
7 State ownership: controlled `open` (or `Popovers` group, shared Rc clone); internal keyed state `(id,"popover-state")` :280 = PopoverState{presence, clock, trigger_bounds Rc<Cell>, focus, focused} :217.
8 Raw gpui: `div()`, `canvas` (measure trigger bounds, because nothing else exposes them; :235), `deferred`+`anchored().attach().anchor().offset().snap_to_window_with_margin` (:263-270), `on_key_down`, `on_mouse_down_out`, `track_focus`, `.occlude()` :360.
9 Shares with: Popup (same anchored+deferred, same bounds-capture canvas `PopupState.bounds`); Menu/Modal (`popover_surface`, Role::Dialog/Menu wrapper pattern); Dropdown wraps it. Presence+FrameClock+request_frame loop probably duplicated in other animated components (outside this group).

#### Popup (popup.rs)
1 Visual: none of its own; menu gets Menu look. Gap = spacing_1 (pointer offset :126), window margin spacing_2 :211.
2 Parts: relative root, target child, canvas bounds probe, full-window "shield" div (:194-204), anchored Menu.
3 States: open (= `at: Option<Point>`). Nothing else.
4 Behavior: right mouse-down opens at pointer+gap :143-147 (`origin` :106); ContextMenu key or Shift+F10 opens under target bounds :148-157 (`is_menu_key` :111); Menu autofocus; shield swallows scroll (:199) and any mouse-down closes (:200-203); close runs `on_close` + refresh. Escape/pick handled by Menu.
5 Motion: none (no fade, unlike Popover).
6 Variants: `close_on_leave`, `aria_label`, entries (`item/separator/heading`).
7 State ownership: keyed state `(id,"popup-state")` :123 = PopupState{at, bounds Rc<Cell<Bounds>>}; Menu keyed state `(id,"menu")`.
8 Raw gpui: `div()`, `canvas` (target bounds for key-open), `deferred(anchored().position(..))` twice (shield priority 1, menu priority 2, :191-214), `on_mouse_down(Right)`, `on_key_down`, `on_scroll`, `on_any_mouse_down`, `.occlude()`. Shield is hand-made click-outside layer because Menu's `close_on_outside_click` is disabled :176.
9 Shares with: Popover (bounds-capture canvas, anchored/deferred, Escape/outside close), Dropdown (builds Menu with identical option set: autofocus, close_on_outside_click(false), occlude(true), close_on_leave, on_close – compare :172-178 with dropdown.rs:246-256), Menu. Local `Callback` type alias duplicated (popup.rs:35, menu/mod.rs:48, modal.rs:114, popover.rs:141, focus_trap.rs:23).

#### Menu (menu/mod.rs) + MenuItem + MenuEntry
1 Visual: container (`container()` :554): `popover_surface`, radius_md :572, padding spacing_1 :571, min_w = control_height_md*6 :570, font_size_md :574, flex_col. Separator: h border_width, my spacing_1, bg theme.border :578. Heading: px spacing_2, pt spacing_1, font_size_xs, text_secondary :586. Row look in row.rs (below).
2 Parts: entries (Item / Separator / Heading); item parts = gutter (check or icon), label, shortcut, submenu chevron.
3 States: active row (row_hover bg), checked, disabled, destructive, expanded (submenu open), focused (track_focus), hovered (self/sub/row).
4 Behavior: single active row; keyed focus handle (`MenuState.focus`), roving "active" not focus-per-row; autofocus once :436-439; full WAI-ARIA keys in keys.rs; hover opens submenu after `submenu_delay_ms`; `close_on_leave` (timer `check_leave` :363); `close_on_outside_click` via `on_mouse_down_out` except submenu :460-471; `track_pointer`/`pick_on_release` (long-press drag-to-pick) :518-550; submenu nests a Menu with `on_back`.
5 Motion: none visual; only timers via `window.spawn` + background timer (`after` :347) for hover-open and leave grace; typeahead reset 900ms (nav.rs:403).
6 Variants: flags only (autofocus, occlude, close_on_leave, close_on_outside_click, pick_on_release, track_pointer). Row variants: checkbox item, destructive, submenu.
7 State ownership: keyed `(id,"menu-state")` :415 = MenuState{focus, active, open_sub, sub_by_hover, hover_gen, row_hover, sub_hovered, self_hovered, leave_close, typed TypeBuffer, focused, held, bounds Rc<RefCell<Vec<Option<Bounds>>>>} :284. Items/callbacks controlled by caller.
8 Raw gpui: `div().id().role(Menu).track_focus().on_key_down().on_mouse_down_out().on_hover()`, `.occlude()`, `window.spawn`+`timer`. Raw because no shared list/roving base.
9 Shares with: keys/nav step/edge/typeahead logic duplicated in structure/tabs.rs:83 (`step`), data/selection.rs:151 (`step`), controls/slider keys (typeahead grep hit); Dropdown (options -> MenuItems), Popup, SplitButton (menu button); `pub(super)` helpers `pick`, `after`, `check_leave`, `leave_delay`.

#### MenuItem row (menu/row.rs, `item_row`/`row_body`)
1 Visual: row h=row_height_sm :96, px spacing_2 :97, gap spacing_2 :95, radius_sm :98, text color by `row_color`: disabled text_disabled / destructive theme.destructive / popover_foreground :49-57; active bg theme.row_hover :100-102. Gutter width icon_size_md*1.25 :21,63. Shortcut font_size_sm text_secondary :123-124. Marks: CHECK_MARK ✓ :17, SUBMENU_MARK › :19.
2 Parts: bounds canvas, gutter (check | icon | empty), label (flex_1 truncate), shortcut trailing, submenu mark trailing.
3 States: active (bg), disabled (color + aria_disabled, hover ignored :164), checked (aria_toggled, role MenuItemCheckBox :79-83), expanded (aria_expanded when submenu :116). No pressed, no focus-visible ring (focus sits on menu container). No real hover style other than active.
4 Behavior: hover sets active + schedules submenu open (hover_gen guard :178-204); leave closes submenu via `close_if_left` :215; click -> `pick` :206-209. ARIA position/size in set :89-90.
5 Motion: none (no HoverFade/PressScale); delayed timers only.
6 Variants: plain / check / icon / destructive / submenu / shortcut.
7 State ownership: all in parent MenuState (Entity<MenuState>).
8 Raw gpui: `div().id()`, `canvas` to record row bounds (:137; for pointer tracking), `on_hover`, `on_click`, `relative(1.0)`+absolute submenu frame :273-279.
9 Shares with: Dropdown option rows (via Menu); ListRow/select rows elsewhere likely (not read). Hover-delay `after`+generation pattern is also used for Menu `close_on_leave` (mod.rs:363 vs row.rs:215 same "after delay check hovered flags").

#### menu/keys.rs `KeyCtx` (internal, not pub) and menu/nav.rs (internal)
1 Visual: none. 2 Parts: none. 3 States: n/a.
4 Behavior: down/up/home/end/right/left/escape/enter/space (keys.rs:334-366); typeahead with `key_char` ignoring ctrl/alt/platform (:371-392); nav.rs pure fns `step` :406, `edge` :428, `typeahead` :439, `row_under` :450, `TypeBuffer` :463.
5-6 none. 7 State in MenuState. 8 raw: none (handler only). 9 Shares with: tabs.rs `step`, selection.rs `step`; all `pub(super)` so unreachable for other components (candidate for extraction into a shared roving/typeahead helper).

#### Dropdown (dropdown.rs)
1 Visual: trigger_style :224: bg theme.surface, hover surface_hover, pressed surface_active, disabled bg surface_hover + text_disabled; border_width border theme.border, focus-visible border_focused :377; radius_md; font_size_md; text_primary; px spacing_3; gap spacing_2; min_h control_height_md :361; Field look min_w = control_height_md*5 :363; optional max_w :365; chevron ▾ font_size_sm (dim = text_secondary/text_disabled) :42,407-412. Placeholder in text_secondary :405.
2 Parts: optional caption (Button look, :391-398), value cell (`value_cell` :422 — sizes to widest option by invisible zero-height labels, truncate), chevron trailing; Popover + Menu content.
3 States: hover, pressed, focus-visible, disabled, open (`aria_expanded`), selected (checked item in menu :262), placeholder. Not handled: invalid.
4 Behavior: click toggles, Down/Up open :467-473 (Enter/Space from `interactive`/click); trigger is a tab stop (`cx.focus_handle().tab_stop(true)` :282) or caller handle; on pick/close focus returns to trigger :293-297; Escape via Menu/Popover; dismiss via Popover outside click :310-313; `opens` counter gives fresh Menu (autofocus) per opening :198-211; debug_assert on missing name :329.
5 Motion: only through Popover (Presence fade). Trigger: none (no HoverFade/PressScale; uses state style).
6 Variants: `Look::Field` | `Look::Button` (private enum :58; Button set only by `captioned` pub(super)); `Placement`; `max_width`; `disabled_option`.
7 State ownership: selected index controlled (`on_change(index)`); open flag in keyed Entity `(id,"select-state")` :279 = SelectState{open, opens, focus}.
8 Raw gpui: `div()` layouts, value cell trick, `on_click`, `on_key_down` (via `open_on_input`). Uses crate `interactive()` + `Interaction{role ComboBox}` :354 and `StateStyle/apply_state_style`.
9 Shares with: MenuButton (wraps), Popover (wraps), Menu, crate `interactive` with Button/other controls; closing+focus-return closure similar to Modal `dismisser` (modal.rs:236); Menu config block duplicates Popup's (see below).

#### MenuButton (menu_button.rs)
1 Visual: inherits Dropdown Look::Button (same tokens; no min_w :362). 2 Parts: caption + value + chevron. 3 States: as Dropdown. 4 Behavior: as Dropdown. 5 Motion: as Dropdown/Popover. 6 Variants: none of its own.
7 State ownership: controlled selected; `Dropdown` keyed state. 8 Raw gpui: none.
9 Shares with: pure forwarding wrapper of Dropdown; 9 builder methods re-declared one by one (:38-83) — same list as Dropdown :105-185.

#### Modal (modal.rs)
1 Visual: scrim `scrim_surface` (scrim color + optional blur) :271; card `popover_surface`, radius_lg :330, padding spacing_4 :326, gap spacing_3 :325, w_full + max_w = size.width()*metrics.scale (360/480/640) :328, max_h_full. Title font_size_xl text_primary :295; body font_size_md text_secondary gap spacing_2 overflow_y_scroll :298-307; footer flex_row justify_end gap spacing_2 :308-313. Outer pad spacing_4 :270.
2 Parts: scrim root (Occluder), FocusTrap, card with header(title), body(children), footer(actions).
3 States: opacity (fade input), alert vs dialog role :317-321. No others.
4 Behavior: Escape dismiss (root key handler :278-283) and scrim mouse-down dismiss (:275) gated by `DismissPolicy`; card stops mouse-down propagation :333; `claim_focus` focuses initial handle if none inside :220-232 (done every render); Tab cycle through `tab_stops` via FocusTrap; `return_focus` focused before calling `on_dismiss` :242-246. No scroll lock beyond Occluder.
5 Motion: none internal; caller owns `Presence` and passes `.opacity()` :189 (contrast: Popover owns its own).
6 Variants: `ModalSize` {Small, Medium(default), Large} with `width()` :63; `alert(bool)`; `DismissPolicy`/`DismissSource` pub.
7 State ownership: fully controlled (caller draws it while open; host entity). No keyed state.
8 Raw gpui: `div()` parts, `on_mouse_down`, `on_key_down`, flex centering; `Occluder` (crate surface) for full-window hit block; a11y role Dialog/AlertDialog.
9 Shares with: FocusTrap (composes it), Popover (Escape handler, `popover_surface`, Dialog role, dismisser closure w/ focus return), Popup shield (window-wide click-catching layer), Toast/other dialogs not read. Local helper `part(id,name)` :110 duplicates NamedChild builders in toast.rs:109, radio.rs:319, structure/mod.rs:18, settings/rows.rs:77.

#### FocusTrap (focus_trap.rs)
1 Visual: none (flex_col div). 2 Parts: children only.
3 States: `active` flag.
4 Behavior: Tab/Shift-Tab cycles through explicit `FocusHandle` list with wrap (:105-131); stop_propagation on tab; handles "escape" only if `on_escape` set (:106-112); `focus_first/focus_last` methods :84-95; no-op when `active=false` or empty list.
5 Motion: none. 6 Variants: none.
7 State ownership: stateless, controlled (caller supplies handles).
8 Raw gpui: `div().id().on_key_down`. Requires caller to register same handles on children (not automatic; does not query GPUI tab order).
9 Shares with: Modal (only consumer here); Popover/Modal/Menu each separately handle Escape. Tab-cycle logic unlike tabs/radio roving.

##### Group duplications
- Menu construction options `autofocus(true).close_on_leave(..).close_on_outside_click(false).occlude(true).on_close(..)`: popup.rs:172-178 and dropdown.rs:246-256.
- Bounds-capturing canvas `Rc<Cell<Bounds>>` + `canvas(move |b,_,_| capture.set(b), |_,_,_,_|{}).absolute().size_full()`: popover.rs:234-238, popup.rs:139-141 (also row.rs:137-147 with RefCell<Vec>).
- deferred(anchored()...) with window snap margin: popover.rs:263-270, popup.rs:208-214 (and long_press.rs).
- Escape `on_key_down` + `stop_propagation`: popover.rs:248-256, modal.rs:278-283, focus_trap.rs:106-112, menu/keys.rs:355-359.
- Outside-click dismissal: popover.rs:257-261 (mouse_down_out w/ trigger exclusion), menu/mod.rs:460-471 (mouse_down_out), popup.rs:200-203 shield, modal.rs:275 scrim.
- "after delay, read hover flags, act" timer pattern: menu/mod.rs:363-380 `check_leave` and menu/row.rs:215-235 `close_if_left` and row.rs:193-203.
- Close-then-refocus-then-refresh closures: dropdown.rs:293-297, modal.rs:242-247, popup.rs:163-169, popover.rs:334-342 (`dismisser`).
- `type Callback/Dismiss/DismissHandler = Rc<dyn Fn(&mut Window,&mut App)>`: popup.rs:35, menu/mod.rs:48, popover.rs:141, modal.rs:114, focus_trap.rs:23, dropdown.rs:48 (OnPick variant).
- Index stepping with wrap/skip-disabled: menu/nav.rs:13 vs structure/tabs.rs:83, data/selection.rs:151.
- Keyed-state-id and NamedChild builders: modal.rs:110, dropdown.rs:246/259/303 inline.
- MenuButton re-declares Dropdown's builder API (menu_button.rs:38-83 vs dropdown.rs:105-185).
- Disclosure/open state: Dropdown SelectState{open} (dropdown.rs:196), Popup PopupState{at} (popup.rs:116), Popover (controlled open + Presence) — three different open-state models.
- Focus model split: Popover focuses its own surface on open (popover.rs:321), Menu autofocuses on first draw (menu/mod.rs:436), Modal claims focus every render (modal.rs:220) — three strategies.

##### Reusable public helpers/traits/enums
- `Placement` (+`corners()`, `offset()`), `Popovers` group (new/is_open/current/open/close/toggle), `DismissPolicy`(+`allows`), `DismissSource`, `ModalSize`(+`width`), `Tipped` trait (`.tipped(id, msg)`), fn `tooltip()`, `MenuEntry`, `MenuItem`, `FocusTrap`. Exported from overlay/mod.rs.
- Crate-internal (not exported): menu/nav.rs `step/edge/typeahead/row_under/TypeBuffer`; menu `pick/after/check_leave/leave_delay` (pub(super)); dropdown `value_cell` (fixed width to widest option), `chosen`, `opens_list`; popup `origin`, `is_menu_key`. `value_cell` and nav functions are good extraction candidates.
- Used from elsewhere: `Glass::popover_surface/scrim_surface/frost` (surface/glass.rs:47,84), `Occluder`, `Presence/FrameClock/MotionSettings`, `interactive/Interaction`, `StateStyle/apply_state_style`.

##### Misfits
- Tooltip, Popover, Popup, Modal, FocusTrap: no Control/Pressable/Toggleable/Editable/Ranged fit; they are overlay/host wrappers (trigger + floating layer). Would need a distinct "Overlay/Layer" base (deferred+anchored, dismiss policy, focus handling, Presence), not the control bases.
- Tooltip: not focusable, not interactive, GPUI-native hover; should not be a Frame/Control.
- Menu: container with roving active row, typeahead, timers, nested menus; fits "Container" at best, with a separate roving-list behavior. MenuItem rows are Pressable-like but use parent-owned state and have no press/focus-visible states.
- Dropdown/MenuButton trigger: the only Control-like piece (Pressable + Toggleable via expanded; uses `interactive()`); its value cell (width of widest option) is unique. MenuButton is a pure alias of Dropdown `Look::Button`.
- Modal: Frame-like card with header/body/footer but also layer/focus-policy logic; its opacity is driven by caller Presence while Popover owns its Presence (inconsistent).
- FocusTrap: behavior, not a visual component; would be a mixin/behavior on a container.

### Part: Inventory: components/scroll/*, components/list/*

Cites are file:line relative to crates/greece-ui/src/components/. Read-only pass, nothing run.

#### ScrollArea (scroll/scroll_area.rs)
1 Visual: paints nothing itself (:4). Root div relative + overflow_hidden (:394-397), caller style refined in (:403). Viewport size_full, border `focus_ring_width` transparent, border_color `theme.focus_ring` on focus-visible (:440-443). Content box min_w/min_h full, optional pad right/bottom `scrollbar_hit_width` (:306-320). No radius, fill, elevation, typography, size variants.
2 Parts: root > viewport (scroll, focus ring) > content box > children; 0-2 Scrollbar children absolutely placed (:404-414).
3 States: focus-visible only (:443). No disabled (:19). hover only forwarded to bar state (:398-401).
4 Behavior: keys Up/Down/PageUp/PageDown/Space/Home/End vertical, Left/Right/Home/End horizontal, ignored with any modifier (:195-221). Viewport is a tab stop when `keyboard` (:437). Wheel: `consume_wheel` stops propagation so no scroll chaining (:251-268). Optional `WheelNotch` handler on the content box (:271-303, :388-390). No drag, timers, dismiss.
5 Motion: keys glide via SmoothScroll if given, else jump (:215-218). `smooth.tick` each render (:349-351).
6 Variants: axis methods vertical/horizontal/both (:79-97); ScrollbarMode (:106); padding_for_bar (:112); keyboard on/off (:131).
7 State ownership: ScrollHandle caller-owned or use_keyed_state `(id,"handle")` (:339-344). Keyed entities `(id,"v-state")`, `(id,"h-state")` (ScrollbarState, :345-348). Keyed `(id,"wheel-last")` holds Rc<Cell<Point>> (:365-371).
8 Raw gpui: div() x3 (:307, :394, viewport via `interactive(div(),..)` :429); on_scroll x2 (:372, :389) and on_key_down (:379), because no wrapper offers wheel/key scroll; on_hover (:398); track_scroll (:444); overflow_y/x_scroll (:358, :451).
9 Shares with: VirtualList (key->scroll mapping, ScrollKey, `list/virtual_list.rs:129`); Carousel (ScrollKey::horizontal, `list/carousel.rs:169`; owns own ScrollHandle + key_down); Scrollbar/ScrollToTop/SmoothScroll (same offset-sign helpers). `jump`/`scrolled` (:162-169) duplicate `set_scrolled`/`Measure::scrolled` in scrollbar.rs.

#### Scrollbar (scroll/scrollbar.rs)
1 Visual: absolute strip `scrollbar_hit_width` wide (:273-278); track bg `theme.scrollbar_track` x fade opacity (:441); thumb `scrollbar_width` wide, radius thumb_px/2 (:298), bg `scrollbar_thumb`, hover/drag `scrollbar_thumb_hover` (:428-440). Thumb margin (hit-thumb)/2 (:427). No border, elevation, text.
2 Parts: frame(track) > thumb. Drawn empty when no thumb or opacity <= 0.01 (:422-424).
3 States: hover (thumb `.hover`, :300; strip on_hover :448), pressed = drag uses hover colour (:428). No disabled (:19), no focus (not a tab stop :14).
4 Behavior: track press pages toward press unless on thumb (:316-337, stops propagation). Thumb drag via on_drag ScrollbarDrag marker + on_drag_move (:340-360, :388, :452). Mouse up/up_out clear drag (:367-374). Auto-hide timer LINGER 1000 ms (:43, :112-114). Passive mode returns before any handler (:442).
5 Motion: opacity `Springs::gentle` (:84), `FrameClock` (:78), `MotionSettings::from_app` (:414); request_animation_frame while lingering or fading (:417-419). Reduced motion lands at end (test :476).
6 Variants: ScrollbarMode Auto/Always/Passive (:47-55); axis (:214); reserve_corner (:226); label (:232).
7 State ownership: ScrollbarState Entity (fade/hover/drag/last_scrolled/clock), passed in by ScrollArea `.state()` (:244) or `use_keyed_state((id,"state"))` (:403-405). Handle caller-owned.
8 Raw gpui: div().id().role(ScrollBar).aria_*() (:259-271); absolute, occlude (:447), on_mouse_down/up/up_out, on_drag, on_drag_move, cursor_default (:375-388). Reason: no pointer/drag primitive exists in the crate; a11y set by hand (no `interactive()` use).
9 Shares with: ScrollArea (duplicate axis helpers), SmoothScroll (page), thumb.rs (maths). Fade-on-activity pattern (Settling + FrameClock + linger) duplicated nowhere else in this group.

#### ScrollToTop (scroll/scroll_to_top.rs)
1 Visual: none of its own; delegates to `Button` ButtonVariant::Secondary (:80-81). Threshold = rows * `control_height_md` (:74, :134).
2 Parts: a single Button with label Msg (default key `greece-scroll-to-top-label`, :53). Renders `Empty` when not shown (:75-77).
3 States: inherited from Button. Own: shown/hidden by offset (:67-69).
4 Behavior: on_click sets offset.y=0 or smooth.scroll_to(0,0), then window.refresh (:82-89). Position/layer is the caller's (:5-8). Enter/Space from Button.
5 Motion: optional SmoothScroll (:172-175); none itself (no fade-in).
6 Variants: after_rows (:160), label (:166), smooth (:172).
7 State ownership: stateless; handle caller-owned; reads `handle.offset()` every render (:73).
8 Raw gpui: none (ScrollHandle API only).
9 Shares with: jump-to-top logic = ScrollArea `jump` (`scroll_area.rs:162`) and ScrollKey::Start (`thumb.rs:107`).

#### SmoothScroll (scroll/smooth_scroll.rs)
Not an element: Clone handle driving a ScrollHandle with springs. 1 Visual: none. 2 Parts: none. 3 States: `is_animating` (:67). 4 Behavior: scroll_to/scroll_by/page (:72, :88, :102); `tick` per frame (:108); cancels if handle moved by others > EXTERNAL_MOVE 1.5 px (:35, :118-120); dt capped 0.05 s (:29). 5 Motion: two `Sprung` (:38-39), `follow_with(dt, pace, reduce_motion)` (:128-130), request_animation_frame until both resting (:135-139); reduce-motion lands at once. 6 Variants: none. 7 State ownership: Rc<RefCell<State>> inside a Clone handle (:46-49); caller creates once and stores (no keyed state). 8 Raw gpui: none. 9 Shares with: Carousel (jumps, `carousel.rs:29-31` shortcut says it should use it); ScrollArea, Scrollbar and ScrollToTop consume it. Uses `Sprung::new` not `Springs` preset (:54 comment).

#### WheelNotch (scroll/notch.rs)
Pure value type, no UI. 1-3,5,8: none. 4 Behavior: turns `ScrollDelta::Lines` into fixed pixels, sign only (:47-64); Pixels/Pages pass through as None. 6 Variants: `lines(n)` (:31), default 3 lines (:15). 7 State: Copy value, held by ScrollArea `notch` (`scroll_area.rs:49`). 9 Shares with: none.

#### ScrollAnchor (list/scroll_anchor.rs)
1 Visual: none; wraps children in a plain `div()` (:103 = raw 310). 2 Parts: children only. 3 States: none. 4 Behavior: measures own content-space position each prepaint, corrects handle offset by the change, skipped at offset 0 and first frame (:32-37, :110-138). Tab stop none. 5 Motion: request_animation_frame after a correction (:138); known one-frame lag (shortcut, :17-19). 6 Variants: vertical default, `.horizontal()` (:72). 7 State ownership: Element state via `window.with_element_state(id)` holding Option<Pixels> (:123); handle caller-owned. 8 Raw gpui: implements `Element` directly (:84) because it needs prepaint bounds plus offset write; no inspector/source_location. 9 Shares with: Lazy (same hand-written Element + with_element_state + request_animation_frame pattern, `lazy.rs:86-182`).

#### Lazy (list/lazy.rs)
1 Visual: none. Block width full; height = remembered, else placeholder, else 2x `row_height_lg` (:105, :121-125). 2 Parts: built content in a `div().w_full()` (:119) or an empty sized placeholder. 3 States: built/not built (LazyState :27-32). No a11y node (:15-16). 4 Behavior: decides near/far from `window.content_mask().bounds` dilated by margin (:37-39, :146-147); effect next frame. 5 Motion: request_animation_frame when decision changes (:159-162). 6 Variants: placeholder_height (:67), margin (:74). 7 State ownership: `window.with_element_state(id)` LazyState{built,height} (:108, :150). 8 Raw gpui: `Element` impl with request_layout/prepaint/paint (:86-182), `window.request_layout` with a Style copied from a Div (:130, :185-189), `content_mask`. Reason: must skip building content by last-frame geometry. 9 Shares with: ScrollAnchor (Element scaffolding); VirtualList solves the same "build near viewport" differently via gpui `ListState`.

#### VirtualList + VirtualListState (list/virtual_list.rs)
1 Visual: size_full, overflow_hidden, border `border_width` transparent, `focus_ring` border on focus-visible (:220-224). Rows wrapped in `div().w_full()` (:207). No fill/radius/padding/gap.
2 Parts: list container (role list via `list_container`, :220) > gpui `list()` > rows via `list_item(row, kind, stable_id, ix, count)` (:215) giving set position a11y.
3 States: focus-visible (:223). No hover/selected/disabled; row visuals are the caller's.
4 Behavior: one tab stop `.focusable().tab_stop(true)` or caller handle (:232-235). Keys Up/Down row, PageUp/Down viewport-minus-one-row, Home/End; space excluded (:129-131, :135-145, :226-230). Wheel/drag handled by gpui list. No scrollbar built in (`list_state()` exposed for binding, :103).
5 Motion: none.
6 Variants: overscan (default 6 rows :35, :67), row_height (:74), stable_id (:187), focus_handle.
7 State ownership: caller-owned VirtualListState { ListState, row_height, overscan } (:40-45); cloned per render. overscan()/row_height() rebuild ListState and reset scroll (:54-72).
8 Raw gpui: `list()` and ListState (virtualization), div(), on_key_down (:226), focusable/tab_stop. Reason: gpui list element is the engine.
9 Shares with: ScrollArea (ScrollKey mapping plus focus-ring border recipe at `scroll_area.rs:440-443`); Carousel (page-by-fraction maths, ring style). Its page (viewport - row) differs from PAGE_SHARE 0.9 (`thumb.rs:117`) and Carousel 0.8 (`carousel.rs:39`).

#### Carousel (list/carousel.rs)
1 Visual: outer flex row, items_center, gap `spacing_2` (:160-165). Strip flex row, `gap` default `spacing_3`, flex_1 min_w_0, overflow_x_scroll (:134, :139-145). Viewport relative flex_1 (:150-155). No own fill/border/radius/elevation.
2 Parts: [NavButton prev] [viewport: strip + 2 EdgeFade] [NavButton next] (:168-205).
3 States: prev/next disabled when edge reached via `EdgeFade::has_more` (:135-136, :181-191). No selected/expanded.
4 Behavior: Left/Right keys page while focus is inside, stop propagation (:169-176); buttons page on click. Page = 0.8 * viewport width, clamped (:39, :50-57). Role Group + aria label (:162-164). No wheel/drag custom. Forces a redraw until width is measured (:129-131).
5 Motion: none; jumps (shortcut note :29-31). EdgeFade has no animation.
6 Variants: label, gap, handle.
7 State ownership: ScrollHandle caller-owned or `use_keyed_state(id)` (:120-125). No other state.
8 Raw gpui: div() x3, `.id`, `.role`, `.aria_label`, `.accessibility_id`, on_key_down (:169), track_scroll, overflow_x_scroll. Reason: does not use ScrollArea (no Scrollbar wanted, paged offset via `page()` direct set_offset :60-69).
9 Shares with: ScrollArea (keys via `ScrollKey::horizontal`, offset set), SmoothScroll (not adopted), EdgeFade (consumer), Button (NavButton re-implements a round icon button).

#### NavButton (list/carousel.rs, private, struct :200)
1 Visual: flex center, size `control_height_sm`, radius `radius_full`, border `border_width` transparent, text `font_size_lg`, colour `text_primary` / `text_disabled` (:229-256). Hover bg `row_hover`, active bg `row_active`, focus border `focus_ring` (:260-270).
2 Parts: one glyph child (`‹` `›`, :33-34). 3 States: hover, press(active), focus-visible, disabled. 4 Behavior: `interactive()` Role::Button tab stop (:242-262); on_click only if enabled. 5 Motion: none. 6 Variants: none. 7 State: stateless. 8 Raw gpui: div(), hover/active/focus_visible via `interactive()`. 9 Shares with: `Button` / icon button elsewhere in the crate (not in this group); ScrollToTop uses `Button` instead.

#### EdgeFade (list/edge_fade.rs)
1 Visual: absolute strip along one edge, length default `row_height_lg` (:118), colour default `theme.surface` (:119), linear gradient opaque at edge to transparent (:134-138, angle :56-63). No border/radius/text.
2 Parts: one div. Shown only when `scroll` handle says content is hidden past the edge (:120-123, :133-134).
3 States: shown/hidden. No pointer input, no a11y node (:10).
4 Behavior: none (non-interactive). Public `has_more(edge, handle)` with EDGE_EPSILON 0.5 px (:40, :108-110).
5 Motion: none (snaps).
6 Variants: FadeEdge Top/Bottom/Left/Right (:27-34); length, color, scroll.
7 State ownership: stateless; handle caller-owned; reads offset at render.
8 Raw gpui: div().absolute(), `linear_gradient`. Reason: decorative overlay.
9 Shares with: Carousel (uses both the element and `has_more`); Scrollbar (same hidden-past maths as `Measure`/Thumb, not shared).

##### Reusable public helpers/traits/enums
- `WheelNotch` (pub, notch.rs:19), `SmoothScroll` (pub, smooth_scroll.rs:46), `ScrollbarMode` (scrollbar.rs:47), `FadeEdge` (edge_fade.rs:27), `EdgeFade::has_more` (edge_fade.rs:108), `VirtualListState` (virtual_list.rs:40).
- pub(crate): `ScrollKey` (thumb.rs:65; re-exported `scroll/mod.rs:15`; used by VirtualList and Carousel), `PAGE_SHARE` (thumb.rs:117, used by SmoothScroll and Scrollbar), `Thumb`/`drag_target` (thumb.rs:14,49), `ScrollbarState` (scrollbar.rs:72).
- Private but duplicated-worthy: `correction`/`content_position` (scroll_anchor), `paged_offset` (carousel), `near` (lazy), `hidden_past` (edge_fade), `takes_wheel` (scroll_area:227).
- Shared crate helpers used: `interactive()`/`Interaction` (ScrollArea :429, NavButton :242), `list_container`/`list_item` (virtual_list), `MotionSettings`, `Sprung`, `Springs::gentle`, `Settling`, `FrameClock`, `Msg`, `Button`.
- No trait defined in either group.

##### Group duplications
- Offset sign / axis helpers: `scroll_area.rs:162-169` (`jump`, `scrolled`) vs `scrollbar.rs:131-153` (`component`, `set_scrolled`, `Measure::scrolled`) vs `smooth_scroll.rs:77-78` (negated offset) vs `scroll_to_top.rs:84-86`.
- Paging maths 3 ways: `thumb.rs:100-115` PAGE_SHARE 0.9 (ScrollKey::target), `scrollbar.rs:330` (`viewport * PAGE_SHARE * side`, repeats ScrollKey logic), `smooth_scroll.rs:102-104` (page), `virtual_list.rs:135-145` (viewport - row), `carousel.rs:50-57` (0.8 share).
- Clamped set_offset to a target: `scroll_area.rs:293-296` (wheel) vs `carousel.rs:50-69` vs `scrollbar.rs:331` vs `smooth_scroll.rs:77-78`.
- "Hidden past edge" / can-scroll test: `edge_fade.rs:44-53` vs `scroll_area.rs:227-243` (`takes_wheel`) vs `scrollbar.rs` `Thumb::new` max check (`thumb.rs:24`).
- Focus-ring on an outlined box (transparent border swapped to `focus_ring`): `scroll_area.rs:440-443`, `virtual_list.rs:222-224`, `carousel.rs:262-264`.
- Keyed ScrollHandle fallback: `scroll_area.rs:339-344` vs `carousel.rs:120-125`.
- Hand-written Element with `with_element_state` + `request_animation_frame`: `lazy.rs:86-182` vs `scroll_anchor.rs:84-143`.
- Redraw-until-measured (`request_animation_frame` on zero bounds): `carousel.rs:129-131`, also Lazy/ScrollAnchor next-frame effect.
- Keys to scroll: `scroll_area.rs:195-221` vs `virtual_list.rs:226-230` vs `carousel.rs:169-176` all map via ScrollKey but apply separately.

##### Misfits
- SmoothScroll, WheelNotch: not elements; value/handle types. Would not fit any Frame/Control base.
- Lazy, ScrollAnchor: custom `Element` impls with no style, no children API of a Div (Lazy `build` closure); they cannot sit on a Frame/Container base.
- ScrollToTop: thin wrapper of Button that renders Empty; a Pressable base would only add what Button has.
- EdgeFade: decorative, non-interactive overlay (no a11y, no events); Frame-like at most.
- Scrollbar: Ranged-ish (aria min/max/value, drag to set value) but the value is a ScrollHandle offset and has no keyboard (not a tab stop), so a Ranged base with keys and step would not fit. Passive mode drops all input.
- ScrollArea / VirtualList: Containers with focus-visible ring and a tab stop, but with key-scroll instead of press; no Toggleable/Editable/Pressable fit.
- Carousel: a Group container; its NavButton is a Pressable (hover/active/focus/disabled) duplicating Button's recipe.
- Nothing here is checked, selected, expanded, invalid or open.

### Part: Inventory: components/structure/* and components/style.rs
Root: /home/humbe/workplace/wt-integ/crates/greece-ui/src/components. Cites are file:line relative to it (structure files as `structure/x.rs`).
Shared wiring: `interactive()` + `Interaction{id,role,label,disabled,focus,focusable}` (../interactive.rs) sets id, a11y id, role, aria label, focus/tab stop, aria_disabled. `props!()` macro (../interactive.rs:64) generates disabled/aria_label/focus_handle/style builders. `child_id` (structure/mod.rs:17) builds NamedChild ids.

#### StateStyle / ControlState / apply_state_style (style.rs)
1 Visual: none itself; holds 4 `StyleRefinement` layers default/hover/pressed/disabled (style.rs:35-40).
2 Parts: n/a (style data).
3 States: hover, pressed (gpui `.active`), disabled handled in `apply_state_style` (style.rs:167-193). Disabled skips hover/pressed. No focus/selected/invalid layers.
4 Behavior: `resolve(hovered,pressed,disabled)` (113) merges in fixed order; `for_state(ControlState)` (128); `overlay` merges caller overrides per layer (146); `is_empty` (138). `From<StyleRefinement>` = default layer (156).
5 Motion: none.
6 Variants: `ControlState` enum Default/Hover/Pressed/Disabled (11-21). Aliases `base`=default, `hovered`=hover, `active`=pressed (60,71,82).
7 State ownership: stateless value type.
8 Raw gpui: `element.style().refine`, `.hover(..)`, `.active(..)` (171-189), generic over InteractiveElement+Styled+StatefulInteractiveElement.
9 Shares with: used by OptionCard (structure/option_card.rs:28,217) and TabBar (structure/tabs.rs:40,206) in this group; Card, NavBar item, PageDots, SidePanel grip, more_trigger do NOT use it and hand-write hover/active closures instead.

#### Card (structure/card.rs)
1 Visual: `bg(theme.surface)`, border `border_width` in `theme.border` (accent when selected) (card.rs:235-240), radius `radius_md` or `radius_full` if circle (221-225), gap spacing_2, text `font_size_md`; text block padded spacing_3 (195-200); eyebrow xs/secondary (268), title semibold truncated (284), description sm/secondary (304). Tile: `flex_none` + fixed square size (243-252); circle centers content. Hover `surface.blend(row_hover)`, active `blend(row_active)` (344-345). Focus-visible border `border_focused` (183). No elevation/blur.
2 Parts: media (above text, overflow hidden, 191), eyebrow, title, description, action (always, end of title row, 288), collapsed_action (invisible until group hover, 291-298), extra children (201).
3 States: hover, pressed, focus-visible, selected (border + aria_selected 182), skeleton. disabled hardcoded false (card.rs:177), so none. No checked/expanded/invalid/open.
4 Behavior: click only if `on_click` (185); clickable => tab stop + Role::Button, else Role::Group (175,179). Enter/Space via gpui on_click. Mouse down/up/up_out track press (346-357).
5 Motion: `PressScale` (PressStrength::Card, `motion.press_ms`) + `FrameClock` + `MotionSettings` (34, 211-215, 319-327); only when clickable AND tile set (209). Requests a frame each render (324).
6 Variants: tile(Pixels), circle, selected, skeleton. No size enum.
7 State ownership: `window.use_keyed_state((id,"press"), ..)` -> `Entity<PressState>` (card.rs:211). Selected/click controlled by caller.
8 Raw gpui: `div()` surface with `.group()`, `.group_hover` (227,296); `on_mouse_down/up/up_out` (346-356) to drive PressScale (on_click alone lacks down/up); `window.refresh()`.
9 Shares with: OptionCard (selected-border card surface, different tokens: surface_active vs accent border only), InfoCard (same surface/border/radius block), press scale logic could match Button/other PressScale users outside this group. Skeleton bars duplicate a would-be `Skeleton` (comment at card.rs:362 says so).

#### Container (structure/container.rs)
1 Visual: none; `flex` + row/col, takes any `StyleRefinement` via `Styled` (container.rs:48-52, 62-67).
2 Parts: children only (54-58).
3 States: none.
4 Behavior: none, no focus/keys.
5 Motion: none.
6 Variants: `row()`, `column()`, `direction(Axis)` (24-45).
7 State ownership: stateless.
8 Raw gpui: `div().flex()`, `element.style().refine(&self.style)` (62-67) to apply the stored refinement.
9 Shares with: every component that builds `div().flex().flex_col()` by hand (Card 228, InfoCard 159, Tabs 442, NavBar list 252). None use Container.

#### InfoCard (structure/info_card.rs)
1 Visual: `bg(surface)`, border `theme.border`, radius_md, padding spacing_4, gap spacing_2, text md/primary (info_card.rs:80-98 of file, render starts :75; fields at :79-98). Title lg semibold. Fact row: label secondary left, value right, `justify_between`, gap spacing_4, value `min_w_0`.
2 Parts: optional title, list of `Fact{label,value}` (Fact at :22-35; struct InfoCard :39-44).
3 States: default only (read-only; doc line 5).
4 Behavior: none interactive. Role::List with ListItem rows, `aria_position_in_set`/`aria_size_of_set`, label "label: value" (info_card.rs:~80-116).
5 Motion: none.
6 Variants: none. `fact` / `facts` builders.
7 State ownership: stateless.
8 Raw gpui: `div().id().role().aria_label()` directly, not `interactive()` (no focus). Rows use `child_id(id,"fact-N")`.
9 Shares with: Card (same surface recipe: bg surface + border + radius_md + md text), SettingsRow-style label/value rows elsewhere (not in this group).

#### NavBar / NavBarItem / NavBarGroup / nav_bar() (structure/nav_bar.rs)
1 Visual: frame `bg(theme.sidebar)`, `border_r` `sidebar_border`, h_full, overflow hidden; width `w_full` or collapsed rail `icon_size_lg + (spacing_3+spacing_2)*2` (nav_bar.rs:360-384). Item row: min_h `row_height_md`, radius_sm, transparent border, md text; active `bg(sidebar_accent)`+primary text, inactive secondary with hover `row_hover`, active `row_active` (292-329). Expanded px spacing_3 gap spacing_3; collapsed centered px spacing_2. Icon `icon_size_lg`, accent when active else secondary (333-338). Fallback icon: circle `icon_size_md` with initial letter, bg = color alpha 0.18 (225-246).
2 Parts: groups (optional heading) > items (icon, label). Collapsed hides label and headings. Scroll container `ScrollArea` (276).
3 States: hover, pressed (`.active`), focus-visible, selected/active (`aria_selected`). No disabled (false, 308), no expanded on items. Group fold state: see NavGroup.
4 Behavior: click -> `on_activate(id)` (330); Up/Down `arrow_keys` move focus with `focus_next/prev` (315); every item is a tab stop (focusable true), so it is not roving despite docs saying Tab enters bar. Role::Navigation on frame (366).
5 Motion: none (no collapse animation, width jumps).
6 Variants: expanded/collapsed (`collapsed`), grouped via `NavBarItem::group` or `from_groups`, `collapsible_groups`. `group_items` (203-223) groups by label.
7 State ownership: fully controlled: `active`, `collapsed`, `folded_groups`, callbacks `on_activate`, `on_group_toggle`. No keyed state.
8 Raw gpui: `div()` rows via `interactive`; `debug_selector` (test hooks); `on_key_down(arrow_keys)`.
9 Shares with: TabBar (selected pill + hover row_hover/row_active, hand-written again), PageDots/Tabs `focus_next/prev` arrow logic (tabs.rs:284-288); OptionCard (selected styling). Hover/active closures hand-written rather than StateStyle.
Public helpers: `NavBarItem` accessors (id,label,icon,group_label), `nav_bar()` fn (387).

#### NavGroup heading (structure/nav_group.rs; pub(super) only: GroupFold, group_heading, arrow_keys)
1 Visual: flex row, gap spacing_1, px spacing_3, pt spacing_3, pb spacing_1, xs secondary text (nav_group.rs:59-67 in file numbering: `base` at ~:59); hover text -> primary; transparent border, focus border `border_focused`. Chevrons `▾`/`▸` (lines 16-17).
2 Parts: chevron + label (collapsible) or label only.
3 States: hover, focus-visible, expanded (`aria_expanded(!folded)`). No pressed/disabled.
4 Behavior: click -> `on_toggle(index, folded)`; Up/Down via `arrow_keys` (nav_group.rs:37-49); Role::Button tab stop.
5 Motion: none.
6 Variants: plain vs `collapsible`.
7 State ownership: controlled (`GroupFold{collapsible, folded: Vec<usize>, on_toggle}` :23-28).
8 Raw gpui: `on_key_down`, `div()`. ID built with `format!("greece-nav-group-{index}")` (not child_id; not namespaced by bar id).
9 Shares with: `arrow_keys` is used by NavBar items (nav_bar.rs:315); Disclosure/Accordion elsewhere (outside group) for expanded chevron.

#### OptionCard (structure/option_card.rs)
1 Visual: padding spacing_3, gap spacing_1, relative flex-col, radius_md, border_width; default border `border` / selected `accent`, bg `surface` / selected `surface_active`, text primary (option_card.rs:104-119 state_style); hover `surface_hover`, pressed `surface_active`, disabled bg `surface_hover` + text_disabled (120-126). Title md, description sm muted, icon `font_size_xl` (accent if selected), check mark sm at top-right absolute spacing_2 (165-178). Focus-visible border `border_focused` (210).
2 Parts: icon, title, description, selected check mark `✓` (const :35).
3 States: hover, pressed, focus-visible, disabled, selected (aria_toggled). No invalid/open/expanded.
4 Behavior: `on_select()` fires only if not disabled and not selected (219-223); Role::RadioButton, each card its own tab stop, no arrow roving (doc lines 10-12 shortcut). `in_set(pos,size)` -> aria position/size; description -> aria_description.
5 Motion: none.
6 Variants: none (selected/disabled bool).
7 State ownership: controlled (`selected`, `on_select`). Optional caller `FocusHandle`. No keyed state.
8 Raw gpui: `div()` via `interactive`, `.on_click`; `absolute()` for mark.
9 Shares with: RadioGroup radio (semantics), Card (selected border), Checkbox/Switch (`props!()` + StateStyle); `aria_toggled(selected)` is the same as a toggle.

#### PageDots (structure/page_dots.rs)
1 Visual: row gap spacing_1; each dot has padding spacing_1 hit area, radius_full, transparent border (focus border `border_focused`), inner dot height spacing_2 (spacing_1 at window edges), width = spacing_4 when current else height, fill accent / `text_disabled` (page_dots.rs:149-196).
2 Parts: dots only, windowed by `max_visible` (default 7, :33).
3 States: current (aria_selected), focus-visible. hover: none implemented (doc claims hover; no `.hover` in code). No press/disabled.
4 Behavior: roving tab stop: per-slot FocusHandle with `tab_stop(slot==current_slot)` (115-121); key handler on row: arrows/home/end -> `key_target` (47-56), moves focus to landing slot then `on_select(target)`, stop_propagation (133-147); click -> `on_select(page)` (197). Enter/Space via click.
5 Motion: none (dots jump; no pill animation).
6 Variants: `max_visible`.
7 State ownership: current page controlled; focus handles in `window.use_keyed_state((id, "focus-{slot}"), ..)` (:96-106). Keys named `focus-0..`.
8 Raw gpui: `on_key_down` on group, `window.focus`, `FocusHandle::tab_stop`; needed for the sliding window.
9 Shares with: Tabs (roving Left/Right + focus move, tabs.rs:276-291) and RadioGroup/Slider-like key→index logic; `window_range` similar to Tabs `split` (windowing with current kept visible, tabs.rs:96-107). Unlike Tabs uses handle-per-slot roving, Tabs uses `focus_next/prev`.

#### SidePanel / PanelSide (structure/panel.rs)
1 Visual: frame `bg(theme.sidebar)`, h_full, fixed `w(width)`, `flex_none`, relative, primary text, no border (panel.rs:236-255). Grip absolute top/bottom, width `scrollbar_hit_width`, holds a `ResizeHandleStyle` line (`style.line_width`, `style.line`) at the outer edge (203-233). Focus-visible grip bg `border_focused`. Body pads `scrollbar_width` gutter on the grip side if `clear_scrollbar` (168-182).
2 Parts: body (children), grip (line).
3 States: grip focus-visible; hover only cursor `col_resize`. No disabled (resize simply absent without `on_resize`).
4 Behavior: drag: `grip.on_drag(PanelDrag(id))` + root `on_drag_move::<PanelDrag>` computing `dragged_width` (52-64, 278-301); keys Left/Right step `spacing_4` via `keyed_width` (68-82, 258-275); clamp min (default `min_content_width`) / max. Mouse-down on grip stops propagation. Role::Complementary frame, Role::Splitter grip.
5 Motion: none.
6 Variants: `PanelSide::{Left,Right}` (default Left), `clear_scrollbar`.
7 State ownership: width controlled; reports via `on_resize(Pixels)`. Drag identified by `PanelDrag(ElementId)` payload, no keyed state.
8 Raw gpui: `div().on_drag`, `on_drag_move`, `on_key_down`, `on_mouse_down`, `.occlude()`, `cx.new(|_| Empty)` as drag ghost. Required: gpui has no splitter component here.
9 Shares with: `ResizeHandleStyle` from `crate::surface` (shared with other resizable/split surfaces outside this group); Separator also uses Role::Splitter (non-interactive, semantically different: panel grip is focusable).
Public helpers: `PanelSide` enum. `dragged_width`/`keyed_width` are private but unit-tested.

#### Separator / separator() (structure/separator.rs)
1 Visual: `bg(theme.border)`, thickness `border_width`, length default `spacing_6` (separator.rs:70-96), flex_none.
2 Parts: single line.
3 States: none.
4 Behavior: none. Role::Splitter with aria label `greece-separator` (84-85). Not focusable.
5 Motion: none.
6 Variants: `Orientation::{Horizontal,Vertical}` (gpui type), `length`. Default id "greece-separator" (duplicated ids if several used without `with_id`/`id`).
7 State ownership: stateless.
8 Raw gpui: `div().id().accessibility_id()` direct (not `interactive`; no focus needed).
9 Shares with: SidePanel grip line (same themed line idea, different token `ResizeHandleStyle`), any menu/list divider elsewhere; tabs strip `border_b` (tabs.rs:376).
Public helpers: `separator()` (100).

#### TabBar (structure/tabs.rs)
1 Visual: tab: px spacing_3, h `control_height_md`, radius_sm, md text, transparent border; selected text primary else secondary; Segmented selected: `bg(surface)` + `border(theme.border)` (tabs.rs:238-264). Strip Segmented: p spacing_1, radius_md, `bg(surface_hover)` (369-373); Underline: `border_b` `theme.border`, selected tab `border_b` width*2 in accent with radius spacing_0 (207-212, 374-378). Hover `row_hover`, pressed `row_active` (only if not selected). Disabled text_disabled. Focus-visible border `border_focused`. "…" More trigger same size, hover only (295-320).
2 Parts: TabList strip > tabs (label only, no icon/close); optional "More" Popover + Menu holding overflow tabs (340-347, 220-234).
3 States: hover, pressed, focus-visible, selected (aria_selected), disabled. More trigger: hover only, open via `Popovers::is_open`.
4 Behavior: click -> `on_change(index)`; Left/Right choose prev/next enabled via `step()` (83-92), call on_change then `window.focus_prev/next` (276-291), no wrap. Tab stop per tab (not roving; every tab focusable, so Tab moves through all). Automatic activation. Role::Tab / TabList. Overflow: `split()` (96-107) keeps the selected tab in strip.
5 Motion: none (no sliding indicator).
6 Variants: `TabStyle::{Segmented,Underline}`, `max_visible`, per-`Tab.disabled`.
7 State ownership: selected index controlled; `window.use_keyed_state((id,"more"), .., Popovers::new())` (324-327) for More open state.
8 Raw gpui: `div()` + `interactive`, `on_key_down` for arrows; uses overlay `Popover`/`Menu`/`Popovers` for More.
9 Shares with: NavBar (row_hover/row_active, aria_selected, focus_next/prev arrows), PageDots (key→index + windowing), Menu (MenuItem list), RadioGroup-style roving (not using shared code).

#### Tab (structure/tabs.rs)
Data builder only (tabs.rs:56-78): id SharedString, label Msg, disabled. No render. Visual/States/etc: n/a; rendered by TabBar.

#### Tabs (structure/tabs.rs)
1 Visual: wrapper flex-col gap spacing_2 around TabBar + optional panel (tabs.rs:438-461). No own chrome.
2 Parts: TabBar, content panel (Role::TabPanel, label from chosen tab via `greece-tabs-panel` msg).
3 States: delegated to TabBar; panel has none.
4 Behavior: forwards tab/selected/tab_style/max_visible/on_change to TabBar (401-427); only renders content for selected; keeps a `labels` clone for panel label. Tab panel id is the constant "greece-tab-panel" (450): duplicates if two Tabs on a page. Does not forward `aria_label` (TabBar has it, Tabs doesn't).
5 Motion: none.
6 Variants: as TabBar.
7 State ownership: controlled (selected), inherits TabBar keyed state.
8 Raw gpui: `div()` only.
9 Shares with: TabBar (wrapper), any Accordion/Stepper content-by-index component elsewhere.

##### Group duplications
- Selected/active card surface recipe (bg surface, border border/accent, radius_md, text md primary): structure/card.rs:233-242 vs structure/option_card.rs:108-119 vs structure/info_card.rs:70-80 (info_card.rs render body).
- Hover/active row tint hand-written: structure/nav_bar.rs:326-328, structure/tabs.rs:260-261, structure/tabs.rs:308, structure/card.rs:344-345 (only OptionCard/TabBar use StateStyle; structure/option_card.rs:217, structure/tabs.rs:206).
- Focus-visible ring "transparent border + `.focus_visible(border_color(border_focused))`" repeated: card.rs:183, nav_bar.rs:301,314, nav_group.rs:73-80 (in file: `.border(...).border_color(transparent_black())` + focus_visible), option_card.rs:210, page_dots.rs:170-171,185, tabs.rs:205 (every component re-declares).
- Arrow-key focus movement: nav_group.rs:37-49 `arrow_keys` (Up/Down `focus_next/prev`) vs tabs.rs:276-291 (Left/Right `focus_next/prev` after on_change) vs page_dots.rs:133-147 (handle-based) vs panel.rs:267-274 (keys→value).
- Windowing keeping selected visible: page_dots.rs:37-44 `window_range` vs tabs.rs:96-107 `split`.
- Key → next value then clamp then stop_propagation: page_dots.rs:47-56,133-147 vs panel.rs:68-82,267-274 vs tabs.rs:83-92,276-291.
- Controlled callback type alias `Rc<dyn Fn(.., &mut Window, &mut App)>`: card.rs:44, nav_bar.rs:132/248, option_card.rs:38, page_dots.rs:65, panel.rs:84, tabs.rs:80, nav_group.rs:245 (each redefines).
- Selected marker semantics: `aria_selected` (card, navbar, page_dots, tabs) vs `aria_toggled` (option_card) for the same "chosen" idea.
- Flex column/row `div().flex().flex_col()` hand-built everywhere instead of `Container` (container.rs:62-67).
- `accessibility_id(id.to_string())` + `.id()` + `.role()` + `.aria_label()` hand-repeated on non-interactive roots: info_card.rs (render), separator.rs:79-85, panel.rs:213,244, nav_bar.rs:363-367, whereas `interactive()` only covers focusable ones.
- Label fallback `Msg::key(default).resolve()`: card.rs:166-168, info_card.rs:155-158, nav_bar.rs:367, panel.rs:173-176, tabs.rs:357-360.

##### Misfits
- Container: no theme, role, or state; is a pure layout `Styled` wrapper, would be the base Frame itself, not a child of one.
- Separator: non-interactive, non-focusable, but uses Role::Splitter; fits Frame only (not Control/Pressable).
- SidePanel: drag + key resize with min/max, a Ranged-like value (width) but with a drag payload and on_drag_move on the root, not the handle; fits Ranged only loosely (no value display, side-dependent direction).
- PageDots: a roving group of many Pressables with a sliding window and per-slot focus handles; needs a "Group/Roving" base, not a single Pressable.
- TabBar: composite (roving tabs + overflow Popover/Menu); Tab is a Pressable+Toggleable item but the bar owns keys. Tabs is a thin wrapper.
- NavBar: composite list with ScrollArea, groups, disclosure headings; items are Pressable+selected (Toggleable-like) but headings are a separate Disclosure.
- Card: Pressable that is optionally not interactive (Group role); press-scale only with tile; slot-based Frame; fits Frame+Pressable hybrid. Skeleton mode replaces content.
- InfoCard: read-only List; Frame only.
- OptionCard: fits Pressable+Toggleable (radio semantics) cleanly, the best fit; only lacks roving (shortcut noted).
- StateStyle/apply_state_style: a helper, not a component; it is the natural styling base for Pressable but has no focus/selected layers so every component adds those by hand.

##### Reusable public helpers/traits/enums
- `ControlState`, `StateStyle` (new, default/base, hover/hovered, pressed/active, disabled, layers, ordered_layers, resolve, for_state, is_empty, overlay), `apply_state_style` (style.rs; exported via `components::style` / `StateStyle`).
- `Fact` (info_card), `NavBarItem`, `NavBarGroup`, `nav_bar()`, `PanelSide`, `separator()`, `TabStyle`, `Tab`, `TabBar`, `Tabs`, `Container`.
- Crate-private: `interactive`/`Interaction`/`props!` (../interactive.rs), `child_id` (structure/mod.rs:17), `GroupFold`/`group_heading`/`arrow_keys` (nav_group.rs).
- No public trait in this group.

Note: some line cites for info_card.rs and nav_group.rs are approximate (±10 lines); all other cites were read directly from `cat -n` of each file.

### Part: Inventory: feedback, text, settings, data
Root: crates/greece-ui/src/components. Cites are file:line relative to it. Doc-only lines omitted.

##### feedback

#### Badge (feedback/badge.rs)
1 Visual: h=control_height_sm (:96), px=spacing_2 (:95), gap spacing_1 (:94), font_size_xs SEMIBOLD (:97-98). Fill kind color at 0.16 alpha (TINT :23) or `control_quiet` if neutral (:106). Ink = kind color or `text_secondary` (:83). Pill radius_full (:105); flag mode radius_sm + border_width border in ink, no fill (:101-103). No elevation.
2 Parts: optional leading icon (svg or img at icon_size_sm :108-119), text child (:120).
3 States: none (not interactive). No hover/press/focus/disabled.
4 Behavior: none. Role::Label with aria_label = aria_label override or text (:79-88).
5 Motion: none.
6 Variants: kind Option<FeedbackKind> (neutral when None); `flag()` bool (outlined vs filled). No sizes.
7 State ownership: stateless RenderOnce; id only.
8 Raw gpui: div/svg/img; `.accessibility_id`, `.role`, `.aria_label` on div.
9 Shares with: icon svg-vs-img match duplicated in Notice/Toast via `status_mark` (kind.rs:78-89) and Icon (icon.rs:170-176); Badge does its own copy (badge.rs:108-119). Kind color from FeedbackKind like Notice/Toast.

#### EmptyState (feedback/empty_state.rs)
1 Visual: size_full, p=spacing_4, gap spacing_1, centered col (:58-65). Title font_size_lg `text_primary` (:68-69); reason font_size_md `text_secondary` (:74-75). No fill/border/radius.
2 Parts: label (default key greece-empty-state :30), optional reason line.
3 States: none.
4 Behavior: none. Role::Group named by label (:56-57).
5 Motion: none.
6 Variants: none.
7 State ownership: stateless.
8 Raw gpui: div only.
9 Shares with: Table's own empty body (data/table.rs:426-434, flex center + text_secondary) duplicates the idea without using EmptyState.

#### Hint (feedback/hint.rs)
1 Visual: circle size icon_size_md (:53), radius_full, border_width border `border` (:55-56), `text_secondary` glyph "i" at font_size_xs (:57-58, :24). Hover/focus-visible border -> `border_focused` (:69-70). cursor_default.
2 Parts: mark glyph + tooltip (Tooltip::with_id((id,"tip")) :72).
3 States: hover, focus-visible handled (:69-70). Not disabled/press/selected.
4 Behavior: tab stop via `interactive` (focusable: true :66), Role::Note named by tip (:62). Tooltip delay Duration::ZERO (:73). No click.
5 Motion: none of its own (Tooltip internal).
6 Variants: none.
7 State ownership: stateless; Tooltip owns open state.
8 Raw gpui: div wrapped by `interactive()` helper; no raw mouse/key handlers.
9 Shares with: `interactive` + Interaction struct also used by ToastCard dismiss (toast.rs:112-133); Tooltip wrapper also used by ClippedText (clipped_text.rs:147) and Button (controls/button.rs:469).

#### FeedbackKind + status_mark (feedback/kind.rs)
1 Visual: status_mark = icon_size_sm square (:70-77); default dot spacing_2 radius_full bg kind color (:84-87); icon tinted kind color (:80).
2 Parts: enum Info/Success/Warning/Error (:16-26); `color(theme)` -> status_info/success/warning/error (:30-37); `role()` Alert for Warning/Error else Status (:40-45); `announce(&Msg)` -> "Kind: message" via keys greece-status-* (:48-62, pub(crate)); `status_mark(kind, icon, theme) -> Div` (:68, pub(crate)).
3-5 States/Behavior/Motion: none (pure helpers).
6 Variants: the 4 kinds.
7 State ownership: none.
8 Raw gpui: div/svg/img in status_mark.
9 Shares with: used by Notice (notice.rs:79,83,95,99), ToastCard (toast.rs:107,148,160), Badge (badge.rs:82, color only).

#### Notice (feedback/notice.rs)
1 Visual: w_full, px spacing_3 py spacing_2, gap spacing_3 (:89-92), radius_md, border_width border in kind color (:93-95), bg `surface` (:96), text_primary font_size_md (:97-98). No elevation/blur.
2 Parts: leading status_mark, column of optional title (SEMIBOLD :108) + message (:111).
3 States: none (not interactive).
4 Behavior: none. Live-region role from kind (:83), label = announce() (:79,84).
5 Motion: none (no entrance/exit).
6 Variants: kind (Info default), `failed()` alias, `centered` bool (:88,105), custom icon.
7 State ownership: stateless.
8 Raw gpui: div only.
9 Shares with: ToastCard (same mark + title/message column, same role/label logic: toast.rs:160-172 vs notice.rs:99-112; title block identical at notice.rs:106-110 / toast.rs:167-171).

#### Skeleton (feedback/skeleton.rs)
1 Visual: bg `control_quiet` (:110), radius_sm or radius_full if circle (:95-99), h = font_size_md default (:100), w_full default (:105-108). Opacity pulse 1.0..0.45 (PULSE_FLOOR :30, :34-36).
2 Parts: single block.
3 States: none. No role (decorative, doc :8).
4 Behavior: none; loop redraw.
5 Motion: `pulse()` -> `loop_phase` 1400 ms period, 50 ms redraw (:26-28, :38-47); `wave` cosine. Reduced motion = still (ticker.rs:42).
6 Variants: default bar, `width`, `height`, `circle(d)`.
7 State ownership: `window.use_keyed_state((id,"pulse"))` inside loop_phase (ticker.rs:45).
8 Raw gpui: div; timing via window.spawn in ticker.
9 Shares with: Initials (same pulse), Spinner (same loop_phase).

#### Initials (feedback/skeleton.rs)
1 Visual: circle size = control_height_lg default (:160), radius_full, bg `control_quiet`, text `text_secondary`, text size = 0.4*size (:176, :183). Pulsing opacity.
2 Parts: initials text (:178).
3 States: none.
4 Behavior: Role::Image named by name (:166-167).
5 Motion: same `pulse` (:157).
6 Variants: `size(Pixels)`.
7 State ownership: keyed state via loop_phase, key (id,"pulse").
8 Raw gpui: div.
9 Shares with: Avatar fallback (text/avatar.rs) - `initials_of` (skeleton.rs:117-128, max 2, "" for blank) duplicates `initials` (avatar.rs:43-49, "?" for blank) with slightly different algorithms (last-word via next_back vs `.last()`).

#### Spinner (feedback/spinner.rs)
1 Visual: ring of 8 dots (DOTS :24) on div.relative size = control_height_sm default (:110); dot = 0.2*size (:28,111), radius_full, bg `accent` (:127-128); dot opacity trail 1.0..0.2 (:33-37). Optional label text_secondary font_size_md, gap spacing_2 (:139,146-147).
2 Parts: ring, optional label.
3 States: none.
4 Behavior: Role::ProgressIndicator, aria_label default key greece-loading (:113-116,140-141).
5 Motion: `loop_phase` 800 ms turn, redraw per dot step (turn/8) (:100-107). Reduced motion still.
6 Variants: `size`, `show_label`, `label`; constructors `new`, `with_id`, `id`, free fn `spinner()` (:155). Default id "greece-spinner".
7 State ownership: keyed state (id,"turn") via loop_phase.
8 Raw gpui: div absolute-positioned dots (sin/cos layout :119-131), no canvas.
9 Shares with: Skeleton/Initials via ticker.

#### ticker helpers (feedback/ticker.rs, crate-private)
`phase_at` (:15), `wave` (:23), `loop_phase(window,cx,id,period,interval)` (:34): keyed `Clock{start,pending:Option<Task>}` (:27-30,45), honors MotionSettings reduce_motion and pace speed (:41-50), one `window.spawn` timer then `window.refresh()` (:54-61). Not a component; reusable by any looping animation.

#### ToastCard (feedback/toast.rs)
1 Visual: max_w = control_height_md*10 (:154), px spacing_3 py spacing_2, gap spacing_3, radius_md, `.popover_surface(cx)` (Glass; fill/border/blur/elevation from popover layer :158), font_size_md. Dismiss button: control_height_sm square, radius_sm, transparent border_width border, text_secondary, font_size_sm (:118-123).
2 Parts: leading status_mark, column (title SEMIBOLD, message flex_1 min_w_0), optional action Button (Ghost), optional dismiss "✕" (:35, :137).
3 States: dismiss: hover bg `surface_hover` (:134), focus-visible border `border_focused` (:135). No disabled/press styling itself. Action inherits Button states.
4 Behavior: dismiss via on_click handler (:136), tab stops for action + dismiss (interactive focusable :131). Role from kind (:148), label announce(). No timer/auto-dismiss: "timing and stacking belong to ToastStack" (greece-core).
5 Motion: none here (stack owns).
6 Variants: kind, icon, title, action(label, handler), on_dismiss.
7 State ownership: stateless; handlers `Rc<dyn Fn(&ClickEvent,..)>` (:37).
8 Raw gpui: div; `interactive()` wrapper; `transparent_black()`.
9 Shares with: Notice (see above); dismiss button duplicates a small icon-button recipe (Button::bare could do it); Hint uses same `interactive`+`Interaction` recipe; `child_id` closure (:108-109) is the NamedChild idiom repeated in settings/rows.rs:76, slider/lane.rs:109, split_button.rs:166.

##### text

#### Avatar (text/avatar.rs)
1 Visual: size Sm/Md/Lg = control_height_sm/md/lg (:32-38); radius_full or radius_md if square (:98-102); overflow_hidden. Image: ObjectFit::Cover (:118). Fallback: bg `accent`, text `accent_foreground`, font_size_md (:120-122). No border/elevation.
2 Parts: image or initials text.
3 States: none.
4 Behavior: none. Role::Image labelled by name (:108-109).
5 Motion: none.
6 Variants: AvatarSize {Sm,Md,Lg}; `square()`.
7 State ownership: stateless.
8 Raw gpui: div + gpui::img.
9 Shares with: Initials (initials algo), Image/Icon (Role::Image + aria_label + accessibility_id boilerplate), pub fn `initials(name)` (:43) exported.

#### ClippedText (text/clipped_text.rs)
1 Visual: one line, font_size_md (:111), color override or `text_primary` (:138), overflow_hidden, whitespace_nowrap (:135-136); max_w or w_full (:140-143). Fade: spacing_5 wide linear gradient right edge transparent->fade_to (default `surface`) (:99-105, :116,118).
2 Parts: text, canvas fade overlay (absolute size_full :121-130), optional Tooltip with full text (:146-148).
3 States: none on text; tooltip handles hover.
4 Behavior: no role (plain text). Measures text via `window.text_system().shape_line` (:69-83) twice (:115,117, redundant). Tooltip attached only when `max_width` is None or measure > max (:113-115, :146).
5 Motion: none.
6 Variants: `max_width`, `fade_to`, `color`.
7 State ownership: stateless; measure each render.
8 Raw gpui: `canvas` (paint_quad with gradient: needs paint-time bounds to know real line width), `TextRun`/`shape_line` for measurement.
9 Shares with: Tooltip (Hint, Button). Only component with canvas fade; `EdgeFade` (components/list) is a similar fade used by Table (table.rs:443-447) - overlapping concept.

#### Icon (text/icon.rs)
1 Visual: size = Pixels override or IconSize Sm/Md/Lg -> icon_size_sm/md/lg (:33-38,163); color override or `text_primary` (:164). Centered flex_none box size x size.
2 Parts: svg or img.
3 States: none.
4 Behavior: Role::Image, label override or key greece-icon (:165-168,187-188). Default id derived from path (:102-105).
5 Motion: none.
6 Variants: IconSize; `sized`, `size`, `color`, `alt`/`aria_label`; free fn `icon()` (:194).
7 State ownership: stateless.
8 Raw gpui: svg(), img(), div.
9 Shares with: Badge/status_mark svg-or-img match (badge.rs:108, kind.rs:78). `IconSource` enum (:44-49, From impls :51-85) is the shared public icon type (used by Badge, Notice, Toast and others).

#### Image (text/image.rs)
1 Visual: w/h default row_height_lg (:96-97), ObjectFit::Contain default (:37,107). No radius/border/fill.
2 Parts: single img in wrapper div of same size (:109-116).
3 States: none.
4 Behavior: Role::Image, label default key greece-image (:98-101).
5 Motion: none.
6 Variants: width/height/size/object_fit; free fn `image()` (:121); default id "greece-image".
7 State ownership: stateless.
8 Raw gpui: img(), div.
9 Shares with: Icon (same wrapper + role + `with_id`/`id`/`alt`/`aria_label` builder set), Avatar (img Cover).

#### Label (text/label.rs)
1 Visual: LabelSize Xs/Sm/Md/Lg/Xl/Title -> font_size_* (:42-51); color: override > disabled `text_disabled` > faint `text_secondary` > `text_primary` (:164-170); weight NORMAL default, bold/emphasized (SEMIBOLD) (:174).
2 Parts: text only.
3 States: disabled only (color swap :149,165).
4 Behavior: Role::Label named by `spoken` or text (:176,182-183). Default id from text (:72-75).
5 Motion: none.
6 Variants: LabelSize, `size(Pixels)`/`text_size` alias, `faint`, `bold`, `emphasized`, `weight`, `disabled`, `spoken`; free fn `label()` (:192).
7 State ownership: stateless.
8 Raw gpui: div.
9 Shares with: Badge (Role::Label + spoken override pattern, badge.rs:79-88), settings row caption (rows.rs:59-63 hand-rolls label text instead of Label).

##### settings

#### AppearanceSettings + ThemeChoice (settings/appearance.rs) - data, not UI
`AppearanceSettings` (:55) plain value: theme, scale, rounding, row_size, opacity, blur, reduce_motion, motion_pace. `clamped()` (:91) holds scale [MIN_SCALE,MAX_SCALE], opacity [0.2,1], repairs NaN. `theme_for(current, WindowAppearance)` (:107) builds Theme (dark/light, metrics with scale/rounding/row_size, opacity, blur). `apply(cx)` (:135) calls set_theme, set_motion_pace, set_reduce_motion. `ThemeChoice {Light,Dark,System}` (:30) with `ALL`, `key()`. Reusable: theme application helper.

#### AppearanceSettingsPanel (settings/appearance.rs)
1 Visual: flex_col, gap spacing_3 (:195-196). No fill/border of its own; rows supply text styles.
2 Parts: 8 rows in order theme, scale, rounding, row size, opacity, blur, reduce motion, pace (:197-204).
3 States: opacity slider disabled when theme not transparent (rows.rs:247) with hint; scale buttons disabled at min/max (rows.rs:149,157); others pass selected/checked through children.
4 Behavior: controlled; Tab between rows, children own keys (doc :10-11). Role::Group, label key greece-settings-appearance (:192-193). `on_change(AppearanceSettings, w, cx)` (:170) fires with next value; never applies.
5 Motion: none of its own.
6 Variants: none.
7 State ownership: fully controlled (value in, on_change out, :161-166); no keyed state.
8 Raw gpui: div only.
9 Shares with: n/a; it composes TabBar, Slider, Switch, Button, OptionCard.

#### Rows / row() / child() (settings/rows.rs, pub(super))
`Rows{id,v,change,spacing,transparent}` (:28) with builders theme/scale/rounding/size/opacity/blur/reduce/pace (:81-320). `row(id,name,label,control,hint,cx)` (:37-74): Group with aria_label, col gap spacing_1, caption font_size_sm `text_secondary` (:59-62), control, optional hint `text_disabled` font_size_sm (:65-71). `child(id,name)` (:76) = NamedChild id.
Behavior: each builder clones `change` Rc and builds `next = v; next.field = x; change(next,..)` (repeated 8x: :97-102, :115-120, :132-137, :200-205, :227-232, :251-256, :269-274, :287-292, :311-316).
State ownership: none (controlled).
Raw gpui: div for rows, flex row in scale (:140-164).
Shares with: TabBar "option list from enum" pattern repeated 3x (theme :85-103, size :217-233, pace :302-317) each with `position(...)` + `i.min(2)` index mapping. `row()` is a generic labeled-field frame (caption/control/hint) with no shared equivalent found in other components. `child()` duplicates the NamedChild idiom (toast.rs:108, a11y.rs:23).

##### data

#### Table (data/table.rs)
1 Visual: outer `border_width` border `border`, radius_md (:479-481); focus-visible border -> `focus_ring` (:482). Header h=row_height_md, bg `table_head`, fg `table_head_foreground`, font_size_sm, bottom border `table_row_border` (:287-298). Rows h=row_height_md, font_size_md, bg `selection` if selected else transparent (:326), hover `row_hover` (:338), left focus_ring_width border in `table_active_border` on cursor row when table focused (:327,335-336). Cell px spacing_2, min_w scaled (:198-203). Top EdgeFade (FADE_LENGTH 12, color table_head) when scrolled (:442-447). Empty body text_secondary centered (:426-434). Header sort glyph ▲/▼ font_size_xs (:53-54,271).
2 Parts: header row (ColumnHeader cells + sort glyph), virtualized body of Row/Cell, empty message, x-scroller.
3 States: row hover, selected (bg + aria_selected :347-349), cursor, table focus-visible, header sorted, header hover (`surface_hover` :277). No disabled/invalid/expanded.
4 Behavior: single tab stop `track_focus` + `tab_stop(true)` (:475-476). on_key_down (:483) -> TableKey::parse -> `step()` (selection.rs:151): Up/Down/PageUp/PageDown/Home/End move cursor, Shift extends (Multi), Space toggles, Ctrl/Cmd+A select all, Enter activates; `cx.stop_propagation()` (:401). Row click -> `click()` (selection.rs:234): shift range, secondary toggle, double-click activates (:370). Sort header click toggles via SortState::after_click (:280). Virtualized rows by gpui `list` via VirtualListState (:437). Page size from viewport/row_h (:384-387). Horizontal scroll via overflow_x_scroll (:464).
5 Motion: none (EdgeFade static).
6 Variants: SelectionMode {None,Single(default),Multi}; sortable/align/flex columns.
7 State ownership: controlled for sort (`.sort`), selection (`.selection`), data (delegate). `TableState` handle (:65) = VirtualListState + `Rc<Cell<Option<usize>>>` cursor + FocusHandle; caller owns it (TableState::new(cx)), not use_keyed_state. Row count pushed each render (:410).
8 Raw gpui: `list()` (virtualization; bypasses VirtualList to avoid ListItem role :9-12), `div().on_click/.hover/.focusable()` directly, `on_key_down`, `track_focus`, `tab_stop`, `overflow_x_scroll`; no canvas/anchored.
9 Shares with: VirtualList/VirtualListState + EdgeFade (components/list), keyboard cursor model similar to any listbox/tree (cursor+selection; here isolated in data/selection.rs). Header sortable cell duplicates button-like click/hover/focusable without `interactive()`.

#### TableState (data/table.rs:65)
Clone handle: `rows: VirtualListState`, `cursor: Rc<Cell<Option<usize>>>`, `focus: FocusHandle`. API: new(cx), cursor(), set_cursor(row) (also scrolls :87-92), rows(), focus_handle().

#### TableDelegate (data/delegate.rs) - trait
`row_count`, `cell(row,col,window,cx)->AnyElement`, default `row_id` (row index) and `row_label` (None). Seam for data; reusable for any virtualized grid.

#### ColumnSpec / Align / SortDirection / SortState (data/column.rs) - data
ColumnSpec builder: width (default 120), min (48, clamped <= width), flex, sortable, align (:81-141). `Align {Start,Center,End}`, `SortDirection::reversed()`, `SortState::after_click(current, column)` (:65), `min_total()` (pub(crate) :145).

#### Selection / SelectionMode (data/selection.rs) - data
`Selection` = BTreeSet rows + anchor; `none()`, `only()`, `contains()`, `len()`, `is_empty()`, `rows()`; private `toggled`, `ranged`, `all`. Pure `step()`/`click()` rules, `TableKey`, `Grid`, `ClickKeys`, `Step` (pub(crate)). Select-by-index (shortcut noted :11-13). Reusable by any multi-select list, but currently only table uses it.

##### Group duplications
- Initials algorithm: feedback/skeleton.rs:117-128 vs text/avatar.rs:43-49 (different blank handling: "" vs "?").
- SVG-or-Image icon render: feedback/badge.rs:108-119, feedback/kind.rs:78-89, text/icon.rs:170-177.
- Accessibility boilerplate `div().id().accessibility_id(id.to_string()).role().aria_label()` in Badge :84-88, EmptyState :54-57, Notice :81-84, Toast :146-149, Spinner :134-141, Initials :163-167, Avatar :106-109, Icon :180-188, Image :110-115, Label :180-183.
- Constructor set `new / with_id / id / alt / aria_label` repeated: icon.rs:100-157, image.rs:31-90, label.rs:70-101, spinner.rs:50-71.
- Notice vs ToastCard title+message column and status_mark use: notice.rs:99-112 vs toast.rs:160-172; kind/role/announce logic shared via FeedbackKind (good) but layout copied.
- Title-bold child `div().font_weight(SEMIBOLD).child(title.resolve())`: notice.rs:106-110, toast.rs:167-171.
- NamedChild id helper: settings/rows.rs:76-78, toast.rs:108-109 (plus controls/*).
- Settings change closure `if let Some(change)=&change { let mut next=v; next.X=..; change(next,w,cx) }`: rows.rs:97, 115, 132, 200, 227, 251, 269, 287, 311.
- Enum -> TabBar with index mapping: rows.rs:85-103, 217-233, 302-317.
- Empty messaging: EmptyState (empty_state.rs) vs Table empty body (table.rs:426-434).
- Text measure twice per render: clipped_text.rs:113-115 and :117 (redundant).
- Button-like "icon button": toast dismiss (toast.rs:112-137) vs table sortable header (table.rs:276-281) vs Button; each hand-rolls hover + focus-visible.
- Edge fade: ClippedText canvas gradient (clipped_text.rs:99-130) vs EdgeFade (table.rs:443).
- Loop ticking shared correctly in ticker.rs (Spinner, Skeleton, Initials).

##### Misfits (would not fit a shared base)
- Pure data / non-rendering: AppearanceSettings, ColumnSpec, SortState/SortDirection, Align, Selection, SelectionMode, TableDelegate, FeedbackKind, ticker fns. No Frame/Control base applies.
- Static display-only (no interaction): Badge, EmptyState, Notice, Skeleton, Initials, Spinner, Avatar, Icon, Image, Label, ClippedText. Fit a Frame/Container at most; none are Pressable/Toggleable. Spinner and Skeleton need the Ticker/loop_phase motion, not any control base.
- ClippedText: needs `canvas` paint + text measurement + conditional Tooltip wrapper; not a Frame.
- Hint: focusable non-clickable, hover-only tooltip; a Pressable base would add unused press behavior.
- ToastCard: popover-layer card with a nested action Button and dismiss; a Container with a trailing Pressable, but timing/stack lives in greece-core.
- AppearanceSettingsPanel: controlled composite form; `Rows` is a builder struct, not a component; would use a Field/FormRow, not Control.
- Table: composite with own focus model (single tab stop + cursor via Rc<Cell>), virtualization, selection; closest to a Listbox/Selectable collection base, not Pressable/Toggleable/Ranged. Header sortable cell is a Pressable inside it.

##### Reusable public helpers/traits/enums (in these files)
- `FeedbackKind` (+ pub(crate) `announce`, `status_mark`), `IconSource` (+From impls), `IconSize::pixels`, `LabelSize::pixels`, `AvatarSize`, `initials()`, `icon()`, `image()`, `label()`, `spinner()`.
- `TableDelegate` trait, `ColumnSpec`, `Align`, `SortState::after_click`, `SortDirection`, `Selection`, `SelectionMode`, `TableState`.
- `AppearanceSettings::{clamped, theme_for, apply}`, `ThemeChoice`.
- pub(crate): `loop_phase`, `phase_at`, `wave` (ticker.rs); selection `step`/`click`/`TableKey`/`Grid`/`ClickKeys`; `min_total`.

### Part: Inventory: components/interaction, surface, motion, interactive.rs, StateStyle

Root: /home/humbe/workplace/wt-integ/crates/greece-ui/src (all cites relative). Read-only pass, no cargo.
Theme durations (theme/metrics.rs:57-85, `MotionDurations`): hover_ms 120, press_ms 90, enter_ms 180, exit_ms 140, tooltip_delay_ms 500, submenu_delay_ms 50.

---
### Part: A. components/interaction

#### Draggable<T> (components/interaction/drag.rs:126-231)
1 Visual: almost none. `div().flex().items_center().rounded(radius_md)` (:190-193); no fill, border, padding, gap. Optional `Grip` before content.
2 Parts: optional Grip (:194), child (:195). Ghost made at drag start.
3 States: disabled only (returns early without drag/keys, :207; `aria_disabled` via `interactive`). No hover/press/focus-visible styling. Selected/checked/expanded/invalid/open: none.
4 Behavior: gpui `on_drag(payload, ..)` builds a `Ghost` entity (:210-214); `cursor_grab`. Keyboard: Alt+Up/Down calls `on_nudge(-1|1)` and stops propagation (:215-228). Focusable (tab stop) only when `on_nudge` is set (:204). No scroll/timers.
5 Motion: none.
6 Variants: none (`grip(bool)`, `disabled(bool)`).
7 State ownership: stateless RenderOnce. Payload `T` moved into gpui's drag system.
8 Raw gpui: `div()`, `on_drag`, `on_key_down`, `cursor_grab`. Reason: gpui drag API has no wrapper.
9 Shares with: pairs with DropTarget (same `T`). Uses `interactive()` with Swipe, LongPress, WindowButtons. Custom Alt+arrow reorder exists nowhere else (grep `modifiers.alt`).

#### DropTarget<T> (drag.rs:235-354)
1 Visual: root `div().relative()`. Marker: Above/Below = absolute accent bar `focus_ring_width` high at top/bottom (:341-342); Into = absolute inset outline, `radius_md`, border `focus_ring_width` accent, fill `theme.selection` (:343-349). Tokens: accent, selection.
2 Parts: child + marker overlay.
3 States: "drag-over place" (Above/Below/Into/None) only. No disabled, hover, focus. `accepts` predicate gates marker and drop (:311, :320-323).
4 Behavior: `on_drag_move::<T>` computes place via `place_at` (:61-71) and `drop_place` (:44-58); `can_drop`; `on_drop::<T>` takes place, falls back to Into or Below (:326-330). Clears stale state when no active drag (:294-296). Calls `window.refresh()`.
5 Motion: none (marker appears instantly).
6 Variants: `allow_into(bool)`.
7 State ownership: `use_keyed_state((id, "drop-place"))` holding `Option<DropPlace>` (:288-293).
8 Raw gpui: `div().id`, `on_drag_move`, `can_drop`, `on_drop`, absolute children. Reason: gpui drag-drop.
9 Shares with: keyed-state pattern (same as Swipe `"swipe"`, LongPress `"press"`, WindowButtons `"group"`). Marker colors/outline resemble focus ring but hand-coded.

#### Ghost (drag.rs:78-105)
1 Visual: `px spacing_3`, `py spacing_2`, `radius_md`, `popover_surface` (fill+hairline+shadow+blur), `font_size_md`, `popover_foreground`, opacity 0.9 (:95-103).
2 Parts: one label.
3 States: none. 4 Behavior: none; a gpui `Render` entity that follows the pointer. Label resolved once at creation (:86).
5 Motion: none. 6 Variants: none. 7 Ownership: entity created by `cx.new` in `on_drag` (:211).
8 Raw gpui: `div()`. 9 Shares with: Tooltip, Toast, Menu, Popover, Modal all call `popover_surface` (see Surface/Glass).

#### Grip (drag.rs:108-122)
1 Visual: flex center, `px spacing_1`, `text_secondary`, glyph "⠿" (U+283F braille), `cursor_grab`.
2 Parts: glyph. 3 States: none. 4 Behavior: none (decorative; the Draggable root owns the drag). 5 Motion: none. 6 Variants: none.
7 Ownership: unit struct, stateless. 8 Raw gpui: `div()`. 9 Shares with: none.

#### drop_place(fraction, allow_into) -> DropPlace (drag.rs:44) and `DropPlace` enum {Above, Below, Into} (:33)
Pure helper. Thresholds: with `allow_into` <0.25 Above, >0.75 Below, else Into; without, split at 0.5.

#### Swipe (components/interaction/swipe.rs:86-177)
1 Visual: `div().min_w(0)` only. No token styling.
2 Parts: child only.
3 States: none visual. `disabled: false` hard-coded (:143). Not focusable (:145).
4 Behavior: `on_scroll` handler reads `ScrollDelta` (Pixels; Lines/Pages x `LINE_HEIGHT_PX`=16, :37/:151-153) per `TouchPhase`: Started resets+adds, Moved adds, Cancelled resets, Ended adds, classifies, resets, fires `on_swipe(dir)` (:148-174). Threshold = `spacing_6 * 2` (:134, flagged `shortcut:`). No keys by design (doc :15-19).
5 Motion: none.
6 Variants: none. `label()` names the group (default key "greece-interaction-swipe").
7 State ownership: `use_keyed_state((id,"swipe"))` of `SwipeTracker` (:129).
8 Raw gpui: `on_scroll`. Reason: two-finger pan arrives as wheel events.
9 Shares with: Carousel (components/list/carousel.rs) and PageDots/Tabs are the keyboard counterparts (not verified here beyond the doc claim). Keyed-state + `interactive(Role::Group)` wiring same as Draggable/LongPress.

#### SwipeTracker / SwipeDirection (swipe.rs:41-80)
Pub helpers. `add(dx,dy)`, `reset()`, `classify(min_distance) -> Option<SwipeDirection{Left,Right}>`: needs |dx| >= min and |dx| >= 2|dy|.

#### LongPress (components/interaction/long_press.rs:125-303)
1 Visual: `div().relative()` root plus an absolute full-size `canvas` listener (:263, :435-436). Optional menu (overlay `Menu`). No fill/border.
2 Parts: child, hidden listener canvas, optional deferred+anchored `Menu` with items/separators (`MenuEntry`).
3 States: open (menu open) held in state. disabled: hard-coded false (:268). Focusable only when it has a menu (:270) or a caller `focus_handle` (:269). No hover/press styling.
4 Behavior: mouse-down spawns a timer (`window.spawn`, `background_executor().timer(duration)`, :331-341); `PressTracker` with generation counter cancels stale timers (:60-64, :82-86). Slop 8 px (`LONG_PRESS_SLOP`, :48) cancels on move. Touch path via gpui `LongPressEvent` (:388-410). Listens `MouseMoveEvent`/`MouseUpEvent` on window (:414-432) to follow pointer and report release. Menu key / Shift+F10 opens the menu under the target (:276-288, `is_menu_key` :307). Menu: `autofocus`, `track_pointer`, `pick_on_release`, `occlude`, `close_on_outside_click(false)` plus wrapper `on_mouse_down_out` (:460-482). Menu placed with `anchored().position(at + spacing_1).snap_to_window_with_margin(spacing_2)` inside `deferred`.
5 Motion: none. Timer 500 ms (`LONG_PRESS_DURATION`, :46, overridable `duration()`).
6 Variants: none. Callbacks `on_long_press`, `on_drag`, `on_release` (all `Fn(Point, ..)`).
7 State ownership: `use_keyed_state((id,"press"))` of `PressState {tracker, open, pointer, bounds: Rc<Cell<Bounds>>}` (:113-121, :245). Caller may pass `focus_handle`.
8 Raw gpui: `canvas` (to get bounds + register window-level mouse listeners), `window.on_mouse_event`, `window.spawn`, `anchored`, `deferred`, `on_mouse_down_out`, `on_key_down`. Reason: gpui has no long-press element event for mouse; pointer must be tracked outside element bounds while held.
9 Shares with: `is_menu_key` duplicated in components/overlay/popup.rs:111-113 (identical body). Menu overlay assembly (anchored+deferred+Menu+close) repeats Popup (popup.rs:172-198). Timer pattern also in Menu submenu delay (overlay/menu/mod.rs:355).

#### PressTracker, row_at, LONG_PRESS_DURATION, LONG_PRESS_SLOP (long_press.rs:46-107)
Pub helpers. `PressTracker{begin, moved(to,slop), fire(generation), end, held}`. `row_at(rows: &[Bounds<Pixels>], pointer) -> Option<usize>` for callers drawing own rows.

#### WindowButtons (components/interaction/window_controls.rs:44-232)
1 Visual: row `flex_row flex_none items_center` (:180-188). Caption style: `w control_height_lg` x `h control_height_md` (overridable `width()/height()`), border `border_width` transparent, `font_size_md`, `text_primary`; hover `surface_hover`, press `surface_active`; Close hover/press `destructive` + `destructive_foreground` text (:265-295). TrafficLights: row gap+px `spacing_2`; dot `size icon_size_sm`, `radius_full`, fill `warning`/`success`/`destructive`, `font_size_xs`, glyph transparent until group hover then `glyph_ink(dot)` (l=0.2, a=0.9) (:235-262, :298-304). Glyphs: – □ ❐ × (:130-137).
2 Parts: group row, 1-3 buttons (Minimize/Maximize/Close, `buttons()` selects), glyph child.
3 States: hover (`.hover` / `.group_hover`), pressed (`.active`: bg, or opacity 0.7 for dots), focus-visible (`border_focused`). disabled: hard-coded false. Maximized only swaps glyph/label.
4 Behavior: `on_click` -> `on_press(button)` else `default_action` (`minimize_window`/`zoom_window`/`remove_window`, :157-163). Left mouse-down stops propagation so the title bar does not drag (:223). Tab stops each button; Enter/Space via gpui click. `window_control_area` set when `native_areas` (:218-220).
5 Motion: none (instant hover/active).
6 Variants: `WindowButtonStyle{Caption, TrafficLights}` (:32-38).
7 State ownership: `use_keyed_state((id,"group"))` caches the hover group name SharedString (:171-178). Otherwise stateless.
8 Raw gpui: `div()`, `.group()`, `.group_hover`, `.hover/.active/.focus_visible`, `window_control_area`, `debug_selector`. Reason: native title-bar hit areas and group hover.
9 Shares with: hover/active/focus_visible border pattern similar to Button/IconButton (components/controls/button_style.rs) but hand-written instead of `StateStyle`/`apply_state_style`. Interaction wiring uses `interactive()`.

#### Helpers in window_controls.rs: `window_button_glyph(button, maximized) -> &'static str` (:130), `window_button_key(button, maximized) -> &'static str` (:140) (i18n keys greece-window-{minimize,maximize,restore,close}).

#### Tabular / Clock / DurationTotal (components/interaction/format.rs:122-259)
1 Visual: single text `div`: `text_primary` (or `.color()`), `font_size_md` (or `.size()`), OpenType `tnum` feature (`tabular_features`, :64). No border/padding/radius.
2 Parts: one text node.
3 States: none (non-interactive; doc :12-13).
4 Behavior: none. `role(Label)` + `aria_label(spoken)` (`line`, :99-118).
5 Motion: none.
6 Variants: Tabular (free text, `spoken()`; auto id from text, :134-137), Clock (`clock_text`: mm:ss / hh:mm:ss), DurationTotal (`duration_short` Msg: h/min/s).
7 State ownership: stateless RenderOnce.
8 Raw gpui: `div().id().role().aria_label().font_features()`; does not go through `interactive()` (it sets only id/label).
9 Shares with: the three structs duplicate fields `id,color,size` and the `color()/size()` builders (:200-210 vs :241-251). All funnel into shared `line()`.

#### Format helpers (format.rs)
`clock_text(Duration)->String` (:29), `duration_parts(Duration)->(h,m,s)` (:39), `grouped(i64,&str)->String` (:48; caller-supplied separator, `shortcut:` no locale), `duration_short/duration_spoken(Duration)->Msg` (:70/:85; keys `greece-format-duration-{hms,ms,s}` / `greece-format-spoken-*`). `duration_short` and `duration_spoken` are the same function with different key strings (:70-81 vs :85-96).

---
### Part: B. surface/*

#### Glass trait (surface/glass.rs:28-105; blanket `impl<T: Styled> Glass for T`)
Methods (all `fn x(self, cx:&App)->Self`):
- `glass` (:31): border `border_width` `theme.border`; blur on: bg `popover.alpha(layers.glass_fill)` + `backdrop_blur(layers.glass_blur)`; off: `popover.alpha(1.0)`. Used by Button (controls/button.rs:461).
- `popover_surface` (:47): bg `popover_fill(cx)`, `popover_foreground`, border+`theme.border`, shadow offset y 4 (`SHADOW_OFFSET_Y`), blur radius 16 (`SHADOW_BLUR`), color `theme.shadow`, plus `frost`. Used by Toast (feedback/toast.rs:158), Ghost (drag.rs:99), Tooltip (overlay/tooltip.rs:41), Menu (overlay/menu/mod.rs:573), Modal card (overlay/modal.rs:331), Popover (overlay/popover.rs:364).
- `bar_surface` (:69): border color only; blur on: `backdrop_blur(bar_blur)`, `backdrop_saturate(bar_saturation)`, `backdrop_tint(popover.alpha(theme.opacity), bar_fill)`; off: opaque. No external caller found in greece-ui/src.
- `scrim_surface` (:84): bg `theme.scrim` (+ `backdrop_blur(scrim_blur)` when > 0 and blur on). Used by Modal (modal.rs:271).
- `frost` (:96): `backdrop_blur(glass_blur)` when blur on.
States/behavior/motion/ownership: none (pure styling). Only reader of `Theme::blur` besides `blurring()`.
Shares with: `popover_fill` (surface/mod.rs:30) duplicates the blur-off opaque rule that `glass()` (:41) and `bar_surface` (:78) write inline as `popover.alpha(1.0)`.

#### Occluder (surface/occluder.rs:18-56)
1 Visual: none (caller styles via `Styled`). 2 Parts: `Stateful<Div>` with `.occlude()` and children (`ParentElement`).
3 States: none. 4 Behavior: hitbox blocks mouse events; no role, no label (not seen by a11y, :3-5). 5 Motion: none. 6 Variants: none.
7 Ownership: stateless. 8 Raw gpui: `div().id().occlude()`; forwards `Styled`, `InteractiveElement`, `StatefulInteractiveElement`, `ParentElement`.
9 Shares with: raw `.occlude()` also called directly at overlay/popup.rs:198, overlay/menu/mod.rs:456, overlay/popover.rs:360, scroll/scrollbar.rs:447, structure/panel.rs:225. Only Modal uses `Occluder` itself (overlay/modal.rs:262).

#### ResizeHandleStyle (surface/resize_handle.rs:17-33)
Data struct `{line: Hsla, line_width: Pixels}`; `from_theme(&Theme)` reads `theme.resize_handle` and `metrics.border_width`. Not a component. No hover change by design (:13-15). Used by structure/panel.rs:205. Doc claims the shell's region handles use it too (not in this crate).

#### Smooth trait (surface/smooth.rs:18-65; blanket `impl<E: Styled> Smooth for E`)
Builders `smooth, smooth_t, smooth_b, smooth_l, smooth_r, smooth_tl, smooth_tr, smooth_bl, smooth_br (radius: Pixels)` = `rounded_*(r).squircle()`. Non-motion despite the name. Callers inside greece-ui/src: none (only imported in tests/a11y_surface.rs:10 and gallery demos/layers.rs:11). **Name collision** with `motion::Smooth` (layout spring) - both are `pub`.

#### Themed (surface/themed.rs:22-106)
Custom `Element` (not RenderOnce): swaps global `ThemeState` around child `request_layout`, `prepaint`, `paint` via `wearing()` (:91-106, restores or removes global). No id (`id()` None). No visual, state or motion. Deferred elements/tooltips see the window theme (doc :5-7). Callers: gallery only (demos/layers.rs:89); no component.

#### Helpers in surface/mod.rs: `blurring(cx)->bool` (:24), `popover_fill(cx)->Hsla` (:30).

---
### Part: C. Top-level reusable helpers

#### interactive() + Interaction (interactive.rs:13-57; pub(crate))
`Interaction{id, role, label: SharedString, disabled, focus: Option<FocusHandle>, focusable}`. `interactive(Div, Interaction)->Stateful<Div>`: `.id`, `.accessibility_id(id.to_string())`, `.role`, `.aria_label`; `track_focus(handle)` if a handle, else `.focusable().tab_stop(true)` when `focusable && !disabled`; `aria_disabled(true)` if disabled. Click/keys stay in each component. Used by ~24 files (list from grep: button, otp, radio, text_input, toggle, form, slider/lane, hint, toast, drag, long_press, window_controls, swipe, carousel, dropdown, scroll_area, scrollbar, card, tabs, option_card, page_dots, nav_bar, nav_group).

#### props! macro (interactive.rs:64-119; pub(crate))
Generates `disabled`, `aria_label`, `focus_handle`, `style` builders; `props!()` for fields `disabled, aria_label, focus_handle, style: StateStyle`; `props!(delegate field)`. Used by Button, Checkbox, Radio, Switch, Toggle, OtpInput, TextInput, OptionCard. The interaction/* components do not use it (their builders are hand-written: `disabled` on Draggable :166, `label` on Swipe/LongPress/Draggable instead of `aria_label`).

#### StateStyle, ControlState, apply_state_style (components/style.rs:11-193)
- `StateStyle {default, hover, pressed, disabled: StyleRefinement}`; builders `new, default/base, hover/hovered, pressed/active, disabled, layers(4)`; `ordered_layers()`, `resolve(hovered,pressed,disabled)` (refines in order default->hover->pressed->disabled, :113-125), `for_state(ControlState)` (Pressed implies hover, :132), `is_empty()`, `overlay(&StateStyle)`; `From<StyleRefinement>` sets default layer (:156).
- `ControlState{Default, Hover, Pressed, Disabled}`.
- `apply_state_style(element, &StateStyle, disabled) -> E` (:167): refines default; disabled layer replaces hover/active wiring (no hover/active installed when disabled); otherwise installs gpui `.hover()` and `.active()` closures when non-empty. No focus-visible, selected, checked, invalid or open layer in StateStyle.
- Consumers: button, otp, text_input, toggle, dropdown, tabs, option_card (grep). Interaction/* and surface/* do not use it.

#### Motion helpers (motion/*; caller-owned state, advanced by `dt` seconds; all `Clone, Copy`)
Common plumbing: `FrameClock::new()`; `tick(now: Instant)->f32` dt capped at 0.1 s (clock.rs:6,21). `MotionSettings::from_app(&App)` (settings.rs:156). `request_frame_if_needed(&Window, bool)` (motion/mod.rs:60). Internal `Ramp` (ramp.rs, pub(crate)): linear 0..1, separate rise/fall durations, `advance(dt, settings)` step = dt * pace.speed / duration, reduced motion or duration<=0 lands at once; output eased by `ease_out_cubic` (:50-52). Shared by HoverFade, PressScale, Presence.

| Helper | Signature(s) | Duration / tuning | In-crate users |
|---|---|---|---|
| `HoverFade` (hover.rs:21) | `new(duration_ms: u32)`; `set_hovered(bool)`, `hovered()`, `advance(dt,&MotionSettings)`, `request_frame(&Window)`, `resting()`, `amount()->f32`, `fill(Hsla)->Hsla` (alpha x amount) | `metrics.motion.hover_ms` = 120 ms each way, ease_out_cubic | none found outside motion/ |
| `PressScale` (press.rs:42) | `new(PressStrength, duration_ms)`; `set_pressed`, `pressed`, `advance`, `request_frame`, `resting`, `scale()->f32`, `apply<E: Styled>(el, width, height)->E` (w/h x scale + half-lost margin, layout not transform) | `press_ms` = 90 ms; min scale Control 0.97, Card 0.985 (`PressStrength::min_scale`) | Card (structure/card.rs:34,212) |
| `Presence` (presence.rs:35) | `new(present, enter_ms, exit_ms)`; `set_present`, `advance`, `request_frame`, `mounted()`, `opacity()`, `phase()->PresencePhase{Entering,Present,Exiting,Gone}` | `enter_ms` 180 / `exit_ms` 140, ease_out_cubic | Popover (overlay/popover.rs:37,282) |
| `Springs` (springs.rs:24) | `snappy(v)->Settling`, `gentle(v)->Settling`; `Settling{set_target, value, advance(dt,&MotionSettings), resting, request_frame}` | snappy k=400 c=34 (slight overshoot); gentle k=120 c=21.9 (critically damped); threshold 0.002 | Switch thumb (snappy), Scrollbar opacity (gentle) |
| `Cascade` (cascade.rs:20) | `new(count)`, `restart(count)`, `advance`, `resting`, `request_frame`, `progress(i)`, `opacity(i)`, `offset(i)->f32` | stagger 0.04 s, row 0.18 s, total cap 0.6 s, rise 8 px, ease_out_cubic | none found |
| `Flight` + `FlightRect{x,y,width,height}` (flight.rs:39) | `new(FlightRect)`, `fly_to`, `target()`, `rect()`, `advance`, `resting`, `request_frame` | 4 `Sprung`s with default 170/26 | none found |
| `Sprung` / alias `Spring` (spring.rs:18) | `new(value,target)`, `with_config(v,t,stiffness,damping,threshold)`, `with_target/stiffness/damping/threshold`, `set_target`, `snap_to_target`, `resting`, `follow(dt)`, `follow_with(dt,pace,reduce)`, `follow_in(&Window,dt,pace,reduce)`, `request_frame` | DEFAULT_STIFFNESS 170, DEFAULT_DAMPING 26, DEFAULT_THRESHOLD 0.01; analytic damped-oscillator integration (:182-221) | SmoothScroll (scroll/smooth_scroll.rs:25), Flight, Settling, motion::Smooth |
| `motion::Smooth` + `SmoothProperty{Width,Height,Left,Top}` (smooth.rs:31) | `new(prop,v)`, `with_settings`, `width/height/left/top(v)`, `with_target/pace/reduce_motion`, `set_target`, `target`, `value`, `pixels`, `resting`, `follow(dt)->f32`, `follow_with`, `follow_in(&Window,dt)`, `follow_with_in`, `request_frame`, `apply(Div)->Div`; deprecated `LayoutProperty`, `current()` | Sprung default | none found in components |
| `Entrance` / `Exit` (effects.rs:96/257) | `new()`, `with_pace`, `with_settings`, `with_duration`(Entrance), `set_duration`, `with_motion_pace`, `with_reduce_motion`, `set_pace`, `set_reduce_motion`, `progress`, `duration`, `opacity`, `scale`, `translate`, `resting`, `follow(dt)`, `follow_with`, `follow_in(&Window,dt)`, `follow_with_in`, `request_frame`, `apply(Div)->Div` (opacity + `layer_scale` + `layer_translate`) | `MotionPace::duration()`: Slow 500 / Default 250 (`DEFAULT_EFFECT_DURATION`) / Fast 125 ms; smoothstep (3t²-2t³); offset 12 px; min scale 0.96; Exit opacity = 1 - eased | only `crossfade_opacity` (theme/mod.rs:96) |
| `crossfade_opacity(&App, elapsed, duration)->f32` (effects.rs:14) | Entrance curve sampled for theme cross-fade | caller-supplied duration | theme/mod.rs:96 |
| Easing (easing.rs) | `ease_out_cubic`, `ease_in_out_cubic`, `ease_out_expo`, `smoothstep` (all `fn(f32)->f32`, clamp, NaN->0); `CubicBezier::new(x1,y1,x2,y2)` const, `EASE`, `EASE_OUT`, `EASE_IN_OUT`, `ease(t)` (24-step bisect) | n/a | Ramp, Cascade use `ease_out_cubic` |
| `MotionPace{Slow,Default,Fast}` (settings.rs:16) | `speed()` 0.5/1/2, `stiffness_scale()` 0.25/1/4, `damping_scale()` 0.5/1/2, `scale(k,c)`, `duration()`, `duration_secs()` | see Entrance row | settings UI (components/settings/appearance.rs, rows.rs) |
| `ReduceMotion{NoPreference,Reduce}` (settings.rs:82) | `is_active()`, From<bool> both ways; deprecated aliases On/Off/Enabled/Disabled | reduced = land at target at once | everywhere via MotionSettings |
| `MotionSettings{pace, reduce_motion}` (settings.rs:135) | `new`, `from_app(&App)` (also honors `cx.reduce_motion()`), `set_motion_pace(cx,pace)`, `set_reduce_motion(cx, r)` | | Switch, Scrollbar, Popover, Card, Ticker |

Duration summary: hover 120 ms, press 90, enter 180, exit 140 (theme tokens); effects 125/250/500 by pace; cascade 180 ms per row, 40 ms stagger, 600 ms cap; long press 500 ms; tooltip delay 500 ms; submenu delay 50 ms; FrameClock step cap 100 ms.

Components NOT animated by any helper: everything in interaction/*, Button/IconButton hover/press (instant gpui `.hover/.active`, via StateStyle). HoverFade, Cascade, Flight, Exit, Entrance(apply), motion::Smooth are unused by components in this crate.

---
##### Group duplications
1. `is_menu_key` identical: components/interaction/long_press.rs:307-309 and components/overlay/popup.rs:111-113.
2. Menu overlay assembly (`deferred(anchored().position().snap_to_window_with_margin()` wrapping `Menu::new((id,"menu"))` with close-state closure): long_press.rs:441-483 and overlay/popup.rs:172-198 (plus Tabs overlay/tabs.rs:221 builds a Menu too).
3. `duration_short` vs `duration_spoken`: same match on (h>0, m>0) and same three args, only key strings differ (format.rs:70-81, :85-96).
4. `Clock` and `DurationTotal` are field-for-field identical structs with identical `color/size` builders (format.rs:182-210 vs :223-251); `Tabular` shares `color/size` too (:160-169).
5. Opaque fallback `popover.alpha(1.0)`: glass.rs:41, glass.rs:78, surface/mod.rs:35 (the last is `popover_fill`, which glass() does not use).
6. Focus-visible border + hover/active backgrounds written by hand in window_controls.rs:259-261, :289-294 while Buttons use `StateStyle`/`apply_state_style` (style.rs:167).
7. `PressTracker` generation-cancel timer (long_press.rs:60-86, :331-341) is the only timer; Menu submenu delay (overlay/menu/mod.rs:355) re-implements delay+cancel separately (not diffed here).
8. Motion: `HoverFade`, `PressScale`, `Presence` are thin wrappers over `Ramp` with identical method sets (`advance`, `request_frame`, `resting`); `Settling`, `Flight`, `motion::Smooth`, `Entrance/Exit` each repeat `advance/follow`, `resting`, `request_frame` (hover.rs:45-58, press.rs:68-81, presence.rs:57-65, springs.rs:61-75, flight.rs:86-104, smooth.rs:150-193, effects.rs:194-233). `Entrance` and `Exit` duplicate ~90% of their builder surface (effects.rs:100-243 vs :261-~380; Exit lacks `with_duration`/`set_duration`).
9. Card and Popover each own `FrameClock` + `MotionSettings::from_app` + `advance` + `request_frame` boilerplate (card.rs:40-41, popover.rs:219), as do Switch/Scrollbar.

##### Misfits (would not fit a shared base Frame/Container/Control/Pressable/Toggleable/Editable/Ranged)
- Themed (surface/themed.rs): custom `Element` that mutates global theme during layout/paint; no div, no id, no state.
- Occluder: a `Styled`+`InteractiveElement` pass-through wrapper over a div; already is the base "Frame with occlusion", no role.
- Glass, Smooth (surface) and the Glass/Smooth blanket traits: extension traits on any `Styled`, not components.
- ResizeHandleStyle: plain data struct, not an element.
- Ghost: a gpui `Render` entity (not RenderOnce); lives inside gpui's drag layer.
- DropTarget<T>, Draggable<T>: generic over payload type, drive gpui's typed drag system; not Pressable (no click) and target has no disabled state.
- Swipe: gesture recognizer, non-focusable, no visuals, input is scroll-wheel events.
- LongPress: window-level mouse listeners via `canvas`, holds a timer, owns an optional overlay Menu; only partly Pressable (press+hold, no click).
- WindowButtons: a group of three Pressables in two visual styles with native window-control areas; the "traffic lights" style has no background state tokens (fill is a semantic status color), and it has no `disabled`.
- Tabular/Clock/DurationTotal: non-interactive text (Role::Label); not Controls.
- Motion helpers (HoverFade, PressScale, Presence, Cascade, Flight, Springs, Smooth, Entrance, Exit, Sprung, FrameClock): caller-owned animation state, not elements; they hold no layout. PressScale.apply needs the element's natural pixel width/height (layout-driven scale), so it cannot wrap content of unknown size.
- StateStyle lacks focus-visible/selected/checked/invalid/open layers; components that need them (window_controls focus_visible) bypass it.

##### Public helpers/traits/enums (index)
- interaction: `DropPlace`, `drop_place`, `Ghost`, `Grip`, `Draggable`, `DropTarget`, `Swipe`, `SwipeTracker`, `SwipeDirection`, `LongPress`, `PressTracker`, `row_at`, `LONG_PRESS_DURATION` (500 ms), `LONG_PRESS_SLOP` (8.0), `WindowButtons`, `WindowButtonStyle`, `window_button_glyph`, `window_button_key`, `Tabular`, `Clock`, `DurationTotal`, `clock_text`, `duration_parts`, `duration_short`, `duration_spoken`, `grouped` (re-exports at components/interaction/mod.rs:9-18; lines 14-18 not fully printed, check for Swipe/Window exports there).
- surface: `Glass` (trait), `Occluder`, `ResizeHandleStyle`, `Smooth` (trait), `Themed`, `blurring`, `popover_fill`.
- motion (motion/mod.rs:39-55): `Cascade, FrameClock, CubicBezier, ease_in_out_cubic, ease_out_cubic, ease_out_expo, smoothstep, Entrance, Exit, crossfade_opacity, Flight, FlightRect, HoverFade, Presence, PresencePhase, PressScale, PressStrength, DEFAULT_EFFECT_DURATION, MotionPace, MotionSettings, ReduceMotion, set_motion_pace, set_reduce_motion, LayoutProperty (deprecated), Smooth, SmoothProperty, DEFAULT_DAMPING, DEFAULT_STIFFNESS, DEFAULT_THRESHOLD, Spring, Sprung, Settling, Springs, request_frame_if_needed`.
- components/style.rs: `StateStyle`, `ControlState`, `apply_state_style`.
- interactive.rs: `Interaction`, `interactive`, `props!` (all pub(crate)).

Not checked: tests (`motion/tests.rs`), lines of interaction/mod.rs beyond :14, whether gallery/other crates use HoverFade/Cascade/Flight, Carousel/PageDots keyboard claims.

---

## 7. Owner decisions (2027-01-01)

| # | Question | Decision |
|---|----------|----------|
| 1 | Layer for text fields | FieldBox has two variants: `ground` (control_quiet) and `surface` |
| 2 | Focus token | One token |
| 3 | Selected vs toggled | One `Chosen` state; the role picks aria_toggled or aria_selected |
| 4 | Roving focus | Follow WAI-ARIA: composite widgets (Tabs, NavBar, OptionCard group, PageDots, RadioGroup) are one tab stop with arrow keys inside |
| 5 | Motion default | Pressable gains a hover transition by default |
| 6 | Sizes | TextInput, Dropdown, Slider, Switch and Tabs get `Size {Sm, Md, Lg}` like Button |
| 7 | Trait vs macro | A derive (e.g. `#[derive(Control)]`) generates the accessors |
| 8 | Overlay level | Add a parallel `Overlay` level (Floating + Dismiss + Disclosure + focus claim) |
| 9 | Disclosure state | Unify: one controlled `open` with a keyed default |
| 10 | Who animates open/close | Hybrid: the component animates by default (Disclosure + Presence, theme durations); `.transition(..)` / `.presence(..)` let a caller take control. Modal moves to this model |
| 11 | Public API | Blocks are public |
| 12 | greece-core | Blocks live in greece-ui; greece-core uses them (resizer grip, shell middle row) |

Open: a single motion model for all components (how transitions are defined and attached), since 5 and 10 add motion across the library.

## 8. Motion model decisions (2027-01-01)

- Scope: state transitions AND layout transitions (items that move or resize, `Flight`).
- Both easing curves and springs are allowed.
- Motion is themeable: a theme can change durations, curves, springs and turn effects off (e.g. a sober theme with no press scale).
- Content motion is in scope too: components whose content changes should animate it (Carousel slide, Tabs panel change, list insert/remove, value changes like counters), plus ambient motion (Spinner, Skeleton pulse).

Draft shape (to be designed): motion tokens by intent (`hover`, `press`, `state`, `enter`, `exit`, `layout`, `content`, `ambient`) in the theme; a `Transition` block that names what animates and with which token; every `Frame` can carry transitions; each level brings defaults (Pressable: hover + press, Chosen: state, Overlay: enter + exit, scrolling/paging containers: content); the existing `motion/` engine runs them; reduced motion is checked once in the engine.
