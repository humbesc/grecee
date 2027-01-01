# greece-ui: blocks, levels and motion (design for approval)

Status: **APPROVED by the owner (2027-01-01 15:54). Implementation not started; waiting for owner questions.** Design v2, revised after the review in `/tmp/greece-reports/blocks-design-review.md` (B1, B2, M1 to M11, m1 to m10). No code changed. Branch `unestable-dev`, worktree `wt-integ`, 2027-01-01.
The owner decisions on the review are **D13 to D19** (section 1.4). They are binding and override any older sentence in this document.
Inputs: `docs/plans/component-inventory.md` (the evidence, sections 7 and 8 are binding, cited here as **D1 to D12** for section 7 and **M1 to M4** for the four bullets of section 8), `docs/plans/framework-gaps.md` (cited as **G1 to G6** by section), `docs/plans/ui-design-system.md` (cited as **P n.n**).
Cites are `path:line` relative to `crates/`. Paths of the form `greece-ui/src/...` are abbreviated to `ui/...`.

Owner intent, kept as the test for every choice below:

> "define a block Layer which contains property and so on, then a button inherits from that but also a text field ... bottom up from the components we have, the visual things they share, their parts and their behavior and animation and even variants, so to define a card or something we do not need gpui primitives but blocks unless something specific." Motion: "state and layout, curves and springs, motion per theme, and components like carousel should be able to animate."

Reading order: 1 model and decisions, 2 levels (2.9 component table), 3 derive, 4 blocks, 5 state, 6 motion, 7 examples, 8 user impact, 9 migration, 10 risks.

---

## 1. Goal, non-goals, layer model

### 1.1 Goal

A component is written by choosing a level (what it is), filling in its parts, and naming its variants. Look, focus ring, keyboard keys, open/close, and motion come from blocks below it. A new component needs no gpui primitive unless it has something specific (a canvas, a custom `Element`).

Measured starting point (inventory section 0 and 4):

- 30 duplications. The biggest are behavior: next/prev with disabled skip x4 (dup 6), key tables x10, outside click and Escape x6 (dup 12), delayed timer x3 (dup 13), bounds probe x6, focus ring x11 with two tokens (dup 10: 19 `focus_visible` sites, 13 on `border_focused` and 6 on `focus_ring`; `border_focused` has 20 read sites in 17 files in all, see 4.1).
- `Control` exists as a function and a macro, `interactive()` + `props!` (`ui/src/interactive.rs:31`, `:64-117`). 24 files call `interactive()`; 8 use `props!`.
- Motion is not shared: 4 of about 75 components animate (inventory 0.4). `metrics.motion.hover_ms` is read by no component (only the gallery motion demo, `greece-gallery/src/demos/motion.rs:191`).

### 1.2 Non-goals

1. No change to `Msg`, i18n, `Theme` colors, or the width ladder (P 6, 7.1, 7.5).
2. No new crate. Blocks live in `greece-ui` (D11, D12).
3. No rewrite of the editing model (`controls/input/edit.rs`, `keys.rs`). TextInput and OtpInput share a visual box, not a behavior (inventory 3.1 item 1).
4. `Tooltip` stays gpui-native, `Themed`, `Lazy`, `ScrollAnchor`, `Occluder`, `Draggable`/`DropTarget` stay as they are (inventory section 5). `Lazy` and `ScrollAnchor` keep their hand-written `Element` (dup 17 is out of scope here).
5. No animation of things the theme cannot turn off. Every effect has an off switch in the theme (M3).
6. No persistence, no Store changes (G3).

### 1.3 Layer model

Five layers. A layer may use the layers below it and never the ones above (principle P 2, rule 8 and P 2.1.2 rule 7).

| Layer | Name | Holds | Lives in |
|---|---|---|---|
| U0 | gpui | `Div`, `Styled`, `Window`, `App`, `canvas`, `anchored`, `deferred` | external |
| U1 | Foundations | `theme/`, `msg`, `a11y`, `i18n`, `layout/`, `motion/` (engine), `surface/` (`Glass`, `ResizeHandleStyle`), `interactive.rs` | `greece-ui` |
| U2 | Blocks | visual blocks, behavior blocks, and the **levels** (Frame, Container, Control, Pressable, Chosen, Row, FieldBox, Overlay): data structs and traits | `greece-ui/src/blocks/` (new) |
| U3 | Components | one public type per widget: Button, TextInput, Card, Dropdown, Carousel, Menu, Table, ... Built from U2 (and U3 of an earlier group, as today, P 11.5) | `greece-ui/src/components/` |
| U4 | Patterns | compositions that carry app policy: `Form` + `Field`, `AppearanceSettingsPanel`, shell kit, toast host, Confirm dialog | `greece-ui/src/components/{settings,...}` and `greece-core/src/shell/kit/` |

`greece-core` uses U1 to U4 (D12). It already uses `ResizeHandleStyle` (`greece-core/src/shell/resizer.rs:492`). After this work it also uses the `ResizeGrip` block, `TextCell` (shell middle rows, `greece-core/src/shell/kit/modules/content.rs:77`, `kit/spec.rs:30`, G1) and the Overlay level for its own floating parts.
`greece-ui` never imports `greece-core` (P 2 principle 8). Blocks import nothing from `components/`.

Why blocks are not a level of their own inside U2: a block is a thing you use (Layer, Step, Disclosure). A level is a struct plus a trait you inherit (Frame, Control). Both sit in U2 because levels are built from blocks and components are built from both. Inside U2 the order is: visual blocks and behavior blocks (no dependencies on each other), then levels.

```text
U4  patterns      Form+Field, SettingsPanel, shell kit, toast host
U3  components    Button TextInput Card Dropdown Carousel Menu Table ...
U2  levels        Frame > Container            Frame > Control > Pressable > Chosen
                                                                        > Row
                                                           Control > FieldBox
                  Overlay (parallel, owns no look)
U2  blocks        visual:   Layer Shape Size FocusRing RowTint TextCell StatusMark EdgeFade ResizeGrip
                  behavior: KeyIntent+Step Roving Disclosure Dismiss Floating Delay DragValue ScrollMath
                  motion:   Transition Channel Animator (engine stays in U1 motion/)
U1  foundations  theme metrics motion-engine Glass Msg a11y interactive()
U0  gpui
```

New module tree (U2 only; the rest of the crate is unchanged):

```text
ui/src/blocks/
  mod.rs            re-exports, `prelude`
  visual/           layer.rs shape.rs size.rs focus_ring.rs row_tint.rs text_cell.rs status_mark.rs edge_fade.rs resize_grip.rs
  behavior/         key_intent.rs step.rs roving.rs disclosure.rs dismiss.rs floating.rs delay.rs drag_value.rs scroll_math.rs
  motion/           transition.rs channel.rs animator.rs content.rs     (uses U1 `motion/`)
  state.rs          Slot, keyed-state helper, generation
  levels/           frame.rs container.rs control.rs pressable.rs chosen.rs row.rs field_box.rs overlay.rs
```

### 1.4 Owner decisions on the review (D13 to D19)

Binding. Each is designed in the section named. Where an older paragraph disagrees, the decision wins.

| # | Decision | Review | Designed in |
|---|---|---|---|
| D13 | `Control` owns the ONE gpui `on_hover` listener per element. Components subscribe through `Control::on_hover(cb)`, which `ControlData::wire` merges. No component calls gpui `on_hover` on a Control element. Keyboard-suppressed hover is a `Control` setting. The handler gets `&mut App` and updates the `Animator` entity | B1 | 2.5, 6.5, 9.3 |
| D14 | The Tabs cross-fade really happens. `Tabs::content` takes a builder so the old and the new panel are both built during the swap. Breaking change | B2 | 6.8, 8.1 #11 |
| D15 | New token `border_hover` for hover borders (Checkbox, Radio, Switch, TextInput, Hint). `focus_ring` is the one focus token (D2) | M2 | 4.1, 8.1 #9 |
| D16 | The sober theme uses curves only. Springs are clamped everywhere for color, opacity and fill scale: no value past its endpoints | M3 | 6.3, 6.4 |
| D17 | The motion engine and theme (T1, T2), `Roving` (R1) and `Disclosure`, `Dismiss`, `Floating` (O1) move to the earliest phase their dependencies allow. The spike gates only what depends on it | M9 | 9.2 to 9.9 |
| D18 | One table places every public component on a level, with the blocks it uses and its migration phase | M7 | 2.9 |
| D19 | `ButtonSize` is renamed to `Size` now (the branch is unreleased). No alias | M10 | 4.1, 8.1 #3 |

---

## 2. Levels as Rust trait inheritance

### 2.1 Mechanism

Rust has no field inheritance. The model is **nested data plus a supertrait chain**:

- Each level has a data struct that holds its parent's data struct as a field (`PressData { control: ControlData, .. }`, `ControlData { frame: FrameData, .. }`).
- Each level has a trait whose supertrait is the parent's trait. The trait has one required method, the accessor to its data, and many provided methods, the builders.
- A component holds one data struct (the level it sits on) and derives the accessors (section 3). Calling `Button::new(..).disabled(true).layer(Layer::Glass)` resolves `disabled` in `Control` and `layer` in `Frame` through the chain.

This is the smallest thing that works on stable Rust. Inventory 3.1 item 11 states the limit: a trait alone removes no boilerplate, so the derive is part of the design (D7).

Builder names must not collide with gpui traits. `Container` implements `Styled` (`ui/src/components/structure/container.rs:48`) and `ParentElement`, `Occluder` implements `InteractiveElement` (`ui/src/surface/occluder.rs:38`). Reserved, so not used by any block: everything in `Styled` (`w`, `h`, `p*`, `gap`, `bg`, `style`, `rounded*`) and `InteractiveElement` (`id`, `on_*`, `hover`, `active`). The existing `.style(StateStyle)` of `props!` is used only by types that do not implement `Styled` (Button, TextInput and the rest, `interactive.rs:112`). `Container` is the one Frame that is also `Styled`, so it exposes the same thing under the name `states(..)` (section 2.3).

### 2.2 Level table

| Level | Parent | Data struct | Owns |
|---|---|---|---|
| Frame | none | `FrameData` | layer, shape, size, padding, gap, transitions |
| Container | Frame | `ContainerData` | child slots, optional group role and label |
| Control | Frame | `ControlData` | id, role, spoken name, disabled, focus handle, tab stop, focus ring, state layers |
| Pressable | Control | `PressData` | click, Enter/Space, tooltip-as-name, expanded, press feel |
| Chosen | Pressable | `ChosenData` | required `Tri` state, attribute by role, mark slot, position in set, change handler |
| Row | Pressable | `RowData` | `RowTint`, leading, label (`TextCell`), trailing, position in set |
| FieldBox | Control | `FieldData` | `Ground`/`Surface` variant, invalid, prefix, suffix, clear, Field label hookup |
| Overlay | none (parallel, D8) | `OverlayData` | Disclosure, Dismiss, Floating or centered host, focus claim, enter and exit motion |

Deviations from inventory section 3, each with the reason:

1. **`Chosen` is a level for things that are always chosen or not** (Checkbox, Switch, Radio, OptionCard). Things that are only sometimes chosen (Button toggled or selected, Tab, NavBar item, Table row, Card selected) embed the value block `ChosenMark` (section 2.6) and stay `Pressable` or `Row`. Reason: `Button` has `toggled`, `selected` and `expanded` as optional flags (`ui/src/components/controls/button.rs:375-381`), and a required state would be wrong for it. D3 is met either way: one `Tri` state, the role picks `aria_toggled` or `aria_selected`.
2. **`Row` is `Pressable`, not `Chosen`**, for the same reason, and it embeds `ChosenMark`. `NavButton` (the round carousel arrow, `ui/src/components/list/carousel.rs:200-290`) is not a Row. It is an `IconButton` with `Radius::Full` (section 7.5).
3. **`Card` is a `Pressable` that is inert without `on_click`.** No click handler means no tab stop, no hover layer and no press feel. This matches today (tab stop only if clickable, inventory 1.3).
4. **`Overlay` is not a `Frame`.** The host draws nothing. The surface it hosts is a `Container` on `Layer::Popover`.

### 2.3 Frame

```rust
// blocks/levels/frame.rs
#[derive(Clone, Debug, Default)]
pub struct FrameData {
    pub layer: Layer,               // which surface recipe (section 4.1)
    pub shape: Shape,               // radius + border width
    pub size: Size,                 // Sm | Md | Lg (D6)
    pub pad: Option<Spacing>,       // None = the level's default
    pub gap: Option<Spacing>,
    pub transitions: Transitions,   // section 6; carried by every Frame
}

pub trait Frame: Sized {
    fn frame_mut(&mut self) -> &mut FrameData;

    fn layer(mut self, layer: Layer) -> Self { self.frame_mut().layer = layer; self }
    fn shape(mut self, shape: Shape) -> Self { self.frame_mut().shape = shape; self }
    fn radius(mut self, radius: Radius) -> Self { self.frame_mut().shape.radius = radius; self }
    fn size(mut self, size: Size) -> Self { self.frame_mut().size = size; self }
    fn pad(mut self, pad: Spacing) -> Self { self.frame_mut().pad = Some(pad); self }
    fn spacing(mut self, gap: Spacing) -> Self { self.frame_mut().gap = Some(gap); self }
    /// Take over one motion intent for this component (section 6.6).
    fn transition(mut self, intent: Intent, motion: Motion) -> Self {
        self.frame_mut().transitions.set(intent, motion); self
    }
    /// Turn every transition of this component off.
    fn still(mut self) -> Self { self.frame_mut().transitions = Transitions::none(); self }
}

impl FrameData {
    /// The one place that turns layer + shape + size + spacing into style.
    pub fn paint<E: Styled>(&self, el: E, theme: &Theme, cx: &App) -> E { /* Layer::paint, Shape::apply, pad, gap */ }
}
```

`Spacing` is `enum Spacing { S1, S2, S3, S4 }` and maps to `metrics.spacing_1..4` (`ui/src/theme/metrics.rs`). `gap` is named `spacing` because `Styled::gap` exists.

Frame is where variants attach to visuals. A variant is a data table that returns a `Layer` and a `StateStyle`. `ButtonVariant` is exactly that today (`ui/src/components/controls/button_style.rs:137-202`), so it stays, and its `resolve_style` feeds `ControlData.states` (section 2.4). `Layer` is the coarse choice (which family of tokens), the variant is the fine choice (which color in the family).

### 2.4 Container

```rust
pub struct ContainerData {
    pub frame: FrameData,
    pub role: Option<Role>,          // Group / Region, None = presentational
    pub label: Option<Msg>,
    pub id: Option<ElementId>,
}
pub trait Container: Frame {
    fn container_mut(&mut self) -> &mut ContainerData;
    fn role(mut self, role: Role) -> Self { .. }
    fn label(mut self, label: impl Into<Msg>) -> Self { .. }
    fn states(self, s: impl Into<StateStyle>) -> Self where Self: Sized { .. }   // only on Styled-free types
}
impl ContainerData {
    /// Root div: FrameData::paint + (role, label, id when given).
    pub fn root(&self, theme: &Theme, cx: &App) -> Div { .. }
}
```

Users (inventory 3): Card body (through Pressable), InfoCard, Panel, Modal card, Menu box, Notice, Toast card, EmptyState, Kbd, Badge. The existing `components::structure::Container` (a plain row/column, `ui/src/components/structure/container.rs`) keeps its name as a component and implements the trait; the trait is imported as `blocks::levels::Container` and the name clash is handled by the prelude (open question 4).

### 2.5 Control

```rust
pub struct ControlData {
    pub frame: FrameData,
    pub id: ElementId,                      // stable; children get `child_id(&id, "part")`
    pub role: Role,
    pub name: Option<Msg>,                  // aria label from a message (P 2 principle 4)
    pub disabled: bool,
    pub focus: Option<FocusHandle>,         // caller-owned
    pub own_focus: bool,                    // create a keyed one (dup 3)
    pub tab_stop: TabStop,
    pub states: StateStyle,                 // caller overlay on top of the variant
    pub ring: bool,                         // FocusRing on; default true
    pub hover: Vec<HoverCb>,                // D13: subscribers of the one hover listener
    pub hover_mode: HoverMode,              // D13: keyboard-suppressed or not
}

/// `Fn(hovered, window, app)`. Same shape as the callback Menu already uses (`overlay/menu/mod.rs:50`).
pub type HoverCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;
/// Maps to gpui `HoverListenerMode` (`interactivity.rs:1824`).
pub enum HoverMode {
    Pointer,      // default: gpui `InputModalityAware`. Keyboard input suppresses hover until the next mouse move
    Always,       // gpui `InputModalityIndependent`. Hit-test hover even after keyboard input
}

pub enum TabStop { Own, Roving { index: usize }, Skip }

pub trait Control: Frame {
    fn control_mut(&mut self) -> &mut ControlData;

    fn disabled(mut self, disabled: bool) -> Self { self.control_mut().disabled = disabled; self }
    fn aria_label(mut self, label: impl Into<Msg>) -> Self { self.control_mut().name = Some(label.into()); self }
    fn focus_handle(mut self, handle: &FocusHandle) -> Self { self.control_mut().focus = Some(handle.clone()); self }
    fn style(mut self, style: impl Into<StateStyle>) -> Self { self.control_mut().states = style.into(); self }
    fn tab_stop(mut self, stop: TabStop) -> Self { self.control_mut().tab_stop = stop; self }
    /// D13: subscribe to hover. Many subscribers are allowed; `wire` installs one gpui listener that calls all of them.
    fn on_hover(mut self, cb: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self { self.control_mut().hover.push(Rc::new(cb)); self }
    /// D13: keep reporting hover after keyboard input (Menu rows need it so a submenu closes when the pointer leaves).
    fn hover_always(mut self) -> Self { self.control_mut().hover_mode = HoverMode::Always; self }
}

impl ControlData {
    /// id, accessibility id, role, name, focus or tab stop, aria_disabled, FocusRing,
    /// state layers, hover and press transitions. Calls `interactive()` (U1) inside.
    /// `&mut App` because it creates or updates the keyed `Animator` entity (m3).
    pub fn wire(&mut self, base: Div, window: &mut Window, cx: &mut App) -> Stateful<Div>;
    pub fn child_id(&self, part: &'static str) -> ElementId;
}
```

The four builders `disabled`, `aria_label`, `focus_handle`, `style` are exactly the four `props!()` generates (`ui/src/interactive.rs:64-117`), so moving a component from `props!` to `Control` changes no call site that has the trait in scope.

`wire` is `interactive()` (`interactive.rs:31`) plus what components add by hand around it: focus-visible ring (dup 10), `apply_state_style` (`ui/src/components/style.rs:167-193`), transitions. `interactive()` stays as the internal primitive, `pub(crate)`.

**One hover listener (D13, review B1).** gpui allows one `on_hover` per element: `Interactivity::on_hover` has `debug_assert!(self.hover_listener.is_none(), "calling on_hover more than once on the same element is not supported")` (`gpui/src/elements/interactivity.rs:744`, rev 2fb8c01). Today `.on_hover` is called directly in `overlay/menu/row.rs:163,255`, `overlay/menu/mod.rs:477`, `scroll/scroll_area.rs:398` and `scroll/scrollbar.rs:448`. The rule:

1. On an element that `ControlData::wire` wires (every Control, so every Pressable, Chosen, Row, FieldBox), only `wire` calls gpui `on_hover`. It installs exactly one closure that (a) updates the `Animator` for `Intent::Hover` when the component animates, then (b) calls each `HoverCb` of `ControlData.hover` in subscription order. It also sets `hover_listener_mode` from `hover_mode`. If any subscriber asked for `Always`, the element is `Always`.
2. A component never calls gpui `on_hover` on a Control element. It calls `.on_hover(cb)` of the `Control` trait. The Menu row (`row.rs:163`) and its submenu trigger (`row.rs:255`) become `Row` subscribers. The hover callback type is the one `menu/mod.rs:50` already has, so the call sites change by one word.
3. Elements that are not Controls (the Menu list box `menu/mod.rs:477`, the `ScrollArea` root `scroll_area.rs:398`, the `Scrollbar` root `scrollbar.rs:448`) are not wired by `wire`, so they keep calling gpui `on_hover` once. If one of them later becomes a Control it moves to rule 2. `ScrollArea` takes focus but is not wired by `wire` in phase 1 (4.1 only reads `focus_ring` from `FocusRing`), so its hover is unchanged.
4. Keyboard-suppressed hover: default `HoverMode::Pointer` is gpui's `InputModalityAware`, so a key press clears hover until the mouse moves, exactly like the native `.hover()` style it replaces. The animator therefore follows the same hit test as today and fades out on a key press. `Always` is the opt-in for a component that must keep the pointer state (Menu rows, submenu timers). The spike (9.3) checks both modes.
5. `&mut App`: the listener receives `&mut App`. The closure owns a clone of the `Entity<Animator>` made in `wire` (render, where `use_keyed_state` is legal, section 5 rule 4) and does `animator.update(cx, |a, _| a.set(Intent::Hover, target)); window.request_animation_frame();`. `window.request_animation_frame()` is the call behind `request_frame_if_needed` (`motion/mod.rs:60`).
6. Test: a gpui test for every Control-level component with one subscriber and the animator on, in a debug build, that render does not trip the `debug_assert` (Menu row with a submenu is the case that would).

Owned focus (`own_focus`) replaces dup 3: the same `use_keyed_state((id, "focus"), ..)` plus `is_focused && !disabled` in TextInput (`text_input.rs:330-335`), OtpInput (`otp.rs:186-192`), Dropdown, RadioGroup, PageDots, Slider, Table (7 users, inventory 2.3).

Tab stop per D4 (section 4.3): `Own` is a normal tab stop. `Roving { index }` means "a Roving block decides whether I am the one tab stop". `Skip` is a part that never takes focus (`Interaction.focusable: false`, `interactive.rs:24-26`).

### 2.6 Pressable, Chosen, Row

```rust
pub struct PressData {
    pub control: ControlData,
    pub on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
    pub tooltip: Option<Msg>,               // also the accessible name of icon-only controls
    pub expanded: Option<bool>,             // aria_expanded for triggers
    pub scale: Option<PressStrength>,       // press feel, None = theme decides (section 6.4)
}
pub trait Pressable: Control {
    fn press_mut(&mut self) -> &mut PressData;
    fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { .. }
    fn tooltip(mut self, tip: impl Into<Msg>) -> Self { .. }
    fn expanded(mut self, open: bool) -> Self { .. }
    fn press_scale(mut self, s: PressStrength) -> Self { .. }
}
impl PressData {
    /// ControlData::wire + click (blocked when disabled, button.rs:384-388) + tooltip wrapper
    /// (button.rs:466-475). No handler: no tab stop, no hover layer (inert, used by Card).
    pub fn root(&mut self, base: Div, window: &mut Window, cx: &mut App) -> AnyElement;
}
```

The `Handler` alias that 13 files redeclare (inventory 2.2) becomes `blocks::Callback<A>` (`type Callback<A> = Rc<dyn Fn(A, &mut Window, &mut App)>`) and `on_click` uses it.

```rust
// ChosenMark: the value block. One state, the role picks the attribute (D3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tri { #[default] Off, On, Mixed }

pub struct ChosenMark { pub state: Tri, pub semantics: Semantics }
pub enum Semantics { Toggle, Select }                 // aria_toggled vs aria_selected
impl Semantics { pub fn of(role: Role) -> Self }      // CheckBox, Switch, RadioButton, MenuItemCheckBox -> Toggle
impl ChosenMark { pub fn wire<E: InteractiveElement>(&self, el: E) -> E }   // sets the one attribute

pub struct ChosenData { pub press: PressData, pub mark: ChosenMark, pub position: Option<(usize, usize)>,
                        pub on_change: Option<Callback<Tri>> }
pub trait Chosen: Pressable {
    fn chosen_mut(&mut self) -> &mut ChosenData;
    fn chosen(mut self, on: bool) -> Self { .. }
    fn mixed(mut self) -> Self { .. }
    fn position(mut self, index: usize, of: usize) -> Self { .. }     // dup: SetPosition x5
    fn on_change(mut self, f: impl Fn(Tri, &mut Window, &mut App) + 'static) -> Self { .. }
}
```

Today `Toggle` (private, `ui/src/components/controls/toggle.rs:24-35`) is the proto-Chosen; it holds `Toggled`, `position`, `label`, `on_change`. Checkbox, Switch, Radio become Chosen components that only supply their mark part (box+glyph, track+thumb, ring+dot). Dup 8 (the same `StateStyle` chain in `checkbox.rs:102-109`, `switch.rs:133-139`, `radio.rs:100-106`) is gone because the state layers come from `ChosenData` once.

```rust
pub struct RowData { pub press: PressData, pub mark: Option<ChosenMark>, pub active: bool,
                     pub leading: Option<AnyElement>, pub label: Msg, pub trailing: Option<AnyElement>,
                     pub position: Option<(usize, usize)> }
pub trait Row: Pressable { fn row_mut(&mut self) -> &mut RowData; fn leading(..); fn label(..); fn trailing(..);
                           fn selected(mut self, on: bool) -> Self; fn active(mut self, on: bool) -> Self; }
```

Row paints `RowTint` (section 4.1) and lays out the three cells with `TextCell` for the label. Users: NavBar item, Tab, Menu row, Table row, NavGroup heading (5 to 6 hand-written tints, dup 11).

### 2.7 FieldBox

```rust
pub enum FieldVariant { Ground, Surface }            // D1: control_quiet or surface
pub struct FieldData { pub control: ControlData, pub variant: FieldVariant, pub invalid: bool,
                       pub prefix: Option<AnyElement>, pub suffix: Option<AnyElement>,
                       pub clearable: bool, pub named_by_field: Option<Msg> }
pub trait FieldBox: Control {
    fn field_mut(&mut self) -> &mut FieldData;
    fn variant(mut self, v: FieldVariant) -> Self { .. }
    fn invalid(mut self, on: bool) -> Self { .. }
    fn prefix(..); fn suffix(..);
}
impl FieldData {
    /// Layer (Ground or Surface), Shape, Size height, invalid ? destructive : border,
    /// disabled fill, focus = FocusRing. Returns the wired root.
    pub fn box_(&mut self, window: &mut Window, cx: &mut App) -> Stateful<Div>;
}
```

Removes dups 3, 4 and 5: the `invalid ? destructive : border` recipe (`text_input.rs:258-280`, `otp.rs:133-151`), keyed focus and the body of `FieldControl::named_by_field` (`text_input.rs:499-505`, `otp.rs:275-281`).

Defaults (D1): TextInput and OtpInput `Ground` (this is what P 7.3 says; the code uses `surface` today, inventory 3.1 item 5, so this is a visible change, 8.2 #4, phase 4). Dropdown in Field look `Surface` (as today).

### 2.8 Overlay

```rust
pub struct OverlayData {
    pub id: ElementId,
    pub disclosure: Disclosure,          // one controlled `open` + keyed default (D9)
    pub dismiss: Dismiss,                // Esc, outside click, shield
    pub host: Host,                      // Anchored(Floating) | Centered { scrim: bool }
    pub focus: FocusClaim,               // where focus goes on open; return on close
    pub presence: PresenceOwner,         // Owned (default) | Caller(Presence)  (D10)
    pub transitions: Transitions,        // Enter, Exit defaults
    pub surface: Layer,                  // Popover by default, Scrim + Popover for Modal
    pub label: Option<Msg>,
}
pub enum FocusClaim { Surface, FirstItem, Handle(FocusHandle), Keep }   // popover.rs:321, menu/mod.rs:436, modal.rs:220
pub trait Overlay: Sized {
    fn overlay_mut(&mut self) -> &mut OverlayData;
    fn open(mut self, open: bool) -> Self;                  // controlled (D9)
    fn default_open(mut self, open: bool) -> Self;          // keyed default
    fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self;
    fn on_dismiss(mut self, f: impl Fn(DismissSource, &mut Window, &mut App) + 'static) -> Self;
    fn placement(mut self, p: Placement) -> Self;
    fn focus_claim(mut self, c: FocusClaim) -> Self;
    fn presence(mut self, p: &Presence) -> Self;            // caller owns mount + fade (D10)
    /// M11: the Enter and Exit specs of the hosted surface. `Frame::transition` never touches these.
    fn enter(mut self, motion: Motion) -> Self;
    fn exit(mut self, motion: Motion) -> Self;
    /// M11: turn Enter and Exit off for the surface. (`Frame::still` only stops the trigger box.)
    fn surface_still(mut self) -> Self;
}
impl OverlayData {
    /// Trigger + (when mounted) the surface, wrapped in deferred/anchored, Dismiss,
    /// FocusClaim, Presence. Returns the element to render.
    pub fn host(&mut self, trigger: Option<AnyElement>, surface: AnyElement,
                window: &mut Window, cx: &mut App) -> AnyElement;
    pub fn state(&self, window: &mut Window, cx: &mut App) -> DisclosureHandle;   // open/close/toggle from handlers
}
```

`DismissSource` already exists (`ui/src/components/overlay/modal.rs:74`, the enum; `:101` is `DismissPolicy::allows`), it is reused and moves to `blocks/behavior/dismiss.rs` (old path keeps a re-export until phase 7, 8.1 #13).
`host` is today's `Popover::render` (`popover.rs` around `:225-275`), `Popup` (`popup.rs:172-214`), `LongPress` menu (`long_press.rs:441-483`), the popup half of `Dropdown` (`dropdown.rs:246-256`) and `Modal` (`modal.rs:275-283` Escape and scrim) in one function. That is dup 2, 12 and 14.

A component can hold one `Overlay` alongside its control-chain level (Dropdown is `FieldBox` + `Overlay`). The derive takes a second `#[block(level = Overlay, field = overlay)]` (section 3.2).

**Which `Transitions` a caller changes (M11).** A Dropdown has two: `FrameData.transitions` (the trigger box: Hover, Press, State) and `OverlayData.transitions` (the hosted surface: Enter, Exit). The two traits own disjoint intents and disjoint method names, so there is no ambiguity:

| Call | Changes | Where it is defined |
|---|---|---|
| `.transition(Intent::Hover / Press / State / Layout / Content / Ambient, m)` | the Frame of the component (the trigger box, the Card, the Button) | `Frame` |
| `.transition(Intent::Enter / Exit, m)` | not allowed on a `Frame`: `debug_assert!` that says "use `.enter()` / `.exit()`" | `Frame` |
| `.enter(m)`, `.exit(m)` | the hosted surface | `Overlay` |
| `.still()` | every Frame intent off | `Frame` |
| `.surface_still()` | Enter and Exit off | `Overlay` |

A pure Overlay component (Popover, Popup, Tooltip, Modal host) has no Frame, so it only has `.enter/.exit/.surface_still`. A Dropdown caller who wants no motion at all calls `.still().surface_still()`.

### 2.9 Component table (D18, review M7)

Every public component of `greece-ui` (and the public helpers that draw or handle input), the level it sits on, the blocks it uses and the phases in which it is touched. "Level" is the level of the data struct the component holds; `via` is a wrapper (3.2); "none" means a custom `Element`, a text helper or a value type that stays as it is (1.2 item 4). Phase numbers are those of section 9 (1 levels and visual blocks, 2 behavior blocks and their adoption, 3 Overlay, 4 Chosen/Row/FieldBox, 5 Roving adoption, 6 motion on, 7 cleanup). Phase 0 edits none of them. D6 (`Size`) is answered by the rows of Slider and Tabs.

| Component | Level | Blocks it uses | Phases |
|---|---|---|---|
| Button | Pressable | Layer, Size, FocusRing, TextCell | 1, 6 |
| IconButton | Pressable (via Button) | as Button | 1, 6 |
| SplitButton | Pressable (via Button) + MenuButton | as Button, Disclosure | 1, 3, 6 |
| Kbd | Frame | Layer, Size, TextCell | 1 |
| Checkbox | Chosen | ChosenMark, TextCell, FocusRing, `border_hover` | 1 (Control), 4, 6 |
| Switch | Chosen | ChosenMark, State channel (thumb), `border_hover` | 1 (Control), 4, 6 |
| Radio | Chosen | ChosenMark, Roving, `border_hover` | 1 (Control), 4, 5, 6 |
| RadioGroup | Container | Roving (Handles), Step | 2, 5 |
| TextInput | FieldBox | Layer (Ground), FocusRing, `border_hover`, Size | 1 (Control), 4, 6 |
| OtpInput | FieldBox | as TextInput | 1 (Control), 4, 6 |
| Slider | Control | Size, DragValue, KeyIntent, BoundsProbe | 1, 2 |
| RangeSlider | Control | as Slider (shared `Lane`) | 1, 2 |
| Form | Control (no interaction, disabled reaches the fields) | `child_id` | 1 |
| Field | Container | Note, `child_id` | 1, 4 |
| Table | Control (ActiveDescendant) + Row for body rows | Roving, KeyIntent, Step, RowTint, EmptyState | 1, 2, 4, 5 |
| Badge | Frame | Layer (Control), StatusMark | 1, 2 |
| EmptyState | Container | Note | 2 |
| Hint | Control | StatusMark, FocusRing, `border_hover` | 1 |
| Notice | Container | Layer (Surface), StatusMark, Note | 2 |
| Skeleton | Frame | Layer, `initials`, Ambient loop | 2, 6 |
| Spinner | Frame | Ambient loop | 6 |
| ToastCard | Container (dismiss is a Pressable child) | StatusMark, Note, Delay, FocusRing | 1, 2, 6 |
| Toast host | U4 pattern | Overlay (Centered off), Delay, item Presence | 3, 6 |
| Tabular, Clock, DurationTotal | none (text helpers) | Rolling (counter) | 6 |
| Ghost, Grip, Draggable, DropTarget | none (drag visuals, stay as is) | Layer (Popover) for Ghost | none |
| LongPress, PressTracker | Overlay (LongPress), helper (tracker) | Delay, KeyIntent `ContextMenu`, Floating, Dismiss | 2, 3 |
| Swipe, SwipeTracker | none (input helper) | | none |
| WindowButtons | Pressable | FocusRing | 1 |
| EdgeFade | block (moved from `list/`) | | 2 |
| Lazy, ScrollAnchor | none (custom Element, 1.2 item 4) | | none |
| Carousel | Container | ScrollMath, KeyIntent, EdgeFade, IconButton, SmoothScroll (as it is, 6.8) | 1, 2, 6 |
| VirtualList | Control (ActiveDescendant) | Roving, KeyIntent, ScrollMath, FocusRing | 1, 2, 5 |
| Popover, Popovers | Overlay | Disclosure, Dismiss, Floating | 2, 3, 6 |
| Popup | Overlay | Disclosure, Dismiss, Floating (`Anchor::Point`) | 2, 3, 6 |
| Tooltip | none (gpui-native host, `Themed`, stays) | Layer (Popover) | 6 (Enter only) |
| MenuButton | Pressable (via Button) + Overlay | Disclosure, Floating | 1, 3 |
| FocusTrap | none (behavior wrapper) | Dismiss | 3 |
| Menu | Container (Layer Popover), hosted by an Overlay | Roving (ActiveDescendant), Step, KeyIntent, Delay, Dismiss | 2, 3, 5 |
| MenuItem (row) | Row | RowTint, TextCell, ChosenMark | 4 |
| Modal | Container + Overlay (Centered) | Layer (Scrim, Popover), Dismiss, FocusClaim, Note | 3, 6 |
| Dropdown | FieldBox + Overlay | Menu, Disclosure, Floating, Dismiss, TextCell | 1 (Control), 3, 4, 6 |
| WheelNotch | none (helper) | ScrollMath | 2 |
| ScrollToTop | Pressable | ScrollMath | 1, 2 |
| SmoothScroll | none (motion helper, own spring) | ScrollMath | 2 |
| ScrollArea | Control (takes focus, not wired for hover, 2.5 rule 3) | FocusRing, ScrollMath | 1, 2 |
| Scrollbar | none (thumb uses DragValue) | DragValue, ScrollMath | 2 |
| AppearanceSettingsPanel | U4 pattern | Field, Row | 4 |
| Card | Pressable (inert without a handler) | Layer (Surface), RowTint, ChosenMark, Note | 1, 2, 6 |
| Container | Container | Frame | 1 |
| InfoCard | Container | Layer, Note, TextCell | 2 |
| SidePanel | Container | ResizeGrip, DragValue, KeyIntent, Layout motion | 1, 2, 6 |
| Separator | Frame | `child_id` | 1 |
| Tab (data), TabBar | Row per tab inside a Container | Roving, Step (`window`), RowTint, Size | 2, 4, 5, 6 |
| Tabs | Container | TabBar, ContentSwitch, Size | 2, 4, 5, 6 |
| OptionCard | Chosen | Layer (Surface), Roving (group), FocusRing | 1 (Control), 4, 5 |
| PageDots | Container | Roving (Handles), Step (`window`) | 2, 5 |
| NavBar | Container (region) | Row per item, Roving, Layout motion | 1, 2, 4, 5, 6 |
| NavBarItem, NavBarGroup | data for Row and Container | | 4 |
| NavGroup (heading) | Row | Disclosure (fold), FocusRing | 1, 4, 5 |
| Avatar | Frame | Size, `initials` | 2 |
| Icon | none (svg) | StatusMark | 2 |
| Image | none | | none |
| Label | none (text) | | none |
| ClippedText | none | EdgeFade | 2 |
| Occluder, Themed | none (surface helpers, stay) | | none |

Value and state types (`Selection`, `TableState`, `SortState`, `ColumnSpec`, `VirtualListState`, `StateStyle`, `Fact`, `Initials`, `DismissPolicy`, `MenuItem` data, `LazyLayout`, `AppearanceSettings`) are not components and have no level. `Toggle` is private today and is replaced by `Chosen`. Every row above with a phase of 1 or 2 is touched by exactly one agent per phase (9.1 rule 3).

---

## 3. The derive (D7)

### 3.1 What it generates

Where it lives: `greece-macros` (`crates/greece-macros/src/lib.rs`, which already hosts `Route`, `Screen`, `Store`). New file `greece-macros/src/block.rs`, one more `#[proc_macro_derive(Block, attributes(block))]` entry next to `derive_store` (`lib.rs:147-152`).

Use:

```rust
#[derive(IntoElement, Block)]
#[block(level = Pressable)]                 // Frame | Container | Control | Pressable | Chosen | Row | FieldBox | Overlay
pub struct Button { base: PressData, /* component fields */ }
```

For level `L` on field `base` (default field name `base`, override with `field = name`), it emits one `impl` per level from `Frame` down to `L`:

```rust
impl ::greece_ui::blocks::Frame    for Button { fn frame_mut(&mut self)   -> &mut FrameData   { AsMut::<FrameData>::as_mut(&mut self.base) } }
impl ::greece_ui::blocks::Control  for Button { fn control_mut(&mut self) -> &mut ControlData { AsMut::<ControlData>::as_mut(&mut self.base) } }
impl ::greece_ui::blocks::Pressable for Button { fn press_mut(&mut self)  -> &mut PressData   { AsMut::<PressData>::as_mut(&mut self.base) } }
```

Each data struct implements `AsMut<Parent>` for every ancestor (`PressData: AsMut<ControlData> + AsMut<FrameData>`), written once in `blocks/levels/*.rs` with a small `macro_rules!`. The derive therefore knows only the ancestor list of each level (a table in `block.rs`), not any field layout. Generics are supported (M8). The derive takes `input.generics.split_for_impl()` and writes `impl #impl_generics ::greece_ui::blocks::Frame for #name #ty_generics #where_clause`, about ten lines. The store derive rejects generics (`store.rs:18-23`) because a global has one type; a component does not have that limit, so `Table<D>` or a generic `Select<V>` works. Lifetimes and bounds in a `where` clause are copied as they are. Errors it gives at compile time: unknown level, missing field, field type that is not `<L>Data`.

What it does not generate: constructors (the component builds its own `FrameData` defaults), `RenderOnce` (gpui's `IntoElement` derive does that), builders (they are provided methods of the traits).

### 3.2 Two attributes, one chain

A component has one control-chain base and at most one `Overlay`. The macro accepts repeated `#[block(..)]` attributes (it reads them with `attrs.iter().filter(|a| a.path().is_ident("block"))`). Rules, each a `compile_error!`: at most one attribute with a control-chain level (Frame, Container, Control, Pressable, Chosen, Row, FieldBox), at most one with `Overlay`, and a field name used once. `Frame` and its ancestors are emitted once, for the control-chain attribute; the `Overlay` attribute emits only `impl Overlay`. So a future component with two chain attributes is refused, not silently given two `Frame` impls.

```rust
#[derive(IntoElement, Block)]
#[block(level = FieldBox, field = base)]
#[block(level = Overlay,  field = overlay)]
pub struct Dropdown { base: FieldData, overlay: OverlayData, /* options */ }
```

**Wrappers (`via`, m1).** A wrapper that is not a level itself forwards to the inner component instead of holding its data struct. The attribute is `#[block(level = Pressable, via = button)]`: the field is a component that already implements the chain, and the derive writes `fn press_mut(&mut self) -> &mut PressData { Pressable::press_mut(&mut self.button) }` (and the same one line for each ancestor). Example, `IconButton` over `Button`:

```rust
#[derive(IntoElement, Block)]
#[block(level = Pressable, via = button)]      // no data struct of its own: its `.disabled()`, `.tooltip()`, `.size()` reach Button's PressData
pub struct IconButton { button: Button, icon: IconSource }
```

`IconButton` does not change the data layout of `Button`. Only a wrapper uses `via`; a component that is a level uses `field`. This replaces `props!(delegate x)` (3.4).

### 3.3 Paths and the self-reference

Generated code names `::greece_ui::blocks::..`, like `store.rs` names `::greece_core::..`. `greece-macros` has no dependency on either crate, so no cycle (`greece-macros/Cargo.toml` has only proc-macro2, quote, syn). `greece-ui` gains a dependency on `greece-macros` (`greece-ui/Cargo.toml` has none today) and adds `extern crate self as greece_ui;` in `lib.rs` so the derive works inside the crate. The `greece` facade re-exports the derive next to `Route`, `Screen`, `Store` (as the note at `greece-macros/src/lib.rs:79-84` describes).

### 3.4 Relation to `props!` and `interactive()`

| Today | After |
|---|---|
| `props!()` (`interactive.rs:92-116`) and `props!(delegate x)` (`:65-90`) | Removed. Its four methods are provided methods of `Control`. `delegate` is not needed because a wrapper (IconButton, MenuButton, SplitButton) uses `#[block(.., via = field)]` (section 3.2, dup 9, `icon_button.rs:71-125`, `menu_button.rs:38-83`) |
| `interactive(base, Interaction)` (`interactive.rs:31`) | Kept, `pub(crate)`. Called by `ControlData::wire`. Components stop calling it directly |
| `Interaction` | Kept as the input of `interactive()`, built by `ControlData` |
| 16 files with the hand-written `.id().accessibility_id().role().aria_label()` (inventory 2.2) | `Container` (role, label, id) or `Control::wire` |

To use the builders a caller has the traits in scope: `use greece_ui::prelude::*;`. gpui's own `use gpui::prelude::*` is the convention in every component file already, so this adds one line per file and no forwarding code. Alternative (rejected): generate inherent forwarders for every provided method. It keeps call sites unchanged without imports but generates about 25 methods per component and duplicates each signature in the macro (open question 2).

### 3.5 Migration of `props!` users

`props!` is used in 8 files: `button.rs:250`, `checkbox.rs:53`, `otp.rs:110`, `radio.rs:56`, `switch.rs:79`, `text_input.rs:142`, `toggle.rs:53`, `option_card.rs:93`. One order, the same as 9.4 to 9.7 (M1). Each step is one small commit.

1. Phase 0 and 1: add the blocks, the derive and `Control`/`Pressable`. Move `Toggle`, `Checkbox`, `Switch`, `Radio` (the delegate users) to `Control` only. They still share `Toggle`.
2. Phase 1: `Button`, `IconButton`, `SplitButton`, `Kbd` to `Pressable` / `Frame`.
3. Phase 1: `TextInput`, `OtpInput` to `Control` (their `FieldBox` move is phase 4). `OptionCard` to `Control`.
4. Phase 1: the components that re-declare the four builders by hand (MenuButton, Dropdown, Slider, Form, Carousel, inventory 2.2) to `Control`.
5. Phase 4: `Toggle`, `Checkbox`, `Switch`, `Radio` and `OptionCard` move from `Control` to `Chosen`. `TextInput`, `OtpInput` and `Dropdown` (box) move to `FieldBox`.
6. Delete `props!` after the last user leaves (end of phase 1: after steps 1 to 4 no `props!` user is left, because `Control` is enough for all eight). `rg 'props!'` returns nothing is the check.

---

## 4. Blocks

Every block: purpose, API sketch, users from the inventory, and the duplications it removes (numbers from inventory section 4). "Lines" are in the inventory's cites.

### 4.1 Visual blocks

**Layer** (`blocks/visual/layer.rs`). Purpose: the eight z-levels of P 7.3 as one type, so no component picks fill, border and blur by hand.

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer { #[default] Page, Surface, Control, Ground, Bar, Glass, Popover, Scrim }
impl Layer {
    /// Fill, foreground, border and shadow. Glass, Bar, Popover and Scrim call the existing `Glass` trait
    /// (`ui/src/surface/glass.rs:32-60`) so blur-off stays decided in one place (P 7.3).
    pub fn paint<E: Styled>(self, el: E, theme: &Theme, cx: &App) -> E;
    pub fn foreground(self, theme: &Theme) -> Hsla;
    pub fn is_floating(self) -> bool;
}
```

Users: 20+ (inventory 2.1: Card, InfoCard, OptionCard, Notice, TextInput, OtpInput, Dropdown, Checkbox, Radio, segmented TabBar on `Surface`; Button, Kbd, Badge, Skeleton on `Control`/`Ground`; Tooltip, Popover, Menu, Modal, Toast, Ghost on `Popover`). Removes dup 24 (opaque fallback `popover.alpha(1.0)` written 3 ways: `surface/glass.rs:41,78`, `surface/mod.rs:35`) and dup 4 in part (the surface recipe). Adds no tokens; `Layers` (`theme/layers.rs:11-27`) is unchanged.

**Shape and Size** (`shape.rs`, `size.rs`).

```rust
pub struct Shape { pub radius: Radius, pub border: Border }
pub enum Radius { None, Sm, Md, Lg, Full }         // metrics.radius_*  (P 7.4 Rounding decides the px)
pub enum Border { None, Hairline }                 // metrics.border_width
pub enum Size { Sm, Md, Lg }                       // D6; Md is the default
impl Size { pub fn height(self, t: &Theme) -> f32; pub fn font(..); pub fn icon(..); pub fn pad_x(..); }
```

`Size` is `ButtonSize` renamed (D19; `ui/src/components/controls/button_style.rs:36-93`, the enum is `Small | Default | Large` today and gets `height`, `font`, `pad_x`, `icon`). The rename is done now, because the branch is unreleased, with **no alias**: a `type` alias cannot alias enum variants, so `ButtonSize::Small` in a `match` could not keep working anyway. Variants: `Small` to `Sm`, `Default` to `Md`, `Large` to `Lg`. Uses outside `button*.rs`: 12 lines in the workspace (`rg ButtonSize crates`), all fixed in phase 1 by the agent that owns the file. `AvatarSize`, `IconSize`, `LabelSize`, `ModalSize` map to it where the tokens are the same (inventory 2.1, 5 enums). `Md` gives `control_height_md`, which TextInput, Dropdown, Slider, Switch and Tabs use fixed today, so D6 changes no pixel by default.

**FocusRing** (`focus_ring.rs`). Purpose: one token, one rule (D2).

```rust
pub struct FocusRing;
impl FocusRing {
    /// Reserves a border of `metrics.focus_ring_width`, transparent at rest, `theme.focus_ring` on focus-visible.
    pub fn apply<E: StatefulInteractiveElement + Styled>(el: E, theme: &Theme) -> E;
}
```

**Decision taken here (D2 left the token open): `focus_ring`.** Reason: it is named for the job, it has a metric (`focus_ring_width`, `metrics.rs`), and Button already uses it (`button.rs:444,457`). The hover border gets its own token, `border_hover` (D15), so `border_focused` is read by nothing after phase 7 and is **removed from `Theme`** in phase 7 (the framework is unreleased). It is not kept for a caret or selection border: no component reads it for that.

Recount, from the code (`rg border_focused crates/greece-ui/src/components`): **20 read sites in 17 files**, not 11. They are three different jobs:

| Job | Sites | New token |
|---|---|---|
| Focus ring on `focus_visible` (13 of the 19 `focus_visible` sites of dup 10) | `controls/toggle.rs:130`, `feedback/hint.rs:70`, `feedback/toast.rs:135`, `interaction/window_controls.rs:259,289`, `overlay/dropdown.rs:377`, `structure/card.rs:183`, `structure/tabs.rs:205`, `structure/option_card.rs:210`, `structure/page_dots.rs:185`, `structure/nav_bar.rs:314`, `structure/nav_group.rs:87`, and `structure/panel.rs:226` (a resize-grip `bg`, not a border) | `focus_ring` |
| Focus border of a text field (field is focused, not focus-visible) | `controls/text_input.rs:257`, `controls/otp.rs:240` | `focus_ring` |
| Hover border | `controls/checkbox.rs:102`, `controls/radio.rs:100`, `controls/switch.rs:133`, `controls/text_input.rs:274`, `feedback/hint.rs:69` | `border_hover` (D15) |

Six `focus_visible` sites already use `focus_ring`: `controls/button.rs:457`, `controls/slider/lane.rs:226`, `data/table.rs:482`, `list/carousel.rs:264`, `list/virtual_list.rs:223`, `scroll/scroll_area.rs:443`. So after the change all 19 `focus_visible` sites read `focus_ring`, 13 of them change. `border_hover` is a new color in the `define_theme!` color list next to `border_focused` (`theme/tokens.rs:126`), and its default is the value `border_focused` has today (light `0x2F6FEB`, dark `0x7AA2FF`), so no hover border changes color. The phase 7 check `rg 'border_focused'` over all of `crates/` then returns nothing, and it can pass. Same mechanism as today: a transparent border that is swapped (Button reserves the border at `button.rs:324`). A Frame with `Border::None` gets a transparent hairline reserved, so focus never shifts layout.
Removes dup 10 (the 19 `focus_visible` sites: `controls/toggle.rs:130`, `feedback/hint.rs:70`, `feedback/toast.rs:135`, `interaction/window_controls.rs:259,289`, `overlay/dropdown.rs:377`, `structure/card.rs:183`, `structure/tabs.rs:205`, `structure/option_card.rs:210`, `structure/page_dots.rs:185`, `structure/nav_bar.rs:314`, `structure/nav_group.rs:87`, `structure/panel.rs:226`, and the six above). Containers that take focus (ScrollArea, VirtualList) use it through `Control`.

**RowTint** (`row_tint.rs`).

```rust
pub struct RowTint;
impl RowTint { pub fn apply<E: StatefulInteractiveElement + Styled>(el: E, theme: &Theme, active: bool) -> E; } // row_hover, row_active
```

Users: NavBar, TabBar, Card, Table row, NavButton, Menu row (inventory 2.1, 6). Removes dup 11 (`nav_bar.rs:326-328`, `tabs.rs:260-261,308`, `card.rs:344-345`). `Row` calls it; Card calls it for its hover.

**TextCell** (`text_cell.rs`). `pub fn text_cell(child: impl IntoElement) -> Div` is `flex_1 + min_w_0 + truncate`. Users: Toggle label, Dropdown value cell, Menu row label, Toast message, Card title, InfoCard value, NavBar label (7), plus the shell (G1, `content.rs:77`, `spec.rs:30`). The missing `min_w_0` caused one real bug in three places (G1), so it is one function with a test that a long label does not widen its parent. Also holds `initials(name) -> SharedString` to remove dup 19 (`skeleton.rs:117-128`, `avatar.rs:43-49`; blank gives `""` vs `"?"`, so the block fixes one rule: `"?"`. It is a behavior change of phase 2 and is its own commit, section 8.2 #8).

**StatusMark and Note** (`status_mark.rs`). `StatusMark::new(kind: FeedbackKind) -> impl IntoElement` (svg or img, color, size) and `Note { title, message }` (title + message column). Users: Notice, Toast, Badge, Icon, `feedback/kind.rs` (5). Removes dup 20 (`badge.rs:108-119`, `kind.rs:78-89`, `icon.rs:170-177`) and dup 21 (`notice.rs:99-112`, `toast.rs:160-172`; Modal header is a third user).

**EdgeFade** (`edge_fade.rs`). Moves from `ui/src/components/list/edge_fade.rs` with the same API. `ClippedText` uses it instead of its own canvas gradient: dup 26 (`clipped_text.rs:99-130`).

**ResizeGrip** (`resize_grip.rs`). `ResizeGrip { axis, style: ResizeHandleStyle, ... } -> impl IntoElement`, wrapping `ResizeHandleStyle` (`ui/src/surface/resize_handle.rs:17`) and the grip div of `SidePanel` (`panel.rs:52-64`). `greece-core`'s `RegionResizer` draws through it (`greece-core/src/shell/resizer.rs:398`, `kit/modules/resize.rs:120`). D12, G1.

### 4.2 Behavior blocks

All behavior blocks are pure where they can be (no `Window`), and tested without gpui.

**KeyIntent** (`behavior/key_intent.rs`). Purpose: one key table.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyIntent { Prev, Next, First, Last, PagePrev, PageNext, Activate, Dismiss, ContextMenu }
impl KeyIntent {
    /// `key` is gpui's lowercase `keystroke.key` ("down", "home", "pageup", ...).
    pub fn from_key(key: &str, mods: Modifiers, axis: Axis, dir: TextDir) -> Option<Self>;
}
pub enum Axis { Horizontal, Vertical, Both }
pub enum TextDir { Ltr, Rtl }         // Left/Right swap in Rtl; Up/Down never
```

Users (inventory 2.3, 10): `ScrollKey` (`scroll/thumb.rs:65`), `slider/scale.rs:61`, `input/keys.rs:48` (the navigation subset only; editing keys stay), `TableKey` (`data/selection.rs`), `menu/keys.rs`, `radio.rs key_direction`, `page_dots.rs key_target`, `panel.rs keyed_width`, `virtual_list.rs:129-145`, `carousel.rs:169`. `ContextMenu` (Menu key, Shift+F10) removes dup 1 (`is_menu_key`, `long_press.rs:307-309` = `popup.rs:111-113`). RTL is new behavior (section 8.2 #3). To keep phase 2 a pure refactor, adopters pass `TextDir::Ltr` in phase 2 and the locale direction is switched on in phase 5. G4 notes RTL is not handled in NavBar groups.

**Step** (`behavior/step.rs`). Purpose: pure index math over a list with disabled items.

```rust
pub enum Edge { Wrap, Clamp }
pub struct Stepper<'a> { pub enabled: &'a [bool], pub edge: Edge, pub page: usize }
impl Stepper<'_> {
    /// `from: None` means "nothing active yet": Next gives the first, Prev gives the last.
    pub fn apply(&self, from: Option<usize>, intent: KeyIntent) -> Option<usize>;
    pub fn tab_stop(&self, chosen: Option<usize>) -> Option<usize>;   // radio.rs:207 rule
}
/// Windows a long list around the current item. `Centered` or `KeepChosen`.
pub fn window(count: usize, current: usize, max: usize, mode: WindowMode) -> Range<usize>;
```

Replaces the five implementations that differ only in edge rule: menu wraps (`overlay/menu/nav.rs:13`), tabs clamp (`structure/tabs.rs:83`), table clamps and pages (`data/selection.rs:151`), radio wraps (`controls/radio.rs:216-236`), page dots clamp without disabled (`page_dots.rs:47-56`). Removes dup 6 and dup 7 (`page_dots.rs:37-44`, `tabs.rs:96-107`; both modes kept because today they differ: centered vs keep-chosen). The existing tests for each (they exist as pure functions) are copied into `step.rs` as the regression set. The old copies are deleted by the agent that owns the old file, in the same commit that adopts `Stepper` there (9.5), never by the block author.

**Roving** (`behavior/roving.rs`). Purpose: one tab stop for a set, WAI-ARIA (D4).

```rust
pub enum RovingMode { Handles, ActiveDescendant }
pub struct Roving { pub id: ElementId, pub len: usize, pub axis: Axis, pub mode: RovingMode,
                    pub edge: Edge, pub follow: bool /* selection follows focus */, pub typeahead: bool }
impl Roving {
    pub fn state(&self, window: &mut Window, cx: &mut App) -> Entity<RovingState>;   // keyed (id, Slot::Roving)
    pub fn tab_stop(&self, index: usize, chosen: Option<usize>, enabled: &[bool]) -> TabStop;
    pub fn on_key(&self, ev: &KeyDownEvent, enabled: &[bool], dir: TextDir) -> Option<usize>;
    pub fn focus(&self, index: usize, window: &mut Window, cx: &mut App);            // Handles mode only
}
```

Modes: `Handles` gives each item a `FocusHandle` kept in keyed state (RadioGroup `focus-{i}`, PageDots `focus-{slot}` today). `ActiveDescendant` keeps focus on the container and stores an active index (Menu, Table cursor, VirtualList). The third mechanism, `focus_next/prev` with every item a tab stop (TabBar, NavBar, NavGroup, OptionCard; inventory 3.1 item 6), goes away, because D4 says those are one tab stop. `follow` is WAI-ARIA: true for Radio and Tabs (automatic activation), false for Menu, NavBar, PageDots? (PageDots: false, Enter activates.) Users after migration: RadioGroup, PageDots, Tabs, NavBar, NavGroup, OptionCard group, Menu, Table, VirtualList (9, was 2 true rovers and 3 ad hoc). The block itself lands in phase 2 (D17): it needs only `KeyIntent` and `Step`. Adoption waits for the files' own group phases (9.8).

**Disclosure** (`behavior/disclosure.rs`). Purpose: open state with delay, generation and focus return (D9).

```rust
pub struct Disclosure { pub open: Option<bool> /* controlled */, pub default_open: bool,
                        pub open_delay: Duration, pub close_delay: Duration, pub return_focus: bool,
                        pub on_change: Option<Callback<bool>> }
pub struct DisclosureState { pub open: bool, pub generation: u32, return_to: Option<FocusHandle> }
pub struct DisclosureHandle(Entity<DisclosureState>);
impl Disclosure {
    /// Reads the controlled value if set, else the keyed default. Call in render only.
    pub fn resolve(&self, id: &ElementId, window: &mut Window, cx: &mut App) -> DisclosureHandle;
}
impl DisclosureHandle { pub fn is_open(&self, cx: &App) -> bool; pub fn generation(&self, cx: &App) -> u32;
                        pub fn open(&self, cx: &mut App); pub fn close(&self, cx: &mut App); pub fn toggle(&self, cx: &mut App); }
```

`generation` counts openings. It is `SelectState.opens` (`dropdown.rs:196-200`) made general, and it is how the Dropdown fast-reopen bug was fixed (b6ce905, G2). The four existing state shapes map as: Dropdown keyed bool (`SelectState.open`), Popup `Option<Point>` (the point moves into `Floating::Anchor::Point`, `open` is the bool), Popover controlled bool + Presence, NavGroup fold and TabBar More. Removes dup 14 (close, refocus, refresh closures: `dropdown.rs:293-297`, `modal.rs:242-247`, `popup.rs:163-169`, `popover.rs:334-342`). Users: 7 (inventory 2.3).

**Dismiss** (`behavior/dismiss.rs`).

```rust
pub struct Dismiss { pub escape: bool, pub outside: bool, pub scrim: bool, pub exclude: Option<Rc<Cell<Bounds<Pixels>>>> }
pub enum DismissSource { Escape, Outside, Scrim }          // exists: modal.rs:101
impl Dismiss {
    /// Adds on_key_down(escape, stop_propagation) and on_mouse_down_out (skipping `exclude`, the trigger).
    pub fn attach<E: InteractiveElement>(&self, el: E, on: Callback<DismissSource>) -> E;
    /// The click shield under a popup (`popup.rs:200-203`).
    pub fn shield(&self, on: Callback<DismissSource>) -> impl IntoElement;
}
```

Removes dup 12 (`popover.rs:248-256`, `modal.rs:278-283`, `focus_trap.rs:106-112`, `menu/keys.rs:355-359`) and unifies the six places of inventory 2.3 (`popover.rs:248-261`, `popup.rs:200-203`, `menu/mod.rs:460-471`, `modal.rs:275-283`, `long_press.rs:460-482`, `focus_trap.rs:106-112`). Closes G5 (each overlay decided outside-click separately).

**Floating** (`behavior/floating.rs`), with `BoundsProbe`.

```rust
pub struct BoundsProbe(Rc<Cell<Bounds<Pixels>>>);
impl BoundsProbe { pub fn new() -> Self; pub fn get(&self) -> Bounds<Pixels>; pub fn element(&self) -> impl IntoElement; } // the canvas
pub enum Anchor { Bounds(BoundsProbe), Point(Point<Pixels>) }
pub struct Floating { pub anchor: Anchor, pub placement: Placement, pub gap: Spacing, pub margin: Spacing }
impl Floating { pub fn render(&self, surface: impl IntoElement, cx: &App) -> impl IntoElement; } // deferred(anchored()..snap_to_window_with_margin)
```

`Placement` (6 values) moves from `popover.rs`. Removes dup 2 (menu overlay assembly: `long_press.rs:441-483`, `popup.rs:172-198`, `dropdown.rs:246-256`) and the bounds-capture `canvas` written 6 times (`popover.rs:234-238`, `popup.rs:139-141`, `menu/row.rs:137-147`, `long_press.rs:263`, `slider/lane.rs:236`, `clipped_text.rs`).

**Delay** (`behavior/delay.rs`).

```rust
#[derive(Clone, Default)] pub struct Delay { generation: Rc<Cell<u32>> }
impl Delay {
    /// Bumps the generation, waits, runs only if no later `start` or `cancel` happened.
    pub fn start(&self, after: Duration, cx: &mut App, run: impl FnOnce(&mut App) + 'static);
    pub fn cancel(&self);
}
```

Users: Menu `hover_gen` and `after` (`menu/mod.rs:347-380`), `PressTracker` (`long_press.rs:60-86`), `feedback/ticker.rs:27-61` only for its one-shot part. The looping part stays a capped-redraw clock and becomes the `Motion::Loop` driver of `Intent::Ambient` (section 6.8); it keeps its redraw limit. Removes dup 13 (`menu/mod.rs:363-380`, `menu/row.rs:193-235`). Scrollbar linger (frame-clock based) is not folded in (inventory 3.1 item 9). Tooltip and submenu delays still read `metrics.motion.tooltip_delay_ms` and `submenu_delay_ms` (`metrics.rs:68-72`); they are delays, not motion.

**DragValue** (`behavior/drag_value.rs`).

```rust
pub struct DragValue { pub axis: Axis, pub min: f32, pub max: f32, pub step: Option<f32>, pub invert: bool }
impl DragValue { pub fn value_at(&self, pos: Point<Pixels>, track: Bounds<Pixels>) -> f32;
                 pub fn attach<E: InteractiveElement>(&self, el: E, track: &BoundsProbe, on: Callback<f32>) -> E; }
```

Users: Slider (`slider/input.rs:68`), Scrollbar thumb (`scroll/thumb.rs:49`), SidePanel grip (`panel.rs:52-64`), `RangeSlider` via `Lane`. Not in the 30 numbered duplications; it removes three independent drag-to-value implementations (inventory 2.3).

**ScrollMath** (`behavior/scroll_math.rs`).

```rust
pub const PAGE_SHARE: f32 = 0.9;          // was a literal in thumb.rs:100-117, scrollbar.rs:330, smooth_scroll.rs:102-104
pub fn page_offset(offset: Pixels, max: Pixels, viewport: Pixels, forward: bool, share: f32) -> Pixels;   // clamp inside
pub fn set_axis(handle: &ScrollHandle, axis: Axis, v: Pixels);        // the sign and jump helpers
pub fn keyed_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> ScrollHandle;   // dup 18
```

Carousel passes `share = 0.8` on purpose (`carousel.rs:33-35` documents why), ScrollArea 0.9. Users: ScrollArea, Scrollbar, SmoothScroll, ScrollToTop, Carousel, VirtualList, EdgeFade (7). Removes dup 15 (paging maths: 0.9 in `thumb.rs`, `scrollbar.rs`, `smooth_scroll.rs`; viewport minus row in `virtual_list.rs:135-145`; 0.8 in `carousel.rs`), dup 16 (offset sign and jump helpers: `scroll_area.rs:162-169`, `scrollbar.rs:131-153`, `smooth_scroll.rs:77-78`, `scroll_to_top.rs:84-86`) and dup 18 (keyed ScrollHandle fallback: `scroll_area.rs:339-344`, `carousel.rs:120-125`).

### 4.3 Duplication coverage

Numbers from inventory section 4. "Not by blocks" are listed so nothing is claimed that this design does not do.

| Dup | Removed by |
|---|---|
| 1 | KeyIntent `ContextMenu` |
| 2 | Floating + Overlay `host` |
| 3 | Control `own_focus` |
| 4, 5 | FieldBox |
| 6, 7 | Step |
| 8 | Chosen |
| 9 | Control trait (no `delegate` needed) |
| 10 | FocusRing |
| 11 | RowTint + Row |
| 12 | Dismiss |
| 13 | Delay |
| 14 | Disclosure |
| 15, 16, 18 | ScrollMath |
| 19 | TextCell `initials` |
| 20, 21 | StatusMark, Note |
| 24 | Layer |
| 26 | EdgeFade |
| 27, 28 | motion engine (section 6.7) |
| 29 | rename (section 6.7) |
| 30 | Control `child_id` (ids derive from the parent id) |
| 17, 22, 23, 25 | Not by blocks. 22 and 23 are U4 cleanups (settings rows, format helpers); 25 needs `EmptyState` used by Table, a one-line change made in phase 4 by the agent that owns `data/table.rs` (C4, 9.7), because it is the phase in which Table gets `Row`; 17 is left |

Count: 26 of 30 covered. Blocks not tied to one numbered dup but to the lists in inventory 2.1 to 2.3: `TextCell` (7 users, G1), `DragValue` (3), `KeyIntent` tables (10), identity boilerplate (16 files), callback alias (13 files, `Callback<A>`), child id builder (8 files, `Control::child_id`).

---

## 5. State conventions (G2)

Five rules. They are written into `blocks/state.rs` docs and the per-component contract (P 10) gets one new line each.

1. **The value is controlled.** Anything the app may want to read or set (a checked flag, the selected tab, the text, the slider value, the current page, `open` when the caller cares) is a prop with an `on_change`. Principle 6 of P 2 already says this. Exception: none.
2. **Transient UI is keyed.** Open/closed default, hover, press, focus handle, scroll handle, animation channels, measured bounds. They live in `window.use_keyed_state` under a key derived from the component id and a `Slot`.
3. **`open` is both** (D9): `.open(bool)` is controlled, absent means keyed (`default_open`), and `on_open_change` fires in both modes. A component must not switch mode between frames: `Disclosure::resolve` keeps the mode chosen on the first frame in the keyed state and `debug_assert!`s if it flips.
4. **Keyed state is acquired in render and handed to handlers.** `use_keyed_state` panics outside layout/prepaint/paint (G2; the gallery overlays demo hit it, cad4e92). The pattern is: `let open = self.overlay.state(window, cx);` in render, move the cloned `DisclosureHandle` into the closure, call `open.toggle(cx)` in the handler. All handles the blocks return (`DisclosureHandle`, `Slot<T>`, `Channel`, `RovingState`) are `Clone` and safe to call from a handler. The types cannot forbid a direct call (a handler has `&mut Window` too), so the enforcement is a `disallowed-methods` entry for `gpui::Window::use_keyed_state`, with one `#[allow]` inside `blocks/state.rs`. Scope (m9): the entry lives in `crates/greece-ui/clippy.toml`, not in a workspace file, so `greece-core`, the gallery and `crates/greece` do not get it (clippy reads the `clippy.toml` of the crate being linted; there is none in the repo today). Limit: `disallowed-methods` resolves a path, so it sees `Window::use_keyed_state` calls but not a method reached through a type alias or a trait object. The check in phase 7 (`rg use_keyed_state`) covers what the lint cannot. `use_keyed_state` appears 24 times under `components/` today; each becomes a call of `slot()`.

```rust
// blocks/state.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot { Focus, Roving, Disclosure, Motion, Bounds, Press, Scroll, Selection, Part(&'static str) }
pub struct Scope { id: ElementId, generation: u32 }
impl Scope {
    pub fn new(id: &ElementId) -> Self;
    pub fn fresh(self, generation: u32) -> Self;        // rule 5
    pub fn slot<T: 'static>(&self, slot: Slot, window: &mut Window, cx: &mut App,
                            init: impl FnOnce(&mut Window, &mut Context<T>) -> T) -> Entity<T>;
}
```

5. **Keyed state is reset by generation.** Keyed state lives as long as the id is reused (G2). A surface that must start clean on each opening is keyed with `Scope::fresh(disclosure.generation())`, so each opening gets a new `MenuState`, `RovingState` and animation channels. That is exactly what `SelectState.opens` does for the Dropdown menu id (`dropdown.rs:196-200`). It also fixes the possible same bug in Popup and the Tabs "More" menu (G2, not checked before this design). The rule for authors: anything a Disclosure hosts is keyed by generation.

The ad hoc key names (`selection`, `focus`, `lane`, `handle`, `state`, `v-state`, `h-state`, `wheel-last`, `popover-state`, `popup-state`, `menu-state`, `select-state`, `press`, `more`, `pulse`, `turn`, `thumb`, `swipe`, `drop-place`, `group`, `focus-{i}`; inventory section 4 end) become `Slot` values. TextInput and OtpInput both using `"focus"` is safe only because their ids differ; with `Scope` it is safe by construction. Keyed state is not persisted, so renaming keys loses nothing between runs.

---

## 6. Motion model

### 6.1 What exists (U1), and what is missing

Exists, in `ui/src/motion/` (`mod.rs:22-55`): `Sprung`/`Spring`, `Springs::{snappy, gentle}` (`springs.rs:10-17`, 400/34 and 120/21.9), `CubicBezier` and four named eases (`easing.rs`), `Ramp` (private, linear `0..1` with rise and fall times, pace and reduced motion, `ramp.rs:54-70`), `HoverFade`, `PressScale`, `Presence` (each a `Ramp`), `Flight` (layout move), `Cascade` (stagger), `Entrance`/`Exit`, `Smooth` (layout spring), `FrameClock`, `MotionSettings`.
Missing (inventory 0.4, dups 27 and 28): nothing above is attached to components except in 4 places, each re-implementing its own clock and state: Card (`card.rs:40-41,319-327`), Popover (`popover.rs:219,282-310`), Switch (`switch.rs:101`, keyed `thumb`), Scrollbar. The three `Ramp` users have 90% the same builder surface (`hover.rs:45-58`, `press.rs:68-81`, `presence.rs:57-65`).

### 6.2 Intents

A component says *why* something moves, not how long. Eight intents (M4 names them):

| Intent | Meaning | Default owner |
|---|---|---|
| `Hover` | pointer enters or leaves | Pressable, Row, Card |
| `Press` | pointer down | Pressable |
| `State` | chosen/unchosen, invalid, expanded, selected | Chosen, Row, FieldBox |
| `Enter` | a mounted thing appears | Overlay, toast, list item |
| `Exit` | a mounted thing goes away | Overlay, toast, list item |
| `Layout` | a box moves or resizes | NavBar width, Tabs indicator, list reorder |
| `Content` | content inside a box changes | Carousel page, Tabs panel, counter |
| `Ambient` | loops while something is busy | Spinner, Skeleton |

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Intent { Hover, Press, State, Enter, Exit, Layout, Content, Ambient }
```

### 6.3 Theme motion tokens (M1, M2, M3)

One new row in the `extras` list of `define_theme!` (`ui/src/theme/tokens.rs:31-98`, the macro that generates `Theme`, `ThemeOverrides` and the merge), next to `metrics` and `layers`:

```rust
/// Motion by intent, per theme. A sober theme uses curves only (D16), with `effects` off and `Motion::Off` on some intents.
motion: MotionTheme = MotionTheme::standard();
```

`ThemeOverrides` gets `motion: Option<MotionTheme>` for free, so a user or theme pack overrides it (same path as `layers`).

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {                       // one way of moving
    Off,                                // lands at once
    Curve { ms: u32, ease: Ease },      // M2: easing curve
    Spring(SpringSpec),                 // M2: spring, settles by physics, `ms` does not exist
    Loop(LoopSpec),                     // M4: ambient, repeats while something is busy
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ease { Linear, OutCubic, InOutCubic, OutExpo, Bezier(CubicBezier) }   // the fns in easing.rs
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringSpec { pub stiffness: f32, pub damping: f32 }                  // Springs::SNAPPY / GENTLE constants
/// M4. One loop: its period, its shape and the redraw limit of `feedback/ticker.rs` (`REDRAW_MS`, `skeleton.rs:28`, 50 ms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoopSpec { pub period_ms: u32, pub shape: LoopShape, pub redraw_ms: u32 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LoopShape { Pulse /* Skeleton: `wave(phase)` */, Spin /* Spinner: phase is a turn */ }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effects { pub press_scale: bool, pub enter_translate: bool, pub layout: bool, pub ambient: bool }

#[derive(Clone, Debug, PartialEq)]      // `Theme` derives PartialEq (`tokens.rs:45`), so every new type needs it (M10)
pub struct MotionTheme {
    pub enabled: bool,                  // master switch, M3
    pub hover: Motion, pub press: Motion, pub state: Motion, pub enter: Motion,
    pub exit: Motion,  pub layout: Motion, pub content: Motion, pub ambient: Motion,
    pub effects: Effects,
}
impl MotionTheme { pub fn standard() -> Self; pub fn sober() -> Self; pub fn off() -> Self; pub fn get(&self, i: Intent) -> Motion; }
```

`standard()` keeps today's numbers so nothing changes without opt-in: hover 120 ms and press 90 ms, enter 180 ms, exit 140 ms (`metrics.rs:75-85`, `MotionDurations::default`), state = `Springs::snappy` (what the Switch thumb uses), layout and content = `Springs::gentle`, ambient = `Loop { period_ms: 1400, shape: Pulse, redraw_ms: 50 }` (the Skeleton numbers, `skeleton.rs:28`). **`sober()` uses `Motion::Curve` for every intent and no `Motion::Spring` anywhere (D16)**: `OutCubic`, shorter times, `press_scale` and `enter_translate` off, `ambient` off. A `.transition(intent, Motion::Spring(..))` from a caller on a sober theme is a caller's choice (precedence rule 3) and is still clamped (next paragraph). `off()`: `enabled: false`.

**Springs never overshoot a color, an opacity or a fill scale (D16, review M3).** `Springs::snappy` is stiffness 400, damping 34 (`motion/springs.rs:10-13`), a damping ratio of 34 / (2 x sqrt(400)) = 0.85, so it overshoots a little, and `StateStyle::blend` or an opacity above 1.0 would leave the two endpoints. The rule, in `Channel` (6.4): every `Prop` has `fn may_overshoot(self) -> bool`, true only for `Translate` and `Size` (a thumb may slide a little past its rest point; that is how the Switch thumb moves today); false for `Fill`, `Border`, `Text`, `Opacity` and `Scale` (press and fill scale). A `Channel` built for a prop that may not overshoot clamps its value to the range between its start and its target and zeroes the velocity at the bound, for `Spring` and for `Curve` with a `Bezier` ease that leaves 0..1. It does this in every theme, not only in `sober()`, so a `Motion::Spring` is accepted for every `Prop` and cannot break a color. `Motion::Spring` has no `ms`, so a theme cannot promise a fixed duration for it; only `Curve` has one. That is one reason `sober()` is curves only.

**Ambient and loop motion (M4).** A loop is not a value that follows a target, so it is `Motion::Loop`, not a `Channel`. `MotionTheme.ambient` is the *default* loop and the switch: the theme can turn ambient off (`Motion::Off`, `effects.ambient == false`, `enabled == false`) or change `redraw_ms`. The period and shape belong to the component: Spinner sets `Loop { 800, Spin, redraw_ms }` and Skeleton sets `Loop { 1400, Pulse, redraw_ms }` as the default `Transitions` of their Frame (`Transitions::ambient(spec)`), and the theme's `redraw_ms` wins over theirs. A `Loop` is driven by the existing clock of `feedback/ticker.rs:27-61` (`loop_phase`), moved to `motion/ambient.rs`, **which redraws at most once per `redraw_ms` and never every frame**. The per-frame `Channel` path is never used for Spinner and Skeleton, so their redraw cost does not change (`ticker.rs:5`, `spinner.rs:8`).
`MotionDurations` keeps only the two delays (`tooltip_delay_ms`, `submenu_delay_ms`); its four duration fields are deprecated and read through `MotionTheme::standard()` for one release.
User pace (`MotionPace`, `motion/settings.rs:16-75`) still scales whatever the theme gives: durations are divided by `pace.speed()` (`ramp.rs:64`), spring stiffness and damping use `stiffness_scale`/`damping_scale` (`settings.rs:37-52`).

**Precedence**, highest first, in one function (`Motion::resolve`):

1. User reduced motion (`MotionSettings.reduce_motion`, which also honors gpui's `App::reduce_motion`, `settings.rs:156-168`): everything lands at once.
2. `theme.motion.enabled == false`, or the intent's `Motion::Off`.
3. The component's explicit `.transition(intent, motion)` or, on an Overlay, `.enter(motion)` / `.exit(motion)` (caller control, D10, table in 2.8). `Motion::Off` there turns that intent off for this component.
4. The level's default set (which intents and properties a level animates, section 6.5), with the spec from the theme for that intent.

So a caller can make one button slower or stiffer, but cannot force motion on a theme or a user that turned it off. Rule 1 also settles exits: with reduced motion an exit lands at once, so a surface unmounts in the same frame (6.6 rule 5).

### 6.4 The Transition block and the engine

```rust
// blocks/motion/transition.rs
pub enum Prop { Fill, Border, Text, Opacity, Scale, Translate, Size }        // what moves
impl Prop { pub fn may_overshoot(self) -> bool { matches!(self, Prop::Translate | Prop::Size) } }   // D16, 6.3
pub struct Transition { pub intent: Intent, pub props: &'static [Prop], pub motion: Option<Motion> }   // None = theme
pub struct Transitions(Vec<Transition>);
impl Transitions {
    pub fn none() -> Self;
    pub fn pressable() -> Self;        // Hover[Fill,Border,Text] + Press[Fill,Scale]
    pub fn chosen() -> Self;           // pressable + State[Fill,Border,Translate]
    pub fn overlay() -> Self;          // Enter[Opacity,Scale,Translate] + Exit[Opacity]; lives in OverlayData, not FrameData (2.8)
    pub fn ambient(spec: LoopSpec) -> Self;   // Ambient loop, for Spinner and Skeleton (6.3)
    pub fn set(&mut self, intent: Intent, motion: Motion);
}
```

The one engine piece that is new, in U1 `motion/`: **`Channel`**, a value `0..1` (or any `f32`) that follows a target through a `Motion`.

```rust
// motion/channel.rs
pub struct Channel { motion: Motion, value: f32, target: f32, velocity: f32 /* spring only */, clamp: bool }
impl Channel {
    /// `clamp` is `!prop.may_overshoot()` for the props the channel drives (D16). `Motion::Loop` is not a Channel (6.3).
    pub fn new(motion: Motion, start: f32, clamp: bool) -> Self;
    pub fn set_target(&mut self, t: f32);
    pub fn advance(&mut self, dt: f32, settings: &MotionSettings);   // the ONLY place reduced motion and pace are read
    pub fn value(&self) -> f32;        // eased for Curve, physical for Spring; kept between start and target when `clamp`
    pub fn resting(&self) -> bool;
}
```

`Channel` is `Ramp` (`ramp.rs`) generalized: a `Curve` channel is a `Ramp` with a chosen `Ease` instead of the fixed `ease_out_cubic` (`ramp.rs:51`), a `Spring` channel is a `Sprung` (`spring.rs:18`) through `follow_with` (`settings` handled there). `HoverFade`, `PressScale` and `Presence` are rewritten as thin wrappers over `Channel` with the same public API, so existing users and `motion/tests.rs` keep compiling. That removes dup 27's copied `advance/request_frame/resting` trio.

The piece a component actually touches, in U2 (`blocks/motion/animator.rs`):

```rust
/// Keyed per component (Slot::Motion). Owns one FrameClock and one Channel per intent in use.
pub struct Animator { clock: FrameClock, channels: [Option<Channel>; 8] }
impl Animator {
    pub fn get(scope: &Scope, transitions: &Transitions, window: &mut Window, cx: &mut App) -> Option<Entity<Animator>>;
    /// Sets the target only. It needs no `App`: callers reach it with `entity.update(cx, |a, _| a.set(..))` (`&mut App`, m3).
    pub fn set(&mut self, intent: Intent, target: f32);
    /// Ticks the clock, advances every channel, requests the next frame while any moves.
    /// Called from render as `animator.update(cx, |a, cx| a.tick(window, cx))`. `&App` is enough here: it only reads `MotionSettings`.
    pub fn tick(&mut self, window: &mut Window, cx: &App) -> Frame01;
    pub fn amount(&self, intent: Intent) -> f32;
}
```

`Animator::get` returns `None` when the component has no transitions, the theme is off, or reduced motion is on. Then the component takes the static path: gpui's native `.hover()` and `.active()` through `apply_state_style` exactly as today (`style.rs:167-193`). Reduced motion therefore costs nothing per frame and cannot disagree with the engine, because `Channel::advance` also lands at once if it is called (`ramp.rs:57`). Switching reduced motion on while the pointer is over a control (m5): `Animator::get` is asked every render, so the next render after the setting flips returns `None`, drops the blended style and uses the native `.hover()` path, which shows the right state for the pointer position at once. Switching it off again creates the animator at its resting value for the current hover state (no fade-in from zero). Both directions have a test (9.9).
One clock per component (dup 28 removed: Card and Popover each own `FrameClock` + `MotionSettings::from_app` + `request_frame` today).

### 6.5 How a Frame carries transitions, and the defaults of each level

`FrameData.transitions` (section 2.3) holds the set. `ControlData::wire` reads the animator and applies the result:

- **Fill, border, text color** (Hover, Press, State): `StateStyle::blend(from, to, t)` lerps the color fields of two resolved layers (`bg`, `border_color`, `text_color`, opacity; non-numeric fields switch at `t >= 0.5`). `apply_animated_state_style` replaces `apply_state_style`'s `.hover(..)`/`.active(..)` with the blended refinement, so gpui's native instant hover is not applied twice. Hover and pointer leave come from the one hover listener that `ControlData::wire` owns (D13, 2.5): its closure calls `animator.update(cx, |a, _| a.set(Intent::Hover, target))` and then `window.request_animation_frame()` (the call behind `request_frame_if_needed`, `motion/mod.rs:60`), then calls the subscribers of `Control::on_hover`. No component installs its own listener. The subscribers of `Row` (Menu submenu timers) and of any component see the same `bool` the animator saw.
- **Scale, translate, opacity** (Press, Enter, Exit): applied as style (`PressScale::apply` exists, `press.rs:90`; `Entrance::apply`, `effects.rs:236`).
- **Size, position** (Layout): through `Flight` or `Smooth` (section 6.9).

Defaults by level (the answer to "each level brings defaults"):

| Level | Intents it brings | Properties |
|---|---|---|
| Frame | none (carries the set, brings nothing) | |
| Container | none; Card adds Hover via Pressable | |
| Control | none (a Control may be non-interactive) | |
| Pressable | Hover (D5, M4), Press | Fill, Border, Text; Scale only when `effects.press_scale` and the component asked (Card: `PressStrength::Card`, as today in `card.rs`) |
| Chosen | Hover, Press, State | plus the mark: Switch thumb position is the State channel (replaces keyed `thumb`, `switch.rs:101`), Checkbox fill and glyph, Radio dot scale |
| Row | Hover, Press, State | Fill (`RowTint` fade); selected indicator slide is Layout |
| FieldBox | Hover, State | Border color fade (focus, invalid) |
| Overlay | Enter, Exit | Opacity, Scale, Translate (D10) |
| Scroll and paging containers (ScrollArea, Carousel, Tabs) | Content | section 6.8 |

### 6.6 Hybrid ownership (D10)

The component animates by default. A caller takes control with two builders:

```rust
// FrameData (all levels): change the spec, or turn it off
button.transition(Intent::Hover, Motion::Curve { ms: 200, ease: Ease::OutExpo })
button.transition(Intent::Hover, Motion::Off)
button.still()                                              // all intents off

// Overlay only: the caller owns mount and fade
let presence = Presence::new(open, m.enter_ms, m.exit_ms);  // caller-owned, as Modal wants today
popover.presence(&presence)
```

Rules:

1. Default: the component creates a keyed `Animator`/`Presence` and advances it itself. The caller passes `open(bool)` and nothing else (Popover already works this way: `popover.rs:219-310`).
2. `.transition(intent, motion)`: same owner (the component), a different spec (or `Off`).
3. `.presence(&p)` on an Overlay: the caller owns mount and opacity. The Overlay does not create a `Presence`, it reads `p.mounted()` and `p.opacity()` (`presence.rs:68-78`) and draws accordingly. The Disclosure `open` is still the caller's (controlled).
4. **Modal moves to this model.** Today the caller must own a `Presence` and pass `Modal::opacity(f32)` (`modal.rs:18-19`, `:189-191`, applied at `:272`). After: `Modal::new(id, title).open(bool)`: it keeps itself mounted through the exit and fades with the theme's Enter/Exit (scrim fades with it). `opacity()` stays one release as a deprecated alias of `.presence(..)` with a fixed value. A caller who wants the old control uses `.presence(&p)`. A caller that still owns a `Presence` for a Modal and also does not call `.presence(&p)` would fade twice (its own opacity and the Modal's), so that is a breaking change (8.1 #14).
5. **Exit under reduced motion (review note).** `Animator::get` returns `None` when motion is off or reduced (6.4), so there is no exit to wait for. `OverlayData::host` applies one rule: when the Exit motion resolves to `Off` (user reduced motion, `enabled == false`, `Motion::Off` for Exit), the surface is mounted exactly while `Disclosure.is_open`, with no `Presence`, and the focus return of `Dismiss` runs in the same frame. Otherwise the surface stays mounted until the Exit channel rests. A caller-owned `.presence(&p)` needs no rule, because `Presence` is a `Ramp` that already lands at once under reduced motion (`ramp.rs:57`), so `p.mounted()` is false in the same frame. Test: open, then close with reduced motion on, and assert that the surface is gone after one frame and focus is back on the trigger.
6. **Presence per item needs a key (review note).** List insert and remove motion (6.8) mounts a `Presence` per item. That needs an item identity the lists do not have everywhere: `Menu` rows and `NavBar` rows are positional today, `NavBarItem` has an `id: usize` (`nav_bar.rs:52`), `Tab` has a string id (`tabs.rs:65`). Rule in 6.8.

### 6.7 Housekeeping the engine needs

- Rename the two `Smooth` types (dup 29): the corner trait `surface::Smooth` (`surface/smooth.rs:18`) becomes `SmoothCorners`, `motion::Smooth` (`motion/smooth.rs:31`) stays. Both are `pub`, so this is a breaking rename, with a deprecated re-export for one release.
- `Entrance` and `Exit` share about 90% of their builder surface (`effects.rs:100-243` vs `:261-380`). They become `Effect { dir: In | Out }` over a `Channel`, with the old names as aliases. Only if phase 5 has time; it is not needed by other phases.

### 6.8 Content motion (M4: Carousel, Tabs, lists, counters) and ambient

**Carousel slide (m2).** A page move is one offset change today, and it jumps: "a page jumps at once, also when motion is allowed" (`carousel.rs:17-18`; `page()` calls `handle.set_offset`, `:60-70`). `SmoothScroll` is the answer and the only one: no `Channel` is added for Carousel. The real API (`scroll/smooth_scroll.rs`): `SmoothScroll::new(&handle)` (`:53`), `scroll_to(x, y)` (absolute distance from the start, clamped, `:72`), `scroll_by`, `page(direction)` (vertical, 0.9 share, `:102`), and the owner calls `tick(window, cx)` once per render (`:108`). It holds its state in `Rc<RefCell<State>>`, not in a keyed entity, and has its own `Sprung`. So Carousel: keeps the `SmoothScroll` in keyed state (`Scope::slot(Slot::Scroll, ..)` making `SmoothScroll::new(&handle)` on first use), computes the target with `ScrollMath::page_offset(.., share = 0.8)` (Carousel's own share, `carousel.rs:33-35`), calls `smooth.scroll_to(-target.x, 0)`, and calls `smooth.tick(window, cx)` in render. Keyboard Left/Right, the two arrows and a future swipe all go through one `go(dir)`. With `Animator::get` returning `None` (reduced motion or theme off), `go` calls `handle.set_offset` as today, so the jump stays. `Intent::Content` does not drive the Carousel; it only decides, through `Motion::resolve`, whether `go` glides or jumps. The spring of `SmoothScroll` is not the theme's `Content` spring (shortcut: `SmoothScroll` has its own default `Sprung`, upgrade when `Springs` gets a position preset, see the comment at `smooth_scroll.rs:54`).

**Tabs panel change (D14, review B2).** The cross-fade really happens: the old panel fades out and the new one fades in, so both are built during the swap. The API changes, and the change is breaking (8.1 #11):

```rust
// structure/tabs.rs. Before: pub fn content(mut self, content: impl IntoElement) -> Self   (tabs.rs:432)
pub type TabKey = SharedString;                          // the `Tab` id (`Tab::new(id, label)`, tabs.rs:65)
pub fn content(mut self, build: impl Fn(&TabKey, &mut Window, &mut App) -> AnyElement + 'static) -> Self
```

The builder is stored as `Rc<dyn Fn>` and must be repeatable: it is called for the current tab on every render, and for the previous tab as well while the swap runs. Callers that captured one built element move that code into the closure; callers whose content captures app state clone what they need into the closure (the common case today). Ids of focusable parts inside a panel must include the `TabKey`, so two panels alive together do not share an id; `ContentSwitch` scopes the panel root by key (`(tabs id, key)`) but cannot rename the caller's inner ids (rule in the Tabs doc comment, test in 9.9).

```rust
// blocks/motion/content.rs
pub enum Swap { Fade, Slide(Axis), Rise }
pub struct ContentSwitch { id: ElementId, key: SharedString, swap: Swap, direction: Option<i8> }
impl ContentSwitch {
    /// `build(key)` is called for the current key always, and for the previous key while the Content channel runs.
    pub fn render(self, build: &dyn Fn(&SharedString, &mut Window, &mut App) -> AnyElement,
                  window: &mut Window, cx: &mut App) -> AnyElement;
}
```

It keeps the previous `key` in keyed state. While the `Content` channel is not resting it draws both panels in a stacked `relative` box: the outgoing one `absolute`, faded out (opacity 1 to 0, and translate for `Slide`), inert (`aria_hidden`, and a hitbox-blocking sibling on top so it takes no pointer input and no focus) and the incoming one faded in (0 to 1). Direction follows the tab order. The box is as large as the larger panel during the swap. When the channel rests, only the new panel is built. With `Animator::get == None` (reduced motion, theme off, `Motion::Off`), only the current panel is built and swapped at once, so the common case costs one call of the builder, as before. The Content channel is clamped (D16: opacity never leaves 0..1). R8 is now a contract of the API, not an opt-in shortcut.

**Lists.** Insert and remove use a `Presence` per item (6.6 rule 6), and `Cascade` for the initial stagger (`cascade.rs`). **Item identity:** a list gets insert/remove motion only if its items have a key (`ItemKey`, any `Hash`: `NavBarItem::id`, `Tab` id, `ToastCard` id, a new `MenuItem::key(..)`). The list keeps in keyed state the keys of the last render and, for a key that is gone, the last `Clone` of the item's *data* (not an element; gpui elements cannot be snapshotted, which is also why Tabs needed a builder), and renders that data as a leaving row until its Exit `Presence` rests. So it works for data-driven lists (NavBar, Menu, toast host) and not for lists of caller-built elements (Carousel children, `Container` children): those get Enter only. Positional items (no key) get no per-item motion; the list as a whole can still fade. Reorder uses `Flight` (FLIP: last bounds via `BoundsProbe`, section 6.9). VirtualList rows are out of scope (virtualized rows have no stable mount). Folding a NavBar group animates its height through `Smooth`.

**Counters and values.** `Rolling` is a `Channel` on the value itself (`Rolling::new(value)`, `.set(target)`, `.value()`): a number that counts to its target through the `Content` motion; used for Clock/DurationTotal and slider bubble text. It uses `Springs` for the bubble (already in P 9.2). A counter is `clamp = false` (a number may pass its target by a digit only if the curve does, and `Rolling` rounds at the end).

**Ambient (M4, M5).** Spinner (800 ms) and Skeleton (1400 ms pulse) use the ticker in `feedback/ticker.rs:27-61`. They already honor reduced motion: `ticker.rs:41-42` returns phase `0.0` when `reduce_motion.is_active()`, and `skeleton.rs:6` and `spinner.rs:8` say so. So there is no reduced-motion work here. They become `Motion::Loop` on `Intent::Ambient` (6.3): same clock, same redraw limit (`redraw_ms`, default 50, never every frame), with the period and shape given by the component and the on/off by the theme. When `enabled` is false, `effects.ambient` is false or reduced motion is on, Spinner draws a static arc and Skeleton a static fill, as today with reduced motion.

### 6.9 Layout transitions (M1)

`Flight` (`flight.rs:39-101`) already interpolates a rect from the last to a new one; `Smooth` (`smooth.rs:31-199`) drives one layout property by a spring. Attached to a Frame as `Intent::Layout`:

- **Known target** (NavBar collapse width, SidePanel width, group fold height): `Smooth::width/height` in the component's keyed `Animator`. The width jump of the collapsed NavBar (inventory 1.3) becomes a spring.
- **Unknown target** (auto-sized boxes, reorder, and a Tab underline that follows the selected tab; there is no such underline in `tabs.rs` today, so it is a new feature of phase 6, not a migration): `BoundsProbe` records bounds each frame; a change from the previous bounds starts a `Flight` from old to new. Limit (shortcut): the first frame after a change draws at the new place and the next frames correct it, so one frame can flash. If that is visible, measure in `prepaint` with a custom element; that is a phase 6 spike, not a promise.

### 6.10 Reduced motion and theme off, in one place

`Channel::advance` reads `MotionSettings` (pace and reduce). `Motion::resolve` reads `theme.motion.enabled` and the intent's `Off`. `Animator::get` checks both and returns `None` so that the static path is chosen. Nothing else in blocks or components reads `MotionSettings::from_app`. Today six component files read it by hand: `controls/switch.rs`, `feedback/ticker.rs:41`, `overlay/popover.rs:282`, `scroll/smooth_scroll.rs`, `scroll/scrollbar.rs`, `structure/card.rs:319`. The ones that stay (ticker, smooth_scroll, scrollbar, which own their own clocks) move under `motion/` in phase 6, and a grep for `MotionSettings::from_app` outside `blocks/motion` and `motion/` is a review check in phase 6 and phase 7.

---

## 7. Example API: five components in the new model

Short, not compiled. Signatures match section 2. `cx.theme()` is `ThemeContextExt`.

### 7.1 Button (Pressable)

```rust
#[derive(IntoElement, Block)]
#[block(level = Pressable)]
pub struct Button {
    base: PressData,
    content: Content, variant: ButtonVariant, shape: ButtonShape,
    look: Look, flags: Flags, reserve: Vec<Msg>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<Msg>) -> Self {
        let mut base = PressData::new(id, Role::Button);        // Layer::Control, Radius::Md, Transitions::pressable()
        Self { base, content: Content::default().label(label), variant: Default::default(), .. }
    }
    pub fn variant(mut self, v: ButtonVariant) -> Self { self.variant = v; self }   // component-specific stays inherent
}

impl RenderOnce for Button {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        // Variant fills the state layers; caller's .style(..) overlays them (button.rs:242 today).
        self.base.control.states = resolve_style(self.variant, &self.look, &self.flags, theme)
            .overlay(&self.base.control.states);
        let root = div().flex().flex_row().items_center().justify_center();
        let root = self.base.root(root, window, cx);             // id, role, name, ring, layers, hover/press, click, tooltip
        self.fill_content(root, theme)                            // leading, icon, TextCell label, detail, trailing
    }
}
// call site, unchanged:  Button::new("save", "Save").variant(ButtonVariant::Primary).size(Size::Lg).on_click(..)
```

Gone from `button.rs`: the manual `interactive(..)`, `.focus_visible(..)` with `theme.focus_ring` (`:457`), `apply_state_style` (`:458`), the click guard (`:384-388`), the tooltip wrapper (`:466-475`), the `frame()` radius/border/height code (`:313-327`, now `FrameData::paint` + `Size`). `button_style.rs` keeps the variant tables.

### 7.2 TextInput (FieldBox)

```rust
#[derive(IntoElement, Block)]
#[block(level = FieldBox)]
pub struct TextInput { base: FieldData, value: String, placeholder: Option<Msg>, multiline: bool, on_change: Option<..> }

impl TextInput {
    pub fn new(id: impl Into<ElementId>, value: impl Into<String>) -> Self {
        Self { base: FieldData::new(id, Role::TextInput).variant(FieldVariant::Ground), .. }   // D1
    }
}
impl RenderOnce for TextInput {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.base.own_focus();                                   // keyed focus handle (dup 3)
        let edit = self.edit_state(window, cx);                  // input/edit.rs, unchanged
        let field = self.base.box_(window, cx)                   // Ground layer, invalid border, disabled fill, ring
            .on_key_down(move |ev, w, cx| keys::handle(&edit, ev, w, cx));      // editing keys stay in input/keys.rs
        field.children([prefix, text_cell(value_or_placeholder), clear_button, suffix])
    }
}
```

Now `TextInput::new(..).size(Size::Sm).invalid(true).disabled(false)` all come from traits. `.size()` is new (D6).

### 7.3 Card (Pressable, inert without a handler)

```rust
#[derive(IntoElement, Block)]
#[block(level = Pressable)]
pub struct Card { base: PressData, media: Option<AnyElement>, eyebrow: Option<Msg>, title: Option<Msg>,
                  description: Option<Msg>, action: Option<AnyElement>, children: Vec<AnyElement>, selected: bool }

impl RenderOnce for Card {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        // defaults: Layer::Surface, Radius::Md, pad S4, press_scale Card only when clickable
        let root = self.base.root(div().flex().flex_col(), window, cx);
        ChosenMark::select(self.selected).wire(root)                       // aria_selected + accent border
            .children(self.media)
            .child(Note::new(self.title, self.description).eyebrow(self.eyebrow))
            .children(self.children).children(self.action)
    }
}
```

`Card` loses its own `PressState`/`FrameClock`/`press_scale_now` (`card.rs:40-41,319-327`); its hover is the Pressable default (`RowTint` is the fill), and its press scale is the `Press` intent with `PressStrength::Card`. Tile and circle are `.radius(Radius::Full)` and a size, not separate code paths.

### 7.4 Dropdown (FieldBox + Overlay)

```rust
#[derive(IntoElement, Block)]
#[block(level = FieldBox, field = base)]
#[block(level = Overlay, field = overlay)]
pub struct Dropdown { base: FieldData, overlay: OverlayData, options: Vec<Choice>, selected: Option<usize>, on_select: Option<..> }   // not generic, as `dropdown.rs:65`

impl RenderOnce for Dropdown {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = self.overlay.state(window, cx);                        // DisclosureHandle, cloned into handlers (5 rule 4)
        // trigger hover is a Control subscriber: self.base.on_hover(..) (D13), never gpui on_hover
        let gen = open.generation(cx);                                   // fresh menu state per opening (dropdown.rs:196-200)
        let trigger = self.base.box_(window, cx)
            .aria_expanded(open.is_open(cx))
            .on_click({ let o = open.clone(); move |_, _, cx| o.toggle(cx) })
            .on_key_down({ let o = open.clone(); move |ev, _, cx| if matches!(KeyIntent::from_key(&ev.keystroke.key, ev.keystroke.modifiers, Axis::Vertical, dir), Some(KeyIntent::Prev | KeyIntent::Next)) { o.open(cx) } })
            .child(text_cell(self.selected_label())).child(chevron());
        let menu = Menu::new(Scope::new(&id).fresh(gen), self.menu_items()).roving(RovingMode::ActiveDescendant);
        self.overlay.host(Some(trigger.into_any_element()), menu.into_any_element(), window, cx)   // Floating + Dismiss + focus claim + Presence
    }
}
// call site: Dropdown::new("size", options).selected(i).size(Size::Sm).placement(Placement::BottomStart).on_select(..)
```

The derive supports generics (3.1), so a generic component works too; this example is the real, non-generic type (M8). Gone: `SelectState` (open, opens, focus) and its `show/close`, the popover wrapper, the Escape/outside code, focus return (`dropdown.rs:196-297`); `MenuButton` is the same with `Pressable` trigger and shares the host.

### 7.5 Carousel (Container + ScrollMath + SmoothScroll)

```rust
#[derive(IntoElement, Block)]
#[block(level = Container)]
pub struct Carousel { base: ContainerData, items: Vec<AnyElement>, handle: Option<ScrollHandle>, share: f32 }   // share 0.8 (carousel.rs:33-35)

impl RenderOnce for Carousel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scope = Scope::new(&self.base.id());
        let handle = self.handle.unwrap_or_else(|| scroll_math::keyed_handle(&self.base.id(), window, cx));
        // SmoothScroll keeps its state in Rc<RefCell<..>> (smooth_scroll.rs:46-50), so it is kept in keyed state as a value.
        let smooth = scope.slot(Slot::Scroll, window, cx, |_, _| SmoothScroll::new(&handle)).read(cx).clone();
        smooth.tick(window, cx);                                             // once per render (smooth_scroll.rs:108)
        let glide = Animator::allows(&scope, Intent::Content, window, cx);   // false: reduced motion or theme off, then the jump of today
        let (can_prev, can_next) = (EdgeFade::has_more(FadeEdge::Left, &handle), EdgeFade::has_more(FadeEdge::Right, &handle));
        let go = { let (handle, share) = (handle.clone(), self.share); move |forward: bool| {
            let to = scroll_math::page_offset(handle.offset().x, handle.max_offset().x, handle.bounds().size.width, forward, share);
            if glide { smooth.scroll_to(-to, px(0.)) } else { handle.set_offset(point(to, handle.offset().y)) }
        } };
        self.base.root(cx).role(Role::Group)
            .on_key_down({ let go = go.clone(); move |ev, _, cx| if let Some(i @ (KeyIntent::Prev | KeyIntent::Next)) = KeyIntent::from_key(..) { go(i == KeyIntent::Next); cx.stop_propagation() } })
            .child(IconButton::new(prev_id, "‹").size(Size::Sm).radius(Radius::Full).disabled(!can_prev).aria_label("greece-carousel-previous").on_click(..))
            .child(strip(items, &handle))                                      // overflow_x_scroll + EdgeFade x2
            .child(IconButton::new(next_id, "›")..)
    }
}
```

`NavButton` (`carousel.rs:200-290`, about 90 lines with its own ring, hover and press tints) is deleted. The only thing left specific to Carousel is the strip, the page share (0.8) and the two fades. The slide itself is the small change the comment at `carousel.rs:17-18` already asks for; no `Channel` is involved (6.8). `Animator::allows` is a read-only form of `Animator::get` that does not create an entity.

---

## 8. What changes for users of the framework

### 8.1 Breaking changes (source)

| # | Change | Migration | Cite |
|---|---|---|---|
| 1 | Builder methods (`disabled`, `aria_label`, `focus_handle`, `style`, `on_hover`, `layer`, `size`, ...) come from traits. Callers need `use greece_ui::prelude::*;` | one import; `greece` facade re-exports the prelude | section 3.4 |
| 2 | `props!` macro removed (it is `pub(crate)`, so only in-crate code) | none for apps | `interactive.rs:64` |
| 3 | **`ButtonSize` is renamed `Size`, with no alias (D19).** `Small`, `Default`, `Large` become `Sm`, `Md`, `Lg`. A `type` alias could not carry the variants (`ButtonSize::Small` in a pattern), so none is offered | search and replace in 12 lines outside the button files, phase 1 | `button_style.rs:36-93`, section 4.1 |
| 4 | `Modal::opacity(f32)` deprecated; use `.open(bool)` or `.presence(&p)` | see 6.6 and #14 | `modal.rs:189` |
| 5 | Popover, Popup, Dropdown, MenuButton share `open(bool)` / `default_open` / `on_open_change`; Popup's `at: Option<Point>` is `Anchor::Point` | old methods kept as aliases until phase 7 | inventory 2.3 |
| 6 | `surface::Smooth` (corner trait) renamed `SmoothCorners` | deprecated re-export until phase 7 | `surface/smooth.rs:18` |
| 7 | `metrics.motion.{hover,press,enter,exit}_ms` deprecated; use `theme.motion` | `MotionDurations` keeps the two delays | `metrics.rs:58-84` |
| 8 | `selected` on OptionCard and Card and `toggled` on Button get the `Chosen` vocabulary. Button and Card are not `Chosen` (2.2), so they get two hand-written forwarders each, `chosen(bool)` and `mixed()`, that set their `ChosenMark` (Button: `button.rs:375-381`). Old names stay as aliases until phase 7 | none required | D3, 2.2 |
| 9 | `Theme.border_focused` is removed in phase 7. Focus reads `focus_ring` (D2) and the hover border reads the new `border_hover` (D15). 20 read sites in 17 files change (4.1). Theme packs that set `border_focused` must set `focus_ring` and `border_hover` | set the two fields | section 4.1 |
| 10 | Constant element ids become derived from the parent id (`"greece-tab-panel"`, `"greece-separator"`) | tests that look up those ids change | dup 30 |
| 11 | **`Tabs::content` takes a builder** `Fn(&TabKey, &mut Window, &mut App) -> AnyElement` instead of one built element (D14) | move the panel code into the closure. Callers: `greece-gallery/src/demos/structure.rs:300`, `greece-ui/tests/a11y_structure.rs:24`, the doc comment at `tabs.rs:27` | `tabs.rs:432`, 6.8 |
| 12 | `Theme` gets two public fields, `motion` and `border_hover`. `Theme` is a public struct (`tokens.rs:45`), so a literal `Theme { .. }` no longer compiles; `ThemeOverrides` gets both as `Option`. `MotionTheme`, `Motion`, `Ease`, `SpringSpec`, `LoopSpec`, `LoopShape`, `Effects` derive `Clone, Debug, PartialEq` (`Theme` derives `PartialEq`), and `CubicBezier` needs the same | use `..Theme::default()` or `with_overrides` | `tokens.rs:45-98`, 6.3 |
| 13 | Public paths move: `Placement` (from `popover.rs`), `EdgeFade` (from `list/`), `DismissSource` (from `modal.rs:74`), the per-file `Handler` aliases (5 files) to `blocks::Callback` | re-exports at the old paths until phase 7, then removed | 4.2, 2.8 |
| 14 | `Modal` mounts itself through its exit. A caller that owns a `Presence` for a Modal and passes `opacity()` gets a double fade unless it switches to `.presence(&p)` | see 6.6 rule 4 | `modal.rs:189-272` |
| 15 | Hover and press change from gpui `.hover()` / `.active()` to animated state. A `.style()` hover refinement that is not a color or an opacity (border width, shadow) snaps at 50% of the fade instead of at once (R2). Visible for callers who wrote one | none needed unless the look matters; `.transition(Intent::Hover, Motion::Off)` restores the snap | `style.rs:167-193` |
| 16 | Downstream crates lose inherent methods too: `greece-core`, `greece-gallery` and `crates/greece` call `.disabled()`, `.aria_label()`, `.style()` on components and need the prelude import | counted by the workspace check of each phase gate, not only `greece-ui` | 3.4 |
| 17 | `Control::on_hover(cb)` is the only way to hear hover on a Control (D13). Code that put gpui `on_hover` on a component's returned element no longer compiles or panics in debug | use `.on_hover(cb)` on the component | 2.5 |

### 8.2 Behavior and look changes (no compile error)

The last column says in which phase of section 9 the change lands. Every one is its own commit, so it can be reviewed and reverted alone (M1).

| # | Change | Why | Decision | Phase |
|---|---|---|---|---|
| 1 | Tabs, NavBar, NavGroup, OptionCard groups and PageDots are one tab stop. Tab skips the rest, arrows move inside, Home/End work | WAI-ARIA | D4 | 5 |
| 2 | Every Pressable fades its hover fill over 120 ms and its press over 90 ms | default hover motion | D5 | 6 |
| 3 | Left/Right arrows swap in right-to-left locales in every roving or stepped component | `KeyIntent` takes `TextDir`; adopters pass `Ltr` until this phase | G4 | 5 |
| 4 | TextInput and OtpInput draw on `ground` (`control_quiet`), not `surface` | P 7.3 says ground | D1 | 4 |
| 5 | Focus ring color is `focus_ring` at all 19 `focus_visible` sites; 13 of them changed from `border_focused`. The two text-field focus borders (`text_input.rs:257`, `otp.rs:240`) change too. Hover borders keep their color through `border_hover` (default = old value) | one token | D2, D15 | 1 |
| 6 | Carousel pages slide; Tabs panel change cross-fades; toasts and data-driven list rows can animate; NavBar collapse springs | content and layout motion | M1, M4, D14 | 6 |
| 7 | Modal stays mounted through its exit and fades with the scrim | hybrid ownership | D10 | 6 |
| 8 | A blank name gives initials `"?"` in both Avatar and Skeleton (Skeleton gave `""`) | one `initials()` | dup 19 | 2 |
| 9 | `Size` on TextInput, Dropdown, Slider, Switch, Tabs. Default `Md` is today's height, no visible change | D6 | D6 | 1 |
| 10 | With reduced motion or a theme with motion off, everything is instant and no per-frame work is done | static path | M3 | 6 |
| 11 | On a sober theme nothing springs and nothing scales or rises (curves only) | D16 | D16 | 6 |

Phases 2 and 3 change no look or behavior except #8 (phase 2). Phase 1 changes #5 and #9, phase 4 changes #4, phase 5 changes #1 and #3, and phase 6 changes #2, #6, #7, #10 and #11.

### 8.3 Theme authors

New optional `motion` in a theme (a `MotionTheme` with per-intent `Motion`, `effects` and `enabled`; missing means `standard()`) and new `border_hover`. A theme that wants no motion sets `enabled: false`. **Loader (m8):** `Theme` has no `serde` derive and there is no theme-file loader in this workspace (no crate `Cargo.toml` lists serde). A "pack" here is a Rust `ThemeOverrides` (`theme/overrides.rs`, used by `settings/appearance.rs:123`), so `motion: Option<MotionTheme>` and `border_hover: Option<Hsla>` come through `define_theme!` with no parsing. If a file loader exists outside this repo (Kiro Crew's theme packs are a different system), it must parse `MotionTheme` itself. That is out of scope and named here so nobody assumes it.

### 8.4 greece-core

`RegionResizer` and the shell kit draw their grip through `ResizeGrip`; the shell middle row and footing use `text_cell` (D12). No public shell API changes. `greece_core::motion` is already a re-export (P 9.2), so `Channel`, `Transition` and `MotionTheme` appear there too.

---

## 9. Migration plan

### 9.1 Rules for every phase

1. Every phase ends at the merge queue (`/tmp/greece-enqueue.sh <worktree> <branch> <pkgs...>`, lands on `unestable-dev`, workspace check plus the named packages' tests, G6 notes the script is not in the repo). A red phase does not start the next one, except where 9.2 says a step is independent (D17).
2. **Looks and behaviors (M1).** Only the changes in the last column of 9.2 (rows of 8.2) change a look or a behavior, in the phase named there and in no other. Each is its own commit. A phase whose column says "none" is a pure refactor and is reviewed as one. Phases 1, 2, 4, 5 and 6 are not pure refactors, and this document does not claim so.
3. **One writer per file per phase (M6).** Each agent owns the listed files only (P 15, P 11.3 convention). Two agents never edit the same file in one phase. Phase 0 freezes, until phase 7: `lib.rs`, `blocks/mod.rs` with its prelude, every `blocks/*/mod.rs`, `components/mod.rs`, every `components/*/mod.rs`, and `greece-macros/src/lib.rs`. To make that possible, phase 0 creates **every new file of the plan as an empty stub**, declares it in those `mod.rs` files, adds the prelude lines, adds the `derive_block` entry in `greece-macros/src/lib.rs` (calling a stub `block::expand`), and leaves re-export shims at the old paths that a later phase would move: `list/edge_fade.rs`, `Placement` in `popover.rs`, `DismissSource` in `modal.rs`. Moving a type is then "the block file gets the code, the old file keeps a `pub use`", never an edit of a `mod.rs`. The integrator owns the `mod.rs` files again in phase 7, when the shims are deleted.
4. **Tests move with adoption (M6).** A block author writes new tests in the new block file, with the case tables copied from the old ones. The old test in the old file is deleted by the agent that owns that old file, in the same commit that makes the file use the block. A block author never edits `menu/nav.rs`, `tabs.rs`, `radio.rs`, `page_dots.rs` or `selection.rs`.
5. **Per-file order.** A file that several phases touch is written by one agent per phase, and the next phase's agent starts on that file only when the previous phase's commit for it has merged. The gate is per file, not per phase (so phase 5 does not wait for all of phase 4). The chain for the shared files is in 9.11.
6. Each agent runs only its own package's tests at the end (learned rule), no extra probe runs.
7. Old tests are the safety net. The existing tests that must keep passing in every phase: `crates/greece-ui/tests/` `a11y_tree.rs`, `a11y_buttons.rs`, `a11y_toggles.rs`, `a11y_text_entry.rs`, `a11y_select.rs`, `a11y_overlay.rs`, `a11y_overlay_modal.rs`, `a11y_structure.rs`, `a11y_navbar_groups.rs`, `a11y_pagedots.rs`, `a11y_slider.rs`, `a11y_scroll.rs`, `a11y_list.rs`, `a11y_data.rs`, `a11y_feedback.rs`, `a11y_text.rs`, `a11y_interaction.rs`, `a11y_window_controls.rs`, `a11y_settings.rs`, `a11y_surface.rs`, `a11y_keyboard.rs`, `a11y_coverage.rs`, `scroll_horizontal.rs`, `scroll_layout.rs`, `icon_render.rs`, `a11y_format.rs`, plus `ui/src/motion/tests.rs` and `crates/greece/tests/end_to_end.rs`. Phases 4, 5 and 6 update the tests whose behavior is listed in 8.2, and say which.

### 9.2 Order (D17: each step at the earliest phase its dependencies allow)

| Phase | Blocks and levels | Dups removed | Look or behavior change (8.2) |
|---|---|---|---|
| 0 | Scaffold (all stubs, shims, freezes), **spike** on a throwaway branch (9.3) | none | none |
| 1 | Layer, Shape, Size (renamed from `ButtonSize`, D19), FocusRing, Frame, Control (with `on_hover` and `hover_mode`, D13), Pressable, derive (with generics and `via`), Callback, child_id. **In parallel, no dependency on the levels (D17): T1 `Channel` engine in `motion/` (clamp, `Loop`), T2 `MotionTheme` and `border_hover` in `theme/`.** Adoption of `Control`/`Pressable`/`Frame` by every group | 3, 4 (part), 9, 10, 24, 30, identity boilerplate (16 files), props users (8) | #5 focus token (13 sites and two field borders), #9 `Size`. `border_hover` keeps hover colors. Nothing reads `theme.motion` yet |
| 2 | Pure blocks, all new files (no levels needed): KeyIntent, Step, **Roving block (R1)**, ScrollMath, Delay, DragValue, RowTint, TextCell, StatusMark, EdgeFade, ResizeGrip, **Disclosure, Dismiss, Floating, `state.rs` (O1 blocks, not the Overlay level)**. **T3 Animator** after the spike passes, as inert code (its level defaults are `Transitions::none()`, 9.9). Adoption of the pure blocks, with `TextDir::Ltr` | 1, 6, 7, 11 (part), 13 (pure part), 15, 16, 18, 19, 20, 21, 26 | #8 blank initials `"?"` only |
| 3 | Overlay level; adoption by popover, popup, menu, dropdown, long press, focus trap, Modal (Dismiss and FocusClaim only, `opacity()` stays) | 2, 12, 13, 14 | none |
| 4 | Chosen, Row, FieldBox and adoption. `EmptyState` in Table (dup 25) | 3, 4, 5, 8, 11, 25 | #4 Ground for text fields |
| 5 | Adoption of Roving by RadioGroup, PageDots, Tabs, NavBar, NavGroup, OptionCard, Table, VirtualList, Menu, and the locale `TextDir` | none by number; removes the three focus mechanisms | #1 one tab stop, #3 RTL |
| 6 | Motion on: level defaults of Hover/Press/State/Enter/Exit switched on, Modal, content and layout motion, Tabs builder (D14), Carousel glide, ambient `Loop` | 27, 28, 29 | #2, #6, #7, #10, #11 |
| 7 | greece-core adoption, deprecation sweep, remove shims and `border_focused`, docs, gallery | | none |

Reasoning: phase 1 touches 10 dups and 24 files of identity boilerplate, the largest block of repetition, and every later level needs `Frame` and `Control`. The engine and the theme (T1, T2) only need U1 files, so they start with phase 1 and are ready when the levels are; they change no look while nothing reads them. Phase 2 is parallel: the new behavior blocks, including `Roving` and the three overlay blocks (`Disclosure`, `Dismiss`, `Floating`), need only `KeyIntent`, `Step`, `Callback` and plain types, not a level. Only the *adoption* of `Roving` waits for the files' own group phases, and only the `Overlay` level waits for phase 1's `Layer`. Motion defaults are switched on last (phase 6), so one phase owns the visible motion changes.

### 9.3 Phase 0: design gate, scaffold and spike

1. Owner approves this document and decides the open questions of section 10 that block phase 1 (2, 3, 4).
2. Scaffold (serial, integrator): the `blocks/` tree with every file as a stub, the `prelude`, the shims of 9.1 rule 3, `extern crate self as greece_ui;`, the `greece-macros` dependency, the `greece-macros/src/lib.rs` entry with a stub, and `crates/greece-ui/clippy.toml` (5 rule 4). One commit, workspace check only.
3. **Spike (one throwaway branch, no merge, runs in parallel with phase 1).** It gates only T3 (the `Animator`) and the switch-on of Hover in phase 6. It does not gate T1, T2, the levels, the derive or any adoption (D17). It tests, in a `gpui` test (`testing.rs`), a `Pressable` with an `Animator` for Hover:
   - (a) `Control::on_hover` wired by the one listener plus `request_animation_frame` re-renders the owning view and settles, without a parent notify;
   - (b) **two subscribers on one Control** (the animator and a Menu-row-like callback) in a **debug build**: no `debug_assert` at `interactivity.rs:744`;
   - (c) `hover_listener_mode`: in `Pointer` mode a key press clears the hover target and the fade goes out; in `Always` mode it does not. Record what the listener reports on key input;
   - (d) **re-render cost (m4):** each frame of a fade re-renders the whole owning view (`request_animation_frame`, `motion/mod.rs:60`). Measure a view with 1, 50 and 200 buttons with one fading: render calls per frame, and the time of a frame in a release build, against the same view with no fade. Record the numbers. Proposed bar: under 1 ms per frame of added cost for one fading button in a 200-button view (open question 11). If it fails, the fallback is a keyed child entity per Pressable that `cx.notify()`s only itself, so only the button re-renders. That changes 6.5 but not the `Control` API;
   - (e) **reduced motion switched on while hovered (m5):** flip `reduce_motion` with the pointer over a control. The next render has no `Animator` and the hover style is the native one, right for the pointer position. Flip back, and the fade resumes without a jump to zero.
   If (a) fails, 6.5 uses the keyed-entity fallback. The result is a paragraph added to this document, with the numbers of (d).

### 9.4 Phase 1: visual blocks, Frame, Control, Pressable, derive, engine, theme

Agents (disjoint):

| Agent | Owns | Needs |
|---|---|---|
| B1 visual | `blocks/visual/{layer,shape,size,focus_ring}.rs`, tests inside them | Phase 0 |
| B2 derive | `greece-macros/src/block.rs`, `crates/greece-macros/tests/derive_block.rs` (`lib.rs` is frozen, the entry exists) | levels trait names only (stub traits in the test, like `tests/derive_macros.rs` does for core) |
| B3 levels | `blocks/levels/{frame,control,pressable}.rs`, `interactive.rs` (`ControlData::wire` calls `interactive()` and installs the one hover listener, 2.5). `blocks/mod.rs` is frozen: the prelude lines exist since phase 0 | B1 types, B2 for the derive (compile order, not file) |
| T1 engine | `ui/src/motion/{channel,ramp,hover,press,presence}.rs` (wrappers keep their public API), `motion/tests.rs` additions | none |
| T2 theme | `ui/src/theme/{tokens,metrics,motion}.rs`: the `motion` extras row, `MotionTheme`, the `border_hover` color, `MotionDurations` deprecations | none |
| M1 migrate | after B1 to B3 merge, one agent per group, each owning its files. Buttons: `controls/{button,button_style,icon_button,split_button,kbd}.rs` (the `Size` rename). Toggles: `controls/{toggle,checkbox,switch,radio}.rs`, to `Control` only. Text entry: `controls/{text_input,otp,form}.rs`, to `Control`, with the focus and hover border tokens. Structure: `structure/{card,nav_bar,nav_group,option_card,page_dots,tabs,panel,separator,container}.rs`, `Control`/`Frame` and the focus token. Scroll and list: `scroll/{scroll_area,scroll_to_top}.rs`, `list/{virtual_list,carousel}.rs`. Feedback and interaction: `feedback/{toast,hint,badge}.rs`, `interaction/window_controls.rs`. Overlay: `overlay/{dropdown,menu_button}.rs`, `Control` and the focus token only. Slider: `controls/{slider,slider/*}.rs` | B3 |

Tests that must keep passing: the whole list in 9.1. New: unit tests per block (Layer paints the expected fill per layer with blur on and off; `FocusRing` reserves the border; `Size` maps tokens); derive tests (generates each ancestor impl, generics via `split_for_impl`, `via`, rejects unknown level, missing field, two chain attributes); one gpui test per level that a component using it has role, name, focus and disabled; the one-listener test of 2.5 rule 6; T1: clamp tests (a spring on a color channel never leaves its endpoints, a `Translate` channel may) and the existing `motion/tests.rs` against the wrappers; T2: a `MotionTheme::get` test per preset and `Theme` equality with the new fields. Gate: queue with `greece-ui` and `greece-macros`, plus workspace check for `greece-core` and `greece-gallery`.

### 9.5 Phase 2: pure behavior blocks, overlay blocks, animator, adoption

All block agents write new files only, so they run in parallel with no shared files.

| Agent | Owns | Tests written |
|---|---|---|
| B4 keys | `blocks/behavior/{key_intent,step,roving}.rs` | the case tables of the old tests of `menu/nav.rs`, `tabs.rs step`, `radio.rs step_enabled`, `page_dots.rs`, `selection.rs`, copied and run against `Stepper`; pure roving tab-stop and key tests |
| B5 scroll | `blocks/behavior/{scroll_math,drag_value}.rs` | `carousel.rs paged_offset` cases; slider and thumb math |
| B6 timing | `blocks/behavior/delay.rs` | generation cancel test; no wall clock (inject the spawner) |
| B7 small visuals | `blocks/visual/{row_tint,text_cell,status_mark,edge_fade,resize_grip}.rs` | `text_cell` does not widen its parent; `initials` cases |
| O1 blocks | `blocks/behavior/{disclosure,dismiss,floating}.rs`, `blocks/state.rs` | generation bump, controlled vs keyed, `Dismiss` attach on a stub element |
| T3 animator | `blocks/motion/{transition,animator}.rs`, `blocks/levels/control.rs` (hover hookup; B3 wrote the file in phase 1), `components/style.rs` (`blend`, `apply_animated_state_style`). **After the spike passes (9.3).** Lands inert: every level's default set is `Transitions::none()` | reduced motion gives no `Animator` (and the m5 flip test), theme `off()`, precedence (6.3) |

Adoption commits follow, each by the agent that owns the file in this phase (same groups as phase 1, plus Menu and Table, which phase 1 did not touch). They replace the local copies with blocks, **delete the old local tests that the block tests replace in the same commit**, and pass `TextDir::Ltr`. The blank-initials change (8.2 #8) is its own commit by the text agent. Gate: queue per branch with `greece-ui`; `greece-core` for the `ResizeGrip` and `text_cell` adoption (`shell/resizer.rs`, `shell/kit/modules/{resize,content}.rs`, `kit/spec.rs`, owned by the shell-kit agent).

### 9.6 Phase 3: Overlay level and adoption

| Agent | Owns |
|---|---|
| O1b level | `blocks/levels/overlay.rs` (`host`, `state`, `FocusClaim`, the Exit rule of 6.6 rule 5 as dormant code) |
| O2 popover family | `overlay/{popover,popup}.rs`, after O1b |
| O3 menu family | `overlay/menu/**`, `overlay/{dropdown,menu_button}.rs` (overlay half; the box half is phase 4), `structure/option_card.rs` (as in P 11.3 agent 17) |
| O4 long press, trap, modal | `interaction/long_press.rs`, `overlay/{focus_trap,modal}.rs` (Dismiss and FocusClaim; `opacity()` stays, so the look is unchanged) |

Tests: `a11y_overlay.rs`, `a11y_overlay_modal.rs`, `a11y_select.rs`, `a11y_interaction.rs` and the fast-reopen regression of b6ce905. New: a test per overlay that a second opening gets a new generation and a fresh menu state (Popup and Tabs More included); one that `.open(true)` and the keyed default give the same render. `overlay/menu/row.rs` keeps its two hover callbacks as `Control::on_hover` subscribers, which the one-listener test covers.

### 9.7 Phase 4: Chosen, Row, FieldBox

| Agent | Owns |
|---|---|
| C1 levels | `blocks/levels/{chosen,row,field_box}.rs` |
| C2 toggles | `controls/{toggle,checkbox,switch,radio}.rs`, `structure/option_card.rs` to `Chosen` |
| C3 fields | `controls/{text_input,otp}.rs` to `FieldBox`, `overlay/dropdown.rs` (box half) |
| C4 rows | `structure/{nav_bar,tabs,nav_group}.rs`, `overlay/menu/row.rs`, `data/table.rs` (row part and `EmptyState`, dup 25) to `Row` |

Tests: `a11y_toggles.rs`, `a11y_text_entry.rs`, `a11y_structure.rs`, `a11y_navbar_groups.rs`, `a11y_data.rs`. D1 (Ground for text fields, 8.2 #4) lands here as its own commit with a gallery screenshot pair (before and after, both themes), so the owner sees it. Gate: queue with `greece-ui` and `greece-gallery`.

### 9.8 Phase 5: Roving adoption

`blocks/behavior/roving.rs` exists since phase 2 (D17). This phase only adopts it.

| Agent | Owns | Starts when |
|---|---|---|
| R2a radio and dots | `controls/radio.rs`, `structure/{page_dots,option_card}.rs` | C2 merged for `radio.rs` and `option_card.rs`; `page_dots.rs` at once |
| R2b structure | `structure/{tabs,nav_bar,nav_group}.rs` | C4 merged for each file |
| R2c data and list | `data/table.rs` (ActiveDescendant), `list/virtual_list.rs`, `overlay/menu/{mod,keys}.rs` | C4 merged for `table.rs`; the others at once |

The locale `TextDir` (8.2 #3) is a one-line change in each of these files, made by the phase 5 owner of that file. Tests to update on purpose (they assert one tab stop per item today): `a11y_structure.rs`, `a11y_navbar_groups.rs`, `a11y_pagedots.rs`, `a11y_keyboard.rs`. New: Tab leaves the group after one stop; arrows and Home/End move; RTL swaps Left/Right. `a11y_coverage.rs` must still find a test for every interactive component.

### 9.9 Phase 6: motion on

| Agent | Owns |
|---|---|
| T3 defaults | `blocks/levels/{control,pressable,chosen,row,field_box}.rs` default `Transitions` (`none()` to `pressable()`, `chosen()`, ...), `components/style.rs` |
| T4 overlay motion and Modal | `overlay/{popover,modal,popup,tooltip}.rs`, `blocks/levels/overlay.rs` enter and exit switched on, the Exit rule of 6.6 |
| T5 content and ambient | `blocks/motion/content.rs`, `list/carousel.rs` (glide), `feedback/{spinner,skeleton,ticker}.rs` and `motion/ambient.rs` (`Motion::Loop`), `interaction/format.rs` counters |
| T6 structure motion | **all of `structure/tabs.rs`** (panel swap with the builder, D14, and the new indicator of 6.9: one writer), `greece-gallery/src/demos/structure.rs` and `greece-ui/tests/a11y_structure.rs` for the `Tabs::content` callers, `structure/{nav_bar,panel}.rs` width spring |

T4 to T6 start after T3 merges. Tests: `motion/tests.rs` (every existing `HoverFade`, `PressScale`, `Presence` test runs against the new wrappers), a gpui test with `MotionSettings` reduce on that a hover is instant and no `Animator` entity exists, the flip-while-hovered test (m5), a theme `off()` test, a `sober()` test that no `Motion::Spring` is used, a clamp test, a precedence test (6.3), the exit-under-reduced-motion test (6.6 rule 5), a Tabs test that during a swap both panels are built and after it only one, and a Spinner/Skeleton test that a `Loop` redraws at most once per `redraw_ms`. The spike result fixes the hover wiring.

### 9.10 Phase 7: greece-core, cleanup, docs

Owner: the shell-kit agent for `greece-core/src/shell/**` (resizer, middle row); the integrator for deprecations, shims, all `mod.rs` files, the removal of `border_focused` from `Theme` and the facade re-exports; the gallery agent for a "Blocks and motion" page (every level, each motion intent, a theme switch between `standard`, `sober`, `off`). `rg 'props!'`, `rg 'border_focused' crates`, `rg 'MotionSettings::from_app'` outside `motion/` and `blocks/motion/`, and `rg 'use_keyed_state'` outside `blocks/state.rs` return nothing; these are the phase's acceptance checks. Clippy (m9): `cargo clippy -p greece-ui` with the new `disallowed-methods` entry is clean; the lint is not run for the other crates. Gate: queue with `greece-core`, `greece-ui`, `greece-gallery`, `greece` and `crates/greece/tests/end_to_end.rs`.

### 9.11 Files written in more than one phase

One agent per file per phase, serial by file (9.1 rule 5).

| File | Phase 1 | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|---|
| `controls/radio.rs` | Toggles agent (Control) | Toggles agent (Step) | | C2 (Chosen) | R2a | |
| `structure/tabs.rs` | Structure agent (ring) | Structure agent (Step, tests) | | C4 (Row) | R2b | T6 (all motion) |
| `structure/nav_bar.rs` | Structure agent | Structure agent | | C4 | R2b | T6 (width) |
| `structure/nav_group.rs` | Structure agent | Structure agent | | C4 | R2b | |
| `structure/option_card.rs` | Structure agent (Control) | | O3 (overlay part) | C2 (Chosen) | R2a | |
| `structure/page_dots.rs` | Structure agent | Structure agent (Step) | | | R2a | |
| `blocks/levels/control.rs` | B3 | T3 (hover) | | | | T3 (defaults) |

---

## 10. Risks and open questions

### 10.1 Risks

| # | Risk | Effect | Mitigation |
|---|---|---|---|
| R1 | The hover transition needs the view to re-render when the pointer moves, and `.hover()` (gpui native) does that for free | Without it the fade freezes | Phase 0 spike (a) and the fallback (keyed entity that notifies only itself, 9.3) |
| R2 | `StateStyle::blend` only lerps colors and opacity | Other hover changes (border width, shadow) snap at 50% | Documented (8.1 #15); variants use colors only today (`button_style.rs:137-202`) |
| R3 | A per-component `Animator` is one more keyed entity per Pressable, and each fading frame re-renders the owning view | Memory, a frame callback per animating button, and re-render cost of a view with many buttons (m4) | Created only on first transition (hover), `None` when off or reduced; resting channels request no frames; re-render cost is measured in the spike (9.3 d) |
| R4 | Trait methods need an import | Every call site file adds one `use` | Prelude; the facade re-exports it; compile errors point at it |
| R5 | Derive and `extern crate self` add a build dependency edge (`greece-ui` to `greece-macros`) | One more crate to compile for `greece-ui` | `greece-macros` is small (645 lines), proc-macro, compiled once |
| R6 | A `Container` name clash (`structure::Container` component vs `Container` trait) | Confusing imports | Open question 4 |
| R7 | Roving changes the Tab key for five components | Keyboard users notice | D4 is the owner's decision, WAI-ARIA; called out in 8.2 |
| R8 | `Tabs::content` is a builder called twice during a swap (D14) | A panel with one-shot state, or with fixed inner ids, breaks | API contract in the doc comment; ids inside a panel must include the `TabKey`; tested in 9.9 |
| R9 | `Flight` flashes one frame for unknown targets | Visible glitch | Limit stated (6.9); phase 6 spike on a measured element |
| R10 | Deprecation aliases (`Modal::opacity`, `metrics.motion.*`, old paths) live until phase 7. (`ButtonSize` has none, D19) | API surface grows first | Removal is a tracked item in phase 7 |
| R11 | 26 of 30 dups are covered; 4 are not | Some duplication remains | Listed in 4.3 |
| R12 | Many agents in the same files across phases 1, 2, 4, 5, 6 | Merge conflicts | One writer per file per phase, per-file order, the table in 9.11; frozen `mod.rs` files; the queue rebases |
| R13 | Text fields to `Ground` changes a look (D1) | Owner may not like it | Own commit, screenshots (9.7) |
| R14 | `Control` owns the one hover listener, so a component that calls gpui `on_hover` on a Control element panics in debug | A contributor forgets the rule | 2.5 rule 6 test; 8.1 #17; gpui's own `debug_assert` is the backstop in debug builds |
| R15 | Leaving-row motion keeps a clone of item data in keyed state | Stale data shows while a row leaves | Only for data-driven lists; the clone is of the item as last rendered; capped by the Exit time |

### 10.2 Open questions for the owner

The first version's Q9 ("Spinner and Skeleton probably ignore reduced motion") is removed: it was false, they honor it (`ticker.rs:41-42`, 6.8). The old Q10 and Q11 are now Q9 and Q10. Questions answered by D13 to D19 are not repeated, and question 1 (focus token) is closed by D2 and D15.

2. **Trait import vs forwarders.** Prelude import (section 3.4, recommended) or generated inherent forwarders on every component (no import, about 25 generated methods per component).
3. **Which text-field layer for Dropdown.** `Surface` (as today, recommended) or `Ground` like TextInput? D1 gave two variants but not the default per component.
4. **`Container` name.** Rename the component `structure::Container` (a plain row/column) to `Stack`, or name the trait `Contained`. Recommended: rename the trait to `Contained`, keep the component.
5. **Motion defaults.** `standard()` keeps today's numbers and adds the 120 ms hover (D5). `sober()` is now defined (curves only, D16) and ships with `off()`. Confirm that all three ship in phase 6.
6. **Press scale.** Off by default for Button, on for Card (as now)? Or on by default for all Pressables when `effects.press_scale` is true? Recommended: Card only, others opt in with `.press_scale(..)`, because scale on text buttons shifts antialiasing.
7. **Modal default motion.** Scrim fades with Enter/Exit and the card also scales and rises by `enter_translate`. Confirm that `enter_translate` should be on in `standard()`, or only opacity.
8. **Chosen deviation.** Section 2.2 makes `Chosen` a level only for always-chosen controls, and Tab, NavBar item, Table row and Card use the `ChosenMark` value block. The inventory tree had Tab and NavBar item under `Chosen`. Confirm.
9. **Deprecation window.** Until phase 7 for every alias in 8.1 (proposal), or remove at once (the framework is unreleased on `unestable-dev`)? `ButtonSize` is already removed at once (D19).
10. **Public blocks (D11).** All of `blocks::*` is `pub`. The private pieces that become public (`Toggle`, `menu/nav.rs`, `KeyCtx`) change name. Any of them to keep private?
11. **Spike bar for the fading frame (9.3 d).** Is "under 1 ms per frame of added cost for one fading button in a 200-button view" the right bar?

### 10.3 Not checked while writing this

- No code was compiled or run. Signatures are sketches consistent with the cited code, not verified against the borrow checker.
- Line cites for `popover.rs`, `popup.rs`, `long_press.rs`, `menu/*`, `slider/*`, `data/*` come from the inventory. In v2 I re-read in the code: `interactivity.rs:744,753,1824` (gpui rev 2fb8c01), every `border_focused` and `focus_visible` site, `tabs.rs:65,432`, `modal.rs:74,101,189`, `carousel.rs:17-18,50-70,200-290`, `smooth_scroll.rs:46-125`, `ticker.rs`, `skeleton.rs:28`, `theme/tokens.rs:45-126`, `springs.rs:10-13`, `nav_bar.rs:52`, and the callers of `Tabs`. In v1: `interactive.rs`, `style.rs`, `motion/*`, `theme/{tokens,metrics,layers}.rs`, `surface/glass.rs`, `button.rs`, `popover.rs` (render and state), `card.rs` (press state), `dropdown.rs` (`SelectState`), `switch.rs` (thumb), `nav.rs`, `radio.rs`, `page_dots.rs`, `selection.rs step`, and `greece-macros/src/{lib,store}.rs`.
- gpui's `on_hover` re-render behavior, what the listener reports on key input, the re-render cost of a fading frame and `backdrop_blur` with opacity animation are unverified (R1, R3, spike).
- The count of 20 `border_focused` read sites differs from the 24 in the review. I counted with `rg border_focused crates/greece-ui/src/components`: 20 lines in 17 files, plus one doc comment at `toggle.rs:88`.
- Gallery demos, `.ftl` keys and the number of tests per file were not read.
