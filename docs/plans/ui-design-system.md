# Greece UI design system: implementation plan

Status: decisions confirmed by the maintainer (section 4 and section 18). Nothing implemented yet. Ready for Step 0.
Scope: `crates/greece-ui` (primary), with small, explicitly listed changes in `crates/greece-core`.
Audience: the maintainer, and every sub-agent that implements a part of this plan.

This document is self-contained. An agent that reads only this file and the files it owns
should be able to do its work.

---

## 1. Goal

Give Greece a complete, themeable set of **primitive UI components**, so an application can be
built from `greece-ui` alone, without writing its own controls, overlays, scrolling or
layout helpers.

The visual target is a modern desktop look with:

- **Layers**: distinct surface levels (page, raised surface, control ground, floating popover,
  modal scrim) that are each a theme token, not a hard-coded color.
- **Opacity**: translucent fills, frosted (blurred) surfaces over content, tinted hover and
  press states that let the surface underneath show through, and a window that can be opaque
  or see-through.
- **Hairline borders**, a small set of corner roundings the user can pick, and motion that is
  consistent across components (hover fade, press scale, entrance, exit).

The look is inspired by **Sonora**, a native GPUI music client (local checkout:
`~/workplace/sonora`, design system in `crates/ui`, rules in `AGENTS.md`). It is the **visual
and behavioral reference only**. This project does not depend on Sonora's source, names or
license. Everything here is specified in Greece's own vocabulary and is written from scratch.
Sonora is GPL-3.0 and Greece is MIT, so no Sonora code is copied. Agents may read Sonora to
study how a surface looks or behaves, then implement independently.

### Non-goals

- Domain-specific widgets (media players, cover art, audio meters and graphs, playlist or
  "pin" widgets, music-specific cards, decorative shader backgrounds, inline link lists of
  artists). See section 17.
- A new windowing or routing model. Shells, routing and the store stay as they are.
- Replacing GPUI. Components are built on GPUI elements and traits.

---

## 2. Principles (apply to every component)

1. **Reuse before you build.** Extend an existing component with a builder method rather than
   adding a sibling. Check section 9 before creating a new type.
2. **No literals for color, radius, size or duration in component code.** Read from
   `cx.theme()` and `cx.theme().metrics`. The only allowed literal is a local, non-scaling
   detail declared as a module-level `const` with a doc comment saying why.
3. **All user-facing text is a message, not a string.** A component stores a [`Msg`]
   (section 6) and resolves it inside `render` with the existing `t!` machinery. Never call
   `t!` in a constructor, because the locale can change between construction and render.
4. **Every interactive element is announced to assistive technology.** It has a stable
   `.id()`, a `.role()` and an `aria_label` that comes from a message. Icon-only controls take
   their label from their tooltip message.
5. **Every component is a `RenderOnce` (stateless) unless it owns real state.** State that
   must survive frames lives in a GPUI `Entity` or a caller-owned handle, never in a
   `static`.
6. **Controlled by default.** Checkbox, switch, radio, tabs, slider and select take their
   value from the caller and report changes through callbacks. Where a component needs
   internal state (text input caret, scroll offset) it owns it in an entity.
7. **Disabled and reduced-transparency fallbacks exist.** If blur is off, frosted surfaces
   fall back to a solid fill with the same contrast. If motion is reduced, animations jump to
   their end state (see section 8.4).
8. **Dependency direction.** `greece-ui` never depends on `greece-core` or `greece`.
   `greece-core` depends on `greece-ui`.

### 2.1 SOLID constraint (mandatory)

All new code follows the SOLID principles. Existing code that is touched, or that a new
component depends on, and that violates them **must be refactored as part of this work**, not
worked around. A violation is not "noted and left". It is fixed in the same branch when the
agent owns the code, or scheduled as a refactor item (section 2.1.4) when it does not.

SOLID is applied pragmatically. A trait is introduced only where it has two or more real
implementers or is a genuine seam (a test double, a caller-supplied delegate). Abstractions
added "just in case" are rejected as YAGNI. The goal is small, replaceable pieces, not more
types.

#### 2.1.1 What each principle means here

| Principle | Rule for this codebase | Typical violation | Typical fix |
| --- | --- | --- | --- |
| **S**ingle responsibility | One reason to change per module and type. Rendering, state, styling resolution and input handling are separate units. A type that holds state for unrelated concerns is split | A struct with many unrelated fields (for example shell state for regions, nav, footing, springs and focus in one struct). A builder that also resolves theme colors, handles keys and owns animation state | Extract a cohesive sub-struct or module per concern, and have the component compose them |
| **O**pen/closed | Adding a variant, token, region, component or column type must not require editing existing code in several places. Extend by adding, not by modifying | A new theme token needing five edits. A `match` over an enum repeated in many modules. A component with an `if variant == X` chain | Declare data once (token macro). Replace repeated matches with a method on the enum or a trait implemented per variant. Use a delegate trait for open-ended behavior |
| **L**iskov substitution | Any implementer of a trait can be used where the trait is expected without surprises. A default method must not silently discard an action that callers rely on | A trait default that ignores a call (`set_footing_content` doing nothing) so a caller believes content was applied. An implementer that panics or returns `None` for a supported operation | Split capabilities into separate traits, so a type either supports an operation or is not offered it. Where a default is kept, document the contract and test it for every implementer |
| **I**nterface segregation | Traits are small and cohesive. A consumer depends only on the methods it uses | A trait with many unrelated methods that every implementer must carry (a shell trait covering title bar, footing, content, layout context, breakpoints, region overrides and footing content) | Split into role traits, composed where a full shell is needed. Keep mirrored wrappers generated, not hand-copied |
| **D**ependency inversion | High-level modules depend on abstractions. Components depend on tokens, messages and callbacks, not on concrete app types. Policy (what to draw) does not import mechanism (how to fetch, store or animate) | A component importing a concrete app type. A core module constructing a concrete widget where a caller-supplied delegate would do | Accept a trait, closure or delegate (`TableDelegate`, `Overlay`, `MenuItem` sources). Keep `greece-ui` free of `greece-core` (already required) |

#### 2.1.2 Concrete, checkable rules

These are the mechanical checks a reviewer applies. Each can be answered yes or no.

1. **Size limits.** A source file over 500 lines, a type with more than 15 fields, a function
   over 80 lines, or a trait with more than 7 methods needs a written justification in the
   module docs, or is split. (Tests and generated code are exempt.)
2. **One reason to change.** The module doc states its single responsibility in one sentence.
   If the sentence needs "and", the module is split.
3. **No repeated `match`.** The same `match` over an enum appearing in more than two modules
   becomes a method on the enum or a trait.
4. **Extension without edits.** Adding a token, a variant or a component requires adding files
   or rows, not editing existing logic. The token macro (section 7.1) and the group `mod.rs`
   skeleton (section 5.1) exist for this reason.
5. **No silent defaults.** A trait default method that ignores its input is not allowed unless
   the trait docs say the operation is optional **and** callers can ask whether it is
   supported (a capability method or a separate trait).
6. **Small traits.** Every trait is justified by at least two implementers or a documented
   seam. A trait is split when an implementer would need to write a method it does not
   support.
7. **Dependencies point one way.** `greece-ui` imports no `greece-core`. Component files
   import no other component's private items. Group modules depend only on `surface`,
   `motion`, `theme`, `msg`, `interactive`, `a11y`, and on groups earlier in the dependency
   graph (section 11.5).
8. **Callbacks and delegates over concrete types.** Behavior supplied by the application comes
   in as a closure or a delegate trait. Components never reach for an application type.
9. **Stateless by default.** A component that owns state separates the state entity from its
   `RenderOnce` view, so the view can be replaced without touching the state logic.
10. **Tests at the seam.** Logic behind a trait has a test with a fake implementer. This is how
    "substitutable" is demonstrated.

#### 2.1.3 How it is enforced

- **Agent self-review.** Each agent fills a SOLID checklist (the ten rules above) in its report
  (section 15.2). A "no" must come with either a fix in the branch or the reason the limit is
  justified.
- **Gate review.** Before each merge batch, a reviewer sub-agent reads the diff against the
  checklist and returns a verdict per branch: *pass*, *pass with refactor items*, or
  *reject*. A rejected branch is sent back with the failing rules.
- **Definition of done** (section 15.3) includes a passing SOLID review.
- **Refactor is in scope.** An agent that finds a violation in a file it owns fixes it in the
  same branch, even if the file existed before this plan. An agent that finds one elsewhere
  writes `REFACTOR: <file>, <rule number>, <proposal>` in its report, and the integrator adds
  it to the refactor backlog.

#### 2.1.4 Refactor backlog (existing violations found by the audit)

These are known now. Each is fixed in a scheduled refactor pass (section 11.4), because each
either blocks new components or is a direct SOLID violation.

| ID | Location | Rule | Problem | Refactor |
| --- | --- | --- | --- | --- |
| R-1 | `greece-ui` components (`Button`, `IconButton`, `Checkbox`, `Switch`, `TextInput`) | S, O | The same wiring (id, role, label, focus, disabled) copied five times, and toggles copy each other | `interactive()` and the shared toggle core (sections 8.1 and 8.2) |
| R-2 | `greece-ui/src/theme.rs` | O | A new token needs five edits | Token macro (section 7.1) |
| R-3 | `greece-core` `Shell` trait (`shell/mod.rs`) and `ShellHandle` (`app/shell.rs`) | I, L | One large trait: title bar, footing, content, layout context, breakpoints, region overrides, footing content. Several methods have silent no-op defaults (`set_region_overrides`, `set_footing_content`). A second hand-written trait mirrors all of it | Split into role traits (for example chrome, content, regions, footing). Make regions and footing capabilities that a shell opts into. Generate the type-erased handle from the trait, or remove the mirror |
| R-4 | `greece-core` `Screen` and `ScreenLifecycle` (`screen.rs`) | I, O | `ScreenLifecycle` mirrors `Screen` method for method, so each new hook needs edits in both | Generate the erased adapter, or make the lifecycle a thin wrapper over a single trait |
| R-5 | `greece-core` `WorkspaceShell` (`shell/workspace/mod.rs`) | S | About 40 fields for regions, nav, footing, springs, focus and breakpoints in one struct, even after the file split | Replace it with the shell kit (section 13): a `ShellHost` plus one module per concern, each owning its own small state |
| R-6 | `greece-core` `Region` enum | O | Adding a region means editing `region.rs`, `resizer.rs`, `layout.rs`, `regions.rs`, `mod.rs` | Move per-region facts (edge, axis, default resize) into methods on `Region`, and remove `match region` from callers |
| R-7 | `greece-core` `Root` (`app/root.rs`, `app/mod.rs`) | S | Owns screens, shells, overlays, toasts, title bar, resize areas and navigation in one type | Extract `ScreenHost`, `ShellHost` and `ChromeLayer` and have `Root` compose them |
| R-8 | `greece-core` `toast.rs`, `workspace/nav.rs`, `workspace/bars.rs` | D | Core draws UI with literal colors instead of depending on tokens and `greece-ui` components | Use tokens and the new components (agents 6 and 13) |
| R-9 | `greece-core` `motion` vs `greece-ui` | D, S | UI components need motion but `greece-ui` cannot depend on core, so motion would be duplicated | Resolved by D4: move the module into `greece-ui`, re-export from core (Step 0) |
| R-10 | `greece-core` alias methods (39 "Alias for …" methods) | S, I | Several names for one operation widen every interface | Keep one name per concept, remove the aliases, keep deprecated wrappers for one release |

Each ID is owned by one agent or by the integrator in a refactor pass (section 11.4).

---

## 3. Current state (audit)

What exists today in `greece-ui`:

| Area | Files | Notes |
| --- | --- | --- |
| Theme | `theme.rs` (613 lines) | `Theme` (colors), `Metrics` (spacing, radii, row/control heights, font sizes), `ThemeOverrides`, `ThemeState`, cross-fade driver |
| i18n | `i18n.rs`, `locales/en-US.ftl` | Fluent resolver, `t!`, `register_ftl`, `register_ftl_dir`, embedded `EN_US_FTL` |
| a11y | `a11y.rs`, `testing.rs`, `tests/a11y_tree.rs` | compound ids, list helpers, `a11y_tree` test support |
| Components | `button`, `icon_button`, `checkbox`, `switch`, `text_input`, `label`, `icon`, `image`, `separator`, `spinner`, `tooltip`, `focus_trap`, `nav_bar`, `container`, `style` | `StateStyle` (default/hover/pressed/disabled layers) and `apply_state_style` |

Problems this plan fixes:

- **No scrolling.** Nothing in `greece-ui` or `greece-core` uses `overflow_*_scroll` or a
  `ScrollHandle`. The shell root and the Center region are `overflow_hidden`, so content taller
  than the window is clipped.
- **Duplicated wiring.** `Button`, `IconButton`, `Checkbox`, `Switch` and `TextInput` each
  repeat: `focus_handle` / `aria_label` / `disabled` / `style` fields and builders, the
  `div().id().accessibility_id().role().aria_label()` block, the
  `focus_handle else if !disabled { focusable().tab_stop(true) }` block, and the
  `if disabled { aria_disabled } else if on_click` block. `Checkbox` and `Switch` are about
  70 percent identical.
- **Hard-coded colors in `greece-core`.** `workspace/nav.rs` (fallback nav), `workspace/bars.rs`
  (footing row) and `toast.rs` use `rgb(0x…)` / `hsla(…)` literals.
- **No layers or opacity model.** There is one `surface`, one `overlay`, no frosted surface
  helper, and no window-level opacity or blur state.
- **Theme tokens are listed in five places** (struct, `light()`, `dark()`, `ThemeOverrides`,
  the `apply!` list), so adding a token is five edits.
- **Missing components**: scroll area and scrollbar, virtual list, card, panel, modal, popover,
  menu, dropdown, tabs, radio, slider, badge, notice, skeleton, table, form, themed toast, and
  others (section 9).
- **Thin tokens**: no tokens for scrollbar, sidebar, footing/bar fill, table, row hover,
  selection, status icons or progress.

Existing public names (`Theme::surface`, `text_primary`, `accent`, and so on) are used by
applications such as `oliva`. **They are kept.** New tokens are added next to them.

---

## 4. Decisions

All decisions below are **confirmed**. D3 and D4 are changed from the original default; D9 to D11
are new and come from the maintainer's answers.

| ID | Decision | Default | Alternative |
| --- | --- | --- | --- |
| D1 | Token naming | Keep the current names (`surface`, `accent`, `text_primary`, …) and add new ones | Rename to a different scheme (breaks `oliva` and docs) |
| D2 | Where `Room`, `AppWidth`, `Breakpoints` live | Move them into `greece-ui` (new module `layout`) and re-export from `greece-core` at the same paths, so no public path breaks. Components such as `Tabs` and `Table` can then adapt to width | Keep in core, and pass widths into components explicitly |
| D3 | Room ladder | **Extended to six steps** (section 7.5): Tiny, Narrow, Regular, Wide, Spacious, Grand. The four existing variants keep their names and default breakpoints, and two are added at the extremes | Keep four steps |
| D4 | Motion primitives | **Move `greece-core::motion` into `greece-ui`** (section 9.2) and re-export it from `greece-core::motion` at the same paths. `greece-ui` is then the only motion module, and core has no motion code of its own | Separate module in `greece-ui` |
| D5 | i18n key prefix | `greece-<group>-<thing>`, for example `greece-dialog-close`. Existing `greece-*` keys keep working | Per-component crates of keys |
| D6 | Text props | A component accepts `impl Into<Msg>`. A `&'static str` means an i18n **key**. `Msg::literal(..)` is for data that must not be translated | Take plain strings and make i18n opt-in |
| D7 | Table and virtual list | Implement on GPUI `ListState` / `uniform_list` | A custom virtualizer |
| D8 | Parallel work isolation | One git worktree and branch per agent, disjoint file ownership, a shared `CARGO_TARGET_DIR` | One shared working tree |
| D9 | Themes in Step 0 | **Light and dark are both complete in Step 0.** No token ships with a value for only one theme | Dark first, light later |
| D10 | Settings | **A small appearance settings component** ships (section 9.11), so the rounding, scale, row size, opacity, blur and motion settings can be edited at runtime | Overrides only |
| D11 | Concurrency | At most 6 agents at once in Wave 1, up to 10 in Wave 2, up to 5 in Wave 3 | Lower cap |

Everything in section 4 is decided. Section 16 lists the defaults assumed for smaller points.

---

## 5. Architecture

### 5.1 Crate and module layout (target)

```text
crates/greece-ui/
├── locales/
│   └── en-US/
│       ├── core.ftl            existing keys, moved from en-US.ftl
│       ├── scroll.ftl
│       ├── controls.ftl
│       ├── overlay.ftl
│       ├── feedback.ftl
│       ├── structure.ftl
│       ├── data.ftl
│       ├── settings.ftl
│       └── interaction.ftl
├── src/
│   ├── lib.rs                  re-exports only. Frozen after Step 0.
│   ├── a11y.rs                 existing
│   ├── i18n.rs                 existing; embeds every locales/en-US/*.ftl
│   ├── msg.rs                  NEW  Msg, MsgArgs
│   ├── interactive.rs          NEW  shared control wiring (pub(crate))
│   ├── testing.rs              existing
│   ├── theme/
│   │   ├── mod.rs              Theme, ThemeState, ThemeContextExt, cross-fade
│   │   ├── tokens.rs           NEW  the one macro that declares every color token
│   │   ├── metrics.rs          Metrics, Rounding, RowSize, interface scale
│   │   ├── layers.rs           NEW  Layers: fill opacities, blur, saturation, scrim
│   │   └── overrides.rs        ThemeOverrides (generated from tokens.rs)
│   ├── layout/                 Room (six steps), AppWidth, Breakpoints, Steady   (D2, D3)
│   ├── motion/                 moved from greece-core, then extended             (D4)
│   ├── surface/                NEW  glass, themed, smooth corners, occluder
│   └── components/
│       ├── mod.rs              declares group modules only. Frozen after Step 0.
│       ├── style.rs            StateStyle, apply_state_style (existing)
│       ├── scroll/             scroll area, scrollbar, smooth scroll, to-top
│       ├── list/               virtual list, lazy, scroll anchor, edge fade, carousel
│       ├── controls/           button, split button, checkbox, switch, radio, slider, text input, otp, form, kbd
│       ├── overlay/            popover, popup, menu, tooltip, modal, dropdown, menu button
│       ├── feedback/           toast, notice, badge, skeleton, spinner, empty state, hint
│       ├── structure/          card, panel, separator, tabs, page dots, info card, nav bar, container
│       ├── text/               label variants, clipped text, icon, image, avatar
│       ├── data/               table
│       ├── settings/           appearance settings panel
│       └── interaction/        drag and drop, long press, swipe
└── tests/
    ├── a11y_tree.rs            existing
    └── a11y_<group>.rs         one file per group, owned by that group's agent
```

`lib.rs`, `components/mod.rs`, every group `mod.rs`, and `locales` are created in Step 0 with
all planned modules already declared, so later agents never edit a shared file.

### 5.2 Why files are split per group

Parallel agents must not edit the same file. In Step 0 every shared file is finished. After
that each agent owns a set of new files (section 11.3) and touches nothing else. The only
cross-cutting edits (a new theme token, a new shared helper) go through the integrator
(section 15.4).

---

## 6. Foundation: messages (`Msg`)

All text in a component is a `Msg`.

```rust
/// Text that is resolved at render time.
pub enum Msg {
    /// An i18n key, with optional Fluent arguments.
    Key { key: SharedString, args: MsgArgs },
    /// Text that must not be translated (user data, file names).
    Literal(SharedString),
}

pub struct MsgArgs(/* ordered (name, FluentValue) pairs, cheap to clone */);

impl Msg {
    pub fn key(key: impl Into<SharedString>) -> Self;
    pub fn literal(text: impl Into<SharedString>) -> Self;
    pub fn arg(self, name: &'static str, value: impl Into<FluentValue<'static>>) -> Self;
    /// Resolves with the active locale. Call only from `render`.
    pub fn resolve(&self) -> SharedString;
}

impl From<&'static str> for Msg { /* a key */ }
impl From<String> for Msg { /* a literal */ }
impl From<SharedString> for Msg { /* a literal */ }
```

Rules:

- A `&'static str` converts to a **key**. A `String` or `SharedString` converts to a
  **literal**. The type tells you which it is, so call sites stay short:
  `Button::new("save").label("greece-save")` for a key, `Label::new(Msg::literal(user.name))`
  for data.
- Components store `Msg` fields and call `resolve()` in `render`.
- Counts use Fluent selectors (`greece-items = { $count -> … }`), passed with `.arg("count", n)`.
- A missing key returns the key and logs once, as `translate` already does.

### Key naming

`greece-<group>-<component>-<thing>`, lower-case kebab.
Examples: `greece-dialog-close`, `greece-scrollbar-label`, `greece-table-sort-ascending`,
`greece-toast-dismiss`, `greece-tabs-list`, `greece-select-placeholder`.

Each group owns one `.ftl` file and only adds keys there. The existing keys
(`greece-ok`, `greece-cancel`, `greece-close`, …) move to `core.ftl` unchanged.

`I18n::new()` registers every embedded file for `en-US` in a fixed order. Applications still
override any key with `register_ftl` or `register_ftl_dir`.

---

## 7. Foundation: theme, layers and opacity

### 7.1 Color tokens

Existing tokens stay. New tokens are added in one macro invocation in `theme/tokens.rs`, which
generates the `Theme` fields, the `ThemeOverrides` fields and the override-merge code, and
supplies the dark and light values in one table. Adding a token is then one row.

**Existing (kept):** `background`, `surface`, `surface_hover`, `surface_active`, `border`,
`border_focused`, `text_primary`, `text_secondary`, `text_disabled`, `accent`, `accent_hover`,
`accent_foreground`, `destructive`, `destructive_foreground`, `success`, `warning`, `overlay`,
`focus_ring`, `resize_handle`, `resize_handle_hover`.

**New tokens:**

| Group | Token | Meaning |
| --- | --- | --- |
| Layers | `control` | Translucent tint of a secondary control at rest. Lets the surface underneath show through |
| Layers | `control_hover`, `control_active` | The same tint while hovered and pressed |
| Layers | `control_quiet` | The quiet, flat ground for wide or always-present controls: text fields, off switches, unselected chips, segmented control track |
| Layers | `popover` | Base color of floating surfaces (menus, popovers, tooltips, toasts) |
| Layers | `popover_foreground` | Text on a popover |
| Layers | `scrim` | The full-window fill behind a modal. (`overlay` stays as the existing token and is used for the same purpose until migrated) |
| Chrome | `title_bar`, `title_bar_border` | Client title bar fill and its bottom hairline |
| Chrome | `footing` | Fill of the footing row |
| Chrome | `sidebar`, `sidebar_accent`, `sidebar_border` | Nav and side panel fill, the fill under the entry of the open page, and its separator |
| Interaction | `row_hover`, `row_active` | The one hover and active fill shared by table rows, cards, list rows and nav entries |
| Interaction | `selection` | Text and item selection fill |
| Interaction | `danger_hover` | Hover fill for destructive buttons |
| Data | `table_head`, `table_head_foreground`, `table_row_border`, `table_active_border` | Table chrome |
| Feedback | `status_error`, `status_success`, `status_warning`, `status_info` | Bright hues for status icons drawn on a popover. (`destructive`, `success`, `warning` stay for fills) |
| Feedback | `progress` | Progress bars and sliders' filled part |
| Scroll | `scrollbar_thumb`, `scrollbar_thumb_hover`, `scrollbar_track` | Scrollbar parts |
| Effects | `shadow` | Drop shadow color for floating surfaces |

Light **and** dark values for every token are defined in Step 0 (D9) and reviewed by eye on a
demo screen in both themes. A token without both values does not compile, because the token
macro requires a `light` and a `dark` column. Tokens that are translucent carry their alpha in the color itself (so
`control` over a flat page and over an image both read correctly).

### 7.2 Window state

`Theme` gains fields that describe the window itself, not a color:

| Field | Type | Meaning |
| --- | --- | --- |
| `opacity` | `f32` (0.2 to 1.0) | What the window keeps of its own fill. 1.0 on an opaque window |
| `transparent` | `bool` | The window is see-through |
| `blur` | `bool` | Frosted surfaces are painted. Read it through `blurring(cx)` only |
| `blur_window` | `bool` | Ask the platform to blur the desktop behind a see-through window |
| `tint` | `Option<Hsla>` | An optional accent wash applied to the background |

`ThemeOverrides` exposes all of them. `ThemeContextExt` gets `blurring()`.

### 7.3 Layers

Layers are the named z-levels a surface can sit on. Each has a fill, an optional blur and a
border rule. They are **tokens plus a small tunables struct**, not code in each component.

| Layer | Used by | Fill | Blur | Border |
| --- | --- | --- | --- | --- |
| `page` | window background, main content | `background` at `opacity` | none | none |
| `surface` | cards, panels, nav | `surface` | none | hairline `border` |
| `control` | buttons, selects, chips | `control` tint | none | none or hairline |
| `ground` | text fields, segmented tracks, off switches | `control_quiet` | none | hairline `border` |
| `bar` | footing row, floating toolbars, sticky headers | `popover` at `layers.bar_fill` | `layers.bar_blur` with `layers.bar_saturation` | hairline |
| `glass` | controls that float over content | `popover` at `layers.glass_fill` | `layers.glass_blur` | hairline |
| `popover` | menus, popovers, tooltips, toasts | `popover` at `layers.popover_fill` | `layers.glass_blur` | hairline, `shadow` |
| `scrim` | behind modals | `scrim` | optional | none |

`theme/layers.rs` defines:

```rust
pub struct Layers {
    pub glass_fill: f32,      // share of the popover color a glass control keeps over what it blurs
    pub glass_blur: Pixels,
    pub popover_fill: f32,    // raised panels stay readable over bright content
    pub bar_fill: f32,
    pub bar_blur: Pixels,
    pub bar_saturation: f32,
    pub scrim_blur: Pixels,
}
```

Starting values are tuned by eye in Step 0 (Sonora's look uses roughly: glass fill 0.2,
popover fill 0.82, bar fill 0.85, glass blur 8px, bar blur 18px, bar saturation 1.8). They are
defaults of `Layers`, overridable through `ThemeOverrides`.

**Blur off:** every layer that blurs falls back to an opaque `popover` fill. This is decided in
one place, the `Glass` trait (section 10, agent 1), so a component never branches on blur itself.

### 7.4 Metrics

`Metrics` keeps its current fields and gains:

| Field / type | Purpose |
| --- | --- |
| `scale: f32` | Interface scale, 0.5 to 2.0 in steps of 0.1. Every size in `Metrics` is produced at this scale |
| `Rounding` enum | `Square`, `Subtle`, `Rounded`, `Round`. Sets `radius_sm/md/lg`. User-selectable |
| `RowSize` enum | `Compact`, `Regular`, `Spacious`. Scales table and list row heights |
| `control_height_lg` | Large control height |
| `icon_size_sm/md/lg` | Icon sizes that follow the scale |
| `scrollbar_width`, `scrollbar_hit_width` | Visible thumb and pointer target |
| `focus_ring_width` | Focus outline thickness |
| `min_content_width` | Smallest content column a layout may squeeze to |
| `motion` (durations) | `hover_ms`, `press_ms`, `enter_ms`, `exit_ms`, `tooltip_delay_ms`. Scaled by the user's motion setting |

`Metrics::with_scale(scale)` and `Metrics::with_rounding(r)` return new values. The existing
constructor stays, and `Default` equals scale 1.0 and `Rounding::Rounded`, so current
visuals do not change.

### 7.5 Width ladder (six steps, D3)

`Room` (content width) and `AppWidth` (window width) both have six variants, ordered:

| Variant | Default minimum width | Status |
| --- | --- | --- |
| `Tiny` | 0 px | NEW. Narrower than a small phone or a collapsed panel |
| `Narrow` | 360 px | existing name. Its lower bound moves from 0 to 360 |
| `Regular` | 480 px | existing, unchanged |
| `Wide` | 720 px | existing, unchanged |
| `Spacious` | 1100 px | existing, unchanged |
| `Grand` | 1440 px | NEW. Large desktop windows |

The four existing boundaries (480, 720, 1100) do not move, so layouts that sit between them
behave as before. Only widths below 360 px (now `Tiny`) and at or above 1440 px (now `Grand`)
change class.

Rules:

- `Breakpoints` gains `tiny` and `grand` fields. `Breakpoints::new` takes the six minimums. A
  deprecated `Breakpoints::from_four(narrow, regular, wide, spacious)` keeps old calls
  working. `Room::from_width` stays monotonic (property test extended to six steps).
- Existing shell behavior treats `Tiny` like `Narrow` and `Grand` like `Spacious`, so no
  existing screen changes until an application opts into the new steps. This covers the
  adaptive side-region behavior, the nav behavior, the default behavior map, and the fullscreen
  shell.
- `ROOM_VARIANT_COUNT` in `shell/workspace/layout.rs` becomes 6 (it drives the room feedback loop
  cycle detection). The loop picks the most compact room of a cycle, which stays correct
  because `Room` is ordered.
- Every `match` over `Room` or `AppWidth` in `greece-core` and in `crates/greece/tests` is
  updated in Step 0. Per SOLID rule 3, the repeated matches are replaced by methods on the
  enum (`is_compact()`, `at_least(Room)`) so later steps are cheap to add.
- `Steady` (a width that ignores sub-pixel moves) lives next to them in `layout/`.
- `LayoutContext` keeps its shape; `room` and `app_width` carry the new variants.

---

## 8. Foundation: shared helpers

### 8.1 `interactive()` (internal wiring)

One `pub(crate)` helper in `interactive.rs` replaces the duplicated block:

```rust
pub(crate) struct Interaction {
    pub id: ElementId,
    pub role: Role,
    pub label: SharedString,          // already resolved
    pub disabled: bool,
    pub focus: Option<FocusHandle>,   // caller-owned
    pub focusable: bool,              // false for non-tab-stop parts
}

/// id, accessibility id, role, aria label, focus/tab-stop, aria_disabled.
pub(crate) fn interactive(base: Div, i: Interaction) -> Stateful<Div>;
```

It does exactly: `id`, `accessibility_id(id.to_string())`, `role`, `aria_label`; then
`track_focus(handle)` if a handle was given, else `focusable().tab_stop(true)` when not
disabled; then `aria_disabled(true)` when disabled. Click, change and toggle handlers stay in
each component because their signatures differ.

A small `props!` macro (same file) generates the repeated builder methods
(`disabled`, `aria_label`, `focus_handle`, `style`) for a struct that declares those fields.

### 8.2 Shared toggle core

`Checkbox`, `Switch` and `Radio` share a private `Toggle` in `components/controls/toggle.rs`:
the row layout (mark + optional label), the disabled label color, the `on_change` wiring and
the hover, pressed and disabled layers. Each public component supplies only its mark
(box with check, track with thumb, ring with dot) and its role (`CheckBox`, `Switch`,
`RadioButton`).

### 8.3 State styling

`StateStyle` and `apply_state_style` stay. A component builds its default layers from tokens,
then overlays the caller's `style(...)`. A new helper `StateStyle::layer_color(...)` is not
added, because it would only wrap existing calls.

### 8.4 Motion preference

Because motion moves into `greece-ui` (D4), `MotionSettings`, `MotionPace` and `ReduceMotion`
live there too. No bridge or global between core and ui is needed. Every animated component
reads `MotionSettings::from_app(cx)`. When motion is reduced, durations are zero and animated
values land on their targets at once.

---

## 9. Component catalogue

Naming is Greece's own. The column "Reference" names the nearest equivalent in Sonora
(`~/workplace/sonora/crates/ui/src/<name>.rs`, for example `deck.rs`, `scrubber.rs`), for
orientation only.

### 9.1 Surface and theming helpers (`surface/`)

| Component | Reference | Summary |
| --- | --- | --- |
| `Glass` (trait on `Styled`) | glass | `.glass(cx)`, `.popover_surface(cx)`, `.bar_surface(cx)`. Applies the layer fills, hairline and blur, or the solid fallback. The one place that reads `blurring()` |
| `blurring(cx)` | blurring | `cx.theme().blur` |
| `popover_fill(cx)` | popover_fill | The popover fill with the layer alpha, or opaque when blur is off |
| `Themed` | Themed | Draws its child with another `Theme` installed for layout, prepaint and paint, then restores the window theme |
| `Smooth` (trait) | Smooth | Smoothed (squircle) corners as an alternative to round corners, driven by `Rounding` |
| `Occluder` | Shield | An element that blocks pointer events from reaching what is behind it, with a fixed id |

GPUI check (done): the pinned revision (`2fb8c01`) provides `Styled::backdrop_blur(Pixels)`,
`overflow_y_scroll`, `track_scroll(&ScrollHandle)`, `ListState` and `uniform_list`. It has **no
backdrop saturation**, so `Layers::bar_saturation` is not applied. Agent 1 drops that field
unless a saturation effect can be built another way, and reports which.

### 9.2 Motion (`motion/`)

**Moved from `greece-core` in Step 0, unchanged in behavior** (about 1,380 lines including
tests; the module has no dependency on the rest of core, so the move is mechanical).
`greece-core::motion` becomes `pub use greece_ui::motion::*`, so every existing path
(`greece_core::motion::Sprung`, `crossfade_opacity`, and so on) keeps compiling.

| Moved item | Summary |
| --- | --- |
| `Spring`, `Sprung` | Damped spring integrator and its animated value |
| `Smooth`, `SmoothProperty`, `LayoutProperty` | Drives one layout property (width, height, left, top) through a spring |
| `Entrance`, `Exit`, `crossfade_opacity` | Opacity, scale and translate curves for views that appear and disappear, and the theme cross-fade |
| `MotionPace`, `ReduceMotion`, `MotionSettings`, `set_motion_pace`, `set_reduce_motion`, `DEFAULT_EFFECT_DURATION` | The global speed and reduced-motion preference |
| `request_frame_if_needed` | Requests the next frame while something is still moving |

The theme cross-fade driver in `greece-ui/src/theme` can now use `crossfade_opacity` directly.
The `greece` facade no longer has to install it.

**New in Wave 1 (agent 3):**

| Item | Summary |
| --- | --- |
| Easing | `ease_out_cubic`, `ease_in_out_cubic`, `ease_out_expo`, `smoothstep`, css-style cubic-bezier |
| `HoverFade` | Fades a hover fill in and out instead of switching it |
| `Presence` | Keeps an element mounted for a short time after its owner stops drawing it, so a closing menu or dialog can fade out. (Not the same as the existing `Exit` curve, which only describes the fade. `Presence` owns the "stay mounted" part.) |
| `PressScale` | Slight scale-down while pressed. Two strengths: control and card |
| `Flight` | An element that layout moves or resizes slides and scales from its last position instead of jumping |
| `Cascade` | A list of rows that surface one after another with a small stagger |
| `Springs` | Small spring helpers for values that settle (scrollbar fade, slider bubble), built on `Sprung` |

### 9.3 Scrolling (`components/scroll/`, `components/list/`)

The first batch. Greece has no scrolling today.

| Component | Reference | Summary |
| --- | --- | --- |
| `ScrollArea` | (region with a scrollbar) | `ScrollArea::new(id)`: `.vertical()` (default), `.horizontal()`, `.both()`, `.handle(&ScrollHandle)`, `.scrollbar(ScrollbarMode)`, `.padding_for_bar(bool)`, children via `ParentElement`. Tracks a `ScrollHandle`, clips content, and shows a `Scrollbar` |
| `Scrollbar` | Scrollbar | An entity bound to a `ScrollHandle`. Modes: `Auto` (fade in on scroll or hover, fade out after a delay), `Always`, `Passive`. Drag the thumb, click the track to page, wheel and trackpad work through the area. Thumb and track use the scroll tokens. Fade uses `Springs` |
| `SmoothScroll` | Glide | Animates scroll offset changes (jump to item, page up and down, keyboard) toward a target instead of snapping. Respects `reduced` motion |
| wheel notch | notch | One wheel notch scrolls a fixed number of lines on every platform |
| `ScrollToTop` | Scroller | A button that appears after the region scrolled more than N rows and returns to the top |
| `VirtualList` | Deck | Rows of known or measured heights, only those near the viewport are built. Built on `ListState`. `.overscan(n)`, `.item(index, |..|)`, stable ids per row, `aria_position_in_set` and `aria_size_of_set` |
| `Lazy` | Lazy | A block that builds its content only while it is on screen, and holds its last height while off screen so the scroll range does not jump |
| `ScrollAnchor` | Hold | Keeps what is at the leading edge of a scroll region in place when the region is resized or content above it changes |
| `EdgeFade` | Veil, Shade | A fade (alpha ramp) or blur-and-veil at a scroll edge, for pinned headers and clipped rows |
| `Carousel` | Rail | A horizontal run of items with an edge fade and previous/next buttons that move the items along |

After these exist, `greece-core` wires `ScrollArea` into: the Center region, Left and Right
side panels, the nav, the overlay region, and the footing overflow view (section 12).

### 9.4 Controls (`components/controls/`)

| Component | Reference | Summary |
| --- | --- | --- |
| `Button` | Button | One builder. Variants: `primary`, `secondary` (default), `ghost`, `quiet`, `destructive`. Sizes: `small`, `default`, `large`. Shapes: `row` (a line of a list), `barred` (an icon of a bar). Content: `.label(msg)`, `.icon(path)`, `.leading(el)`, `.beside(el)`, `.detail(msg)`, `.aside(el)`, `.trailing(icon)`. State: `.disabled()`, `.selected()`, `.toggled()`, `.expanded()`, `.status(color)`. Look: `.tint(hsla)`, `.fill(bg, hover)`, `.frosted()`, `.backgroundless()`, `.hoverless()`. `.tooltip(msg)`. `.reserve([labels])` keeps a fixed width across label changes. Absorbs `IconButton`; `icon_button(..)` stays as a thin wrapper |
| `SplitButton` | SplitButton | An action plus a chevron that opens a menu, drawn as one capsule with a gap line between |
| `Checkbox` | Checkbox | Checked, unchecked, indeterminate. Uses `Toggle` |
| `Switch` | Switch | Track and thumb, slides with `Springs`. Uses `Toggle` |
| `Radio`, `RadioGroup` | Radio | Ring and dot. The group manages arrow-key roving focus |
| `Slider`, `RangeSlider` | Scrubber | Track, filled part (`progress` token), thumb, optional value bubble, step and keyboard and screen-reader step sizes. `RangeSlider` has two handles |
| `TextInput` | Input | Single line and multi-line, selection, clipboard, word and line movement, placeholder (message), prefix and suffix slots, clear button, `on_change`, `on_submit`. Text editing actions and default key bindings are defined here and registered by a `controls::init(cx)` call |
| `OtpInput` | OtpInput | Fixed number of single-character slots, paste distributes characters, auto-advances |
| `Form`, `Field` | Form | Groups fields. Enter submits, Escape dismisses, Tab and Shift-Tab step focus. `Field` pairs a label message, a control, an optional hint and an error message |
| `Kbd` | Kbd | A key cap for shortcuts |

### 9.5 Overlays (`components/overlay/`)

| Component | Reference | Summary |
| --- | --- | --- |
| `Popover`, `Popovers` | Popover | A floating surface anchored to a trigger. `Popovers` is a group so opening one closes the others. Placement with flip when it does not fit. Outside click and Escape dismiss. Uses `ExitTransition` |
| `Popup` | Popup | A floating list opened at the pointer (context menu host), placed so that the item under the cursor is not picked on release |
| `Menu` | Menu | `MenuItem` (label, icon, shortcut, checked, disabled, destructive), separators, sections, submenus, type-to-search, roving focus, arrow keys. Opens from a click or a long press with a drag onto an item |
| `Tooltip` | Tooltip | Delay before show (`tooltip_delay_ms`), placement, a `Tipped` trait for any element, pointer-rest logic so it does not flicker |
| `Modal` | Modal | Centered dialog with a scrim, title, body, footer actions, sizes, focus trap and focus return, Escape and scrim click dismiss (configurable). Integrates with the `Overlay` trait in `greece-core` |
| `Dropdown` | Dropdown | A select. Trigger shows the current value, a `Menu` lists options, keyboard selection, placeholder message |
| `MenuButton` | Picker | A button that opens a menu of choices and shows the current one |

### 9.6 Feedback (`components/feedback/`)

| Component | Reference | Summary |
| --- | --- | --- |
| `Toast` rendering | Toast | Themed toast card on the `popover` layer with a status icon (`status_*` tokens), title, body, optional action and dismiss button. `greece-core::ToastStack` renders with it |
| `Notice` | Notice | An inline banner: icon, title, message, `failed()` variant, `centered()` |
| `Badge` | Badge | Small label or icon mark: text, icon, and "explicit"-style flag variants |
| `Skeleton` | Skeleton | Pulsing placeholder shapes and an `Initials` placeholder. Redraw rate capped |
| `Spinner` | Spinner | Exists. Moves to tokens and the shared motion pace |
| `EmptyState` | Vacancy | Label plus a reason line, centered |
| `Hint` | Hint | A small info mark that shows a tooltip the moment the pointer reaches it |

### 9.7 Structure (`components/structure/`)

| Component | Reference | Summary |
| --- | --- | --- |
| `Card` | Card | A generic surface: optional media slot, title, description, eyebrow, action slot, collapsed action, `tile(width)`, `circle()`, hover layer (`row_hover`), press scale, `skeleton()`. No media-specific behavior |
| `Panel` | Panel | A side panel with a resize grip, min and max, `on_resize`, and a rule for clearing an adjacent scrollbar. Its grip uses `ResizeHandleStyle` |
| `Separator` | Separator | Exists; horizontal and vertical, on tokens |
| `Tabs`, `TabBar` | Tabs | Segmented and underline styles, controlled selection, arrow-key navigation, overflow to a menu at narrow widths |
| `PageDots` | PageDots | A row of dots for a paged view, more than a maximum slide along under the current one |
| `InfoCard`, `Fact` | InfoCard | A card of label and value rows |
| `NavBar` | NavBar | Exists; moves to `sidebar*` tokens and `ScrollArea` |
| `Container` | Container | Exists |

### 9.8 Text and media (`components/text/`)

| Component | Reference | Summary |
| --- | --- | --- |
| `Label` | Label | Message text with variants: `faint`, `emphasized`, sizes from `Metrics`, `.spoken(id)` for an accessible label distinct from the visible one |
| `ClippedText` | ClippedText | A line that fades out where there is no room, in place of an ellipsis, with a tooltip for the full text |
| `Icon`, `Image` | Icon, Image | Exist; move to tokens and `Msg` alt text |
| `Avatar` | Avatar | Image or initials in a circle or rounded square, with a fallback |

### 9.9 Data (`components/data/`)

| Component | Reference | Summary |
| --- | --- | --- |
| `Table` | Table | Columns (`ColumnSpec`: width, min, flex, sortable, align), sort state and events, single and multi selection, keyboard navigation (up, down, page, home, end, select all, activate), row sizes from `RowSize`, sticky header (`EdgeFade`), virtualized rows (`VirtualList`), row and cell rendering delegate (`TableDelegate`), empty state. Semantics: `Role::Table`, `Row`, `Cell`, `ColumnHeader` |

### 9.10 Interaction (`components/interaction/`)

| Component | Reference | Summary |
| --- | --- | --- |
| Drag and drop | drag | `Draggable`, `DropTarget`, a drag `Ghost`, drop markers (`above`, `below`, `into`) and a `grip` handle |
| `LongPress` | long_press | A trigger that reports a long press and can continue into a drag onto a menu item |
| `Swipe` | swipe | A horizontal multi-touch gesture recognizer that turns a page, ignoring mostly vertical gestures |
| Formatting | time | `tabular` (tabular-number text), `clock` (mm:ss and hh:mm:ss), `duration_total`. Number formatting helpers |
| Window controls | controls, traffic lights | A set of window buttons in two styles (caption glyphs, and three colored dots that show a glyph on hover). Aligned with the client title bar already in `greece-core` |

### 9.11 Settings (`components/settings/`) (D10)

A small, self-contained appearance panel. It is built from components of the earlier groups
and contains no logic of its own beyond applying values.

| Item | Summary |
| --- | --- |
| `AppearanceSettings` | A plain value: `theme` (`Light`, `Dark`, `System`), `scale` (0.5 to 2.0, step 0.1), `rounding` (`Rounding`), `row_size` (`RowSize`), `opacity` (0.2 to 1.0, only when transparent), `blur` (bool), `reduce_motion` (bool), `motion_pace` (`MotionPace`). `Default` matches the built-in theme. It has no persistence: the application stores and restores it |
| `AppearanceSettings::apply(&self, cx)` | Builds the theme (`Theme::light()`/`dark()` plus overrides from the fields), installs it with the cross-fade, and sets motion preferences. Idempotent |
| `AppearanceSettingsPanel` | A `RenderOnce` panel with labeled rows: a theme selector (segmented `Tabs`), a scale stepper (`Slider` plus minus and plus `Button`s), a rounding selector (four options as `OptionCard` or segmented), a row-size selector, an opacity `Slider` (disabled unless the window is transparent), a blur `Switch`, a reduce-motion `Switch` and a motion-pace selector. Takes the current `AppearanceSettings` and reports `on_change(AppearanceSettings)`. Every label and hint is a `Msg` |
| Live preview | Changes apply immediately through `on_change` when the application calls `apply`. The panel never mutates the theme itself (dependency inversion: the caller decides when and whether to apply or persist) |

Accessibility: each row is a labeled group (`Role::Group` with a message label). Keyboard:
Tab moves between rows, arrows operate selectors and sliders.

---

## 10. Per-component contract (applies to all of section 9)

Every component delivers all of these, and the integrator rejects a branch that lacks one.

1. **Module and re-export.** The component lives in its group directory. Its `pub use` is
   already declared in the group `mod.rs` from Step 0. The agent fills in the file. The
   component is also reachable from the `greece` facade.
2. **Builder API.** `new(id, …)` takes a stable `ElementId`. Setters consume and return
   `Self`. A free function shortcut (`button(...)`) exists only where one exists today.
3. **Tokens only.** A search for `rgb(`, `rgba(`, `hsla(`, `gpui::white()`, `gpui::black()`
   and bare `px(<number>)` in the component file finds only documented `const`s.
4. **Layers and states.** The component documents which layer (section 7.3) it sits on and
   implements default, hover, pressed, focus-visible, disabled, and, where relevant,
   selected and busy.
5. **Text is `Msg`.** No `SharedString` or `String` for visible or spoken text. Keys it adds
   are in its group `.ftl` file with an `en-US` value.
6. **Accessibility.** `.id()` plus `.role()` on every interactive node, an `aria_label` from a
   message, `aria_disabled` when disabled, state attributes (`aria_toggled`, `aria_expanded`,
   `aria_selected`, position in set), keyboard operability, and visible focus.
7. **Keyboard.** The keys the WAI-ARIA authoring practices assign to that pattern work, and
   are listed in the component's module documentation.
8. **Motion.** Animated parts use the shared motion module and respect `reduced`.
9. **Docs.** Module-level `//!` doc with a short usage example (marked `ignore` if it needs a
   window), and `///` on every public item.
10. **SOLID.** The component passes the ten rules of section 2.1.2. Its module doc states its
    single responsibility in one sentence, and its report includes the filled checklist.
11. **Demo.** The component has a demo in the gallery (section 14) that meets section 14.8, and its catalogue entry is `Done`.
12. **Tests.** Unit tests for pure logic (math, state machines, key handling), plus one GPUI
    test that renders the component and asserts its a11y node(s) in `tests/a11y_<group>.rs`.
    Agents write tests but do **not** run them (the maintainer runs tests). Agents run
    `cargo check` only.

---

## 11. Work breakdown

### 11.1 Waves

| Wave | Contents | Gate to start the next |
| --- | --- | --- |
| Step 0 | Foundations of sections 6, 7 and 8, module skeleton, ftl split, gallery skeleton (section 14) | Workspace `cargo check --all-targets` clean, existing components still compile and look the same |
| Wave 1 | Sections 9.1, 9.2, 9.3 and the core colors migration (agents 1 to 6) | Branches merged, SOLID gate review passed, `cargo check` clean, shell wired to `ScrollArea` |
| Refactor R1 | Section 11.4 | Refactors merged, `cargo check` clean |
| Wave 2 | Sections 9.4 to 9.9 (agents 7 to 17) | Branches merged, SOLID gate review passed, `cargo check` clean |
| Shell kit stream S | Section 13.7, runs beside Wave 2 | S0 to S5 merged, parity suite run by the maintainer |
| Refactor R3 | Section 11.4 | Refactor merged, `cargo check` clean |
| Wave 3 | Sections 9.10, 9.11 and final coverage (agents 18 to 22) | Branches merged, SOLID gate review passed, `cargo check` clean, maintainer runs tests |

### 11.2 Step 0: serial, done by the integrator

Everything below is finished before any agent starts.

1. Convert `theme.rs` into the `theme/` directory. Define `tokens.rs` with the token macro and
   every token of section 7.1 with light and dark values. Add window state (7.2), `Layers`
   (7.3) and the `Metrics` additions (7.4).
2. Add `msg.rs` (section 6). Add `interactive.rs` (8.1).
3. Split `locales/en-US.ftl` into `locales/en-US/*.ftl`. Change `I18n::new` to register all of
   them. Keep `EN_US_FTL` as a concatenation constant so existing users compile.
4. Create every module file in section 5.1 with an empty body and a doc comment. Declare all
   of them in `lib.rs`, `components/mod.rs` and the group `mod.rs` files. Declare the
   `pub use` lines for each planned public type in a way that compiles: each empty module
   exports a placeholder `pub struct <Name>;` that the owning agent replaces. (This keeps
   `lib.rs` frozen.)
5. Move `Room`, `AppWidth`, `Breakpoints` into `greece-ui::layout` and re-export from
   `greece-core` at the existing paths (D2). Extend them to six steps (D3, section 7.5), update
   every `match` in core and the integration tests, and extend the monotonicity property test.
   Ensure `Tiny` and `Grand` behave like `Narrow` and `Spacious` in existing shell logic.
6. Move `greece-core/src/motion/**` (including its tests) into `greece-ui/src/motion/` and make
   `greece-core::motion` a `pub use` re-export (D4, section 9.2). Point the `greece` facade's
   cross-fade at the moved function. Check the dependency direction (motion must not import
   core).
7. Define every color token with light **and** dark values (D9), and review both on a demo
   screen.
8. Migrate existing components to the new `interactive()` helper, without changing their
   public API or look.
9. Run refactor pass R0 (section 11.4) as part of the steps above.
   (Step 0 also creates the gallery skeleton of section 14.9: crate, workspace entry, catalogue, helpers, placeholder demos, pseudo-locale and `a11y_lint`.)
10. Gate: `cargo check --workspace --all-targets` is clean with no new warnings.

### 11.3 Agents and file ownership

An agent edits only files in its row, plus its own gallery demo file (section 14.5). If it needs anything else, it records it in its report
(section 15.4).

**Wave 1**

| # | Agent | Owns | Needs |
| --- | --- | --- | --- |
| 1 | Surfaces | `src/surface/**` | tokens |
| 2 | Layout | `src/layout/**` | tokens |
| 3 | Motion | `src/motion/**` (the new items of section 9.2 only; the moved files are read-only for this agent) | tokens, Step 0 motion move |
| 4 | Scroll core | `src/components/scroll/**`, `locales/en-US/scroll.ftl`, `tests/a11y_scroll.rs` | tokens, agent 1 (`Glass`), agent 3 (`Springs`) for polish, not to start |
| 5 | Lists | `src/components/list/**`, `tests/a11y_list.rs` | tokens |
| 6 | Shell colors | in `greece-core`: `src/shell/workspace/nav.rs`, `src/shell/workspace/bars.rs`, `src/toast.rs` | tokens |

Agents 1, 2, 3, 5 and 6 are independent of one another. Agent 4 can start at once and
integrates `Glass` and `Springs` when agents 1 and 3 finish. After all six merge, the
integrator does the shell wiring of section 12.

**Wave 2** (starts once Wave 1 is merged)

| # | Agent | Owns |
| --- | --- | --- |
| 7 | Buttons | `components/controls/{button,split_button,kbd}.rs`, `components/controls/icon_button.rs` |
| 8 | Toggles | `components/controls/{toggle,checkbox,switch,radio}.rs` |
| 9 | Text entry | `components/controls/{text_input,otp,form}.rs`, `components/controls/input/**` |
| 10 | Slider | `components/controls/slider.rs` |
| 11 | Overlays | `components/overlay/{popover,popup,menu,tooltip}.rs` |
| 12 | Modal | `components/overlay/modal.rs` |
| 13 | Feedback | `components/feedback/**`, `greece-core/src/toast.rs` render call |
| 14 | Structure | `components/structure/**` |
| 15 | Text and media | `components/text/**` |
| 16 | Table | `components/data/**` (starts after agents 4 and 5 are merged) |
| 17 | Selects | `components/overlay/{dropdown,menu_button}.rs`, `components/structure/option_card.rs` (starts after agent 11 is merged) |

Agents 7 to 16 run together. Agent 17 starts when agent 11 finishes.

The shell kit stream (S0 to S5, section 13.7) runs beside Wave 2 and owns `greece-core/src/shell/**`.

**Wave 3**

| # | Agent | Owns |
| --- | --- | --- |
| 18 | Interaction | `components/interaction/{drag,long_press,swipe}.rs` |
| 19 | Formatting | `components/interaction/format.rs` |
| 20 | Window controls | `components/interaction/window_controls.rs` |
| 21 | Coverage | `tests/a11y_*.rs` review only: checks every public interactive component has an a11y test |
| 22 | Settings | `components/settings/**`, `locales/en-US/settings.ftl`, `tests/a11y_settings.rs` (needs Wave 2: `Tabs`, `Slider`, `Switch`, `Button`, `OptionCard`) |

### 11.4 Refactor passes (SOLID)

Refactors run as their own steps so they never compete with feature agents for the same
files. Each pass has an owner and a file list.

| Pass | When | Items | Owns |
| --- | --- | --- | --- |
| R0 | Inside Step 0 | R-1 (interactive helper, toggle core skeleton), R-2 (token macro), R-9 (motion move), R-10 (deprecate aliases) | `greece-ui` theme and components wiring, alias definitions in `greece-core` |
| R1 | Between Wave 1 and Wave 2 | R-3 (Shell role traits), R-4 (Screen mirror), R-6 (`Region` facts) | `greece-core/src/shell/mod.rs`, `shell/region.rs`, `shell/resizer.rs`, `app/shell.rs`, `screen.rs` |
| R2 | (none) | R-8 is agent 6's task in Wave 1, and R-5 moves to stream S (section 13.7), so there is no separate R2 pass | n/a |
| R3 | After Wave 2 | R-7 (`Root`) | `greece-core/src/app/**` |

R1 touches `greece-core` only (`shell/mod.rs`, `region.rs`, `resizer.rs`, `app/shell.rs`,
`screen.rs`), so it does not conflict with Wave 2 agents, who work in `greece-ui`. Agent 13's
`toast.rs` call in core is sequenced after agent 6.

### 11.5 Dependency graph

```text
Step 0 ─┬─ A1 Surfaces ────────────────┐
        ├─ A2 Layout                   │
        ├─ A3 Motion ──────────────────┤
        ├─ A4 Scroll core ─────────────┼─ shell wiring ─┐
        ├─ A5 Lists ───────────────────┤                │
        └─ A6 Shell colors ────────────┘                │
                                                        ▼
   Wave 2:  A7 Buttons   A8 Toggles   A9 Text entry   A10 Slider
            A11 Overlays ──► A17 Selects
            A12 Modal   A13 Feedback   A14 Structure   A15 Text/media
            A16 Table (needs A4, A5)
                                                        ▼
   Stream S (greece-core, beside Wave 2):  S0 ──► S1 Sides/Resize
                                               ├─► S2 Nav ──► S4 Presets/Workspace ──► S5 Docs
                                               └─► S3 Footing/Floating

   Wave 3:  A18 Interaction   A19 Formatting   A20 Window controls   A22 Settings   A21 Coverage
```

Critical path: Step 0, then Agent 4 or 5, then Agent 16 (Table). In parallel: Step 0, then
Agent 11 (Overlays), then Agent 17. The waves take about as long as their slowest agent.

---

## 12. Changes in `greece-core`

All small and listed here so nothing is a surprise.

1. Re-export `Room`, `AppWidth`, `Breakpoints` from `greece-ui::layout` (D2), extended to six
   steps (D3). Update every `match` over them (`layout.rs`, `fullscreen.rs`,
   `workspace/layout.rs`, `workspace/mod.rs`, `workspace/nav.rs`) and `ROOM_VARIANT_COUNT`.
2. Replace the body of `motion/` with `pub use greece_ui::motion::*` (D4). The files, tests and
   the `crossfade_opacity` caller in `greece` move or re-point in Step 0.
3. `workspace/nav.rs` fallback nav, `workspace/bars.rs` footing, `toast.rs`: replace literals
   with tokens (`sidebar`, `sidebar_accent`, `footing`, `popover`, `status_*`).
4. Shell scrolling (after Wave 1): wrap in `ScrollArea` the Center region, the Left and Right
   panels, the nav entries, the overlay regions and the footing overflow view. The shell root
   stays `overflow_hidden`; scrolling happens inside each region.
5. `ToastStack` renders with the new `Toast` card (Wave 2, agent 13).
6. `Overlay` trait stays. `Modal` implements it.
7. Window controls (agent 20) are wired into `app/title_bar.rs`.
8. Shell authoring kit (section 13): new `shell/kit/` directory, `WorkspaceShell` and `FullscreenShell` become wrappers over it, and the old `shell/workspace/` internals are removed in step S4.

---

## 13. Shell authoring kit (make shells small)

Goal: building a shell should take a few lines and only the knowledge the author needs.
Today it takes either a 1,700-line copy of `WorkspaceShell` or a hand-written `Shell`.

### 13.1 Problem (measured)

- A custom shell must implement `Render` plus seven `Shell` methods (`id`, `title_bar_options`,
  `footing`, `set_content`, `layout_context`, `set_breakpoints`, and the optional
  `set_region_overrides` and `set_footing_content`). `FullscreenShell`, which does almost
  nothing, is 108 lines. Its `LayoutContext` computation is written twice (in `render` and in
  `layout_context`), and it repeats the router-navigation lookup, the breakpoint handling and
  the room classification that every shell needs.
- `WorkspaceShell` is about 1,700 lines across `mod.rs`, `layout.rs`, `nav.rs`, `bars.rs`,
  `regions.rs` and `springs.rs`, one struct with about 40 fields, plus shared code in
  `resizer.rs`, `region.rs`, `panel.rs` and `overrides.rs`. A variation (for example "nav and
  content only", or "content with a right inspector") means copying it or switching features
  off, and the author has to understand the room feedback loop, springs, available-size
  limits and footing rules to change anything.
- Nothing is reusable on its own. Nav, footing, resizable side regions and the width
  classification loop can only be used through `WorkspaceShell`.

### 13.2 Goals and budget

| Goal | Budget |
| --- | --- |
| A bespoke shell | At most 40 lines, with no knowledge of rooms, springs, layout context or routing |
| A preset (fullscreen, centered, sidebar, workspace) | At most 40 lines each, built only from public kit parts |
| `WorkspaceShell` | Becomes a preset of at most 60 lines plus a thin compatibility wrapper. Its public API and behavior stay the same |
| Each kit module | One responsibility, at most 500 lines, usable without the others |
| Author knowledge | Choose which parts exist and how they are arranged. Everything else is handled by the host |

### 13.3 Architecture: three layers

```text
  Layer 3   Presets and custom shells     ShellSpec + compose()          (what the author writes)
  Layer 2   Modules (opt-in parts)        Sides, Nav, Footing, TitleBar, Floating, Content, Resize
  Layer 1   Host                          ShellHost<L>: Render + Shell implemented once
```

**Layer 1: `ShellHost`.** A generic host that implements `Render` and the full `Shell` trait
**once** for every shell. It owns what every shell repeats:

- the content slot and `set_content`
- breakpoints, the `Room` and `AppWidth` classification, and the room feedback loop
  (the cycle detection that today lives in `workspace/layout.rs`)
- publishing `LayoutContext` (so it is written once, and `layout_context` and `render` cannot
  drift apart)
- the router back and forward state
- title bar options and content, and the footing report to the root
- per-screen region overrides and footing content, handed to the modules that accept them
- requesting animation frames while any module is still moving

Because the host implements the fat `Shell` trait, authors never see it (this resolves R-3
from the host side: authors implement only the small `ShellLayout` trait below).

**Layer 2: modules.** A module is a small struct with its own state. It implements only the
capability traits it needs (interface segregation), so a module is never forced to carry a
method it does not support (Liskov):

```rust
/// Takes part in geometry: how much space does this module claim?
pub trait Measured { fn insets(&self, frame: &Frame) -> Edges<Pixels>; }

/// Has per-frame state (springs, hover, measured sizes).
pub trait Animated { fn update(&mut self, frame: &Frame, dt: f32, cx: &mut App); fn pending(&self) -> bool; }

/// Reacts to the active screen (region overrides, footing content).
pub trait ScreenAware { fn apply_screen(&mut self, screen: &ScreenParts, cx: &mut App); }

/// Produces an element the layout can place.
pub trait Rendered { fn render(&mut self, frame: &Frame, window: &mut Window, cx: &mut App) -> AnyElement; }
```

Modules (each in its own file, each extracted from what `WorkspaceShell` does today):

| Module | Responsibility | State it owns | Configured with | Extracted from |
| --- | --- | --- | --- | --- |
| `Content` | The Center slot: the current view, scrollable by default | content view | `scroll(bool)`, `max_width(px)`, `padding` | `regions.rs::render_center` |
| `Sides` | Left and Right panels: default panels, per-screen overrides, behavior by `AppWidth` (hidden, collapsed, overlay, visible), open and close with springs, overlay mode | panels, springs, drag-hidden set | `adaptive()`, `behavior(region, room, behavior)`, `spring(..)`, `scroll(bool)` | `layout.rs`, `regions.rs`, `springs.rs`, `mod.rs` |
| `Resize` | Handles, limits, dynamic available-size caps, persisted sizes. Used by `Sides` and `Nav`, and usable alone | `RegionResizer`, handle style | `resizable(region)`, `limits(region, min, max)`, `handle_style(..)` | `resizer.rs`, `layout.rs` |
| `Nav` | Metadata-driven navigation: rail, expanded, hover overlay, optional custom renderer | hover state | `from_metadata()`, `renderer(..)`, `widths(rail, expanded)` | `nav.rs` |
| `Footing` | The bottom action row and panel toggles. Reports its height | bar content, overflow state, focus | `bar()`, `panel_toggles(bool)`, `height(px)` | `bars.rs` |
| `TitleBar` | Title bar options and custom left, center and right content | options, content | `integrated()`, `hidden()`, `controls_only()`, `content(..)` | `mod.rs` |
| `Floating` | The Floating slot above everything | panel | `panel(..)` | `regions.rs::render_floating` |

**Layer 3: `ShellSpec` and `compose`.** The author picks modules and, optionally, how they are
arranged.

```rust
/// The small trait a bespoke shell implements (everything else is the host's job).
pub trait ShellLayout: 'static {
    fn compose(&mut self, parts: &mut Parts, cx: &mut ShellCx) -> AnyElement;
}

pub struct ShellSpec { /* id, modules, layout */ }

impl ShellSpec {
    pub fn new(id: impl Into<ShellId>) -> Self;
    pub fn title_bar(self, m: TitleBar) -> Self;
    pub fn nav(self, m: Nav) -> Self;
    pub fn sides(self, m: Sides) -> Self;
    pub fn content(self, m: Content) -> Self;
    pub fn footing(self, m: Footing) -> Self;
    pub fn floating(self, m: Floating) -> Self;
    /// Custom arrangement. Without it, the standard frame is used.
    pub fn compose(self, f: impl FnMut(&mut Parts, &mut ShellCx) -> AnyElement + 'static) -> Self;
    pub fn build(self) -> ShellHost<impl ShellLayout>;
}

/// What `compose` can use. Each accessor returns `None` when the module is not part of the shell.
impl Parts {
    pub fn content(&mut self) -> AnyElement;
    pub fn nav(&mut self) -> Option<AnyElement>;
    pub fn left(&mut self) -> Option<AnyElement>;
    pub fn right(&mut self) -> Option<AnyElement>;
    pub fn footing(&mut self) -> Option<AnyElement>;
    pub fn floating(&mut self) -> Option<AnyElement>;
    pub fn room(&self) -> Room;
    pub fn app_width(&self) -> AppWidth;
    pub fn insets(&self) -> Edges<Pixels>;
}
```

The **standard frame** (used when `compose` is not given) is: title bar area, then a row of
`[nav or left] [content] [right]`, then the footing, with overlays and floating on top. It is
the same arrangement `WorkspaceShell` draws today.

### 13.4 What the author writes

**A custom shell in about 15 lines** (a centered column for onboarding screens):

```rust
pub fn centered(max_width: Pixels) -> ShellSpec {
    ShellSpec::new("Centered")
        .title_bar(TitleBar::controls_only())
        .content(Content::new().scroll(true))
        .compose(move |parts, _cx| {
            div().size_full().flex().justify_center().child(
                div().w_full().max_w(max_width).h_full().child(parts.content()),
            ).into_any_element()
        })
}
```

**`WorkspaceShell` as a preset, about 10 lines** (nav, resizable side panels, footing):

```rust
pub fn workspace() -> ShellSpec {
    ShellSpec::new(ShellId::DEFAULT)
        .title_bar(TitleBar::integrated())
        .nav(Nav::from_metadata())
        .sides(Sides::adaptive().resizable())
        .content(Content::new().scroll(true))
        .footing(Footing::bar().panel_toggles(true))
        .floating(Floating::new())
}
```

**Registering it:** `App::new(..).shell(workspace().left(panel))`, the same as today. A
screen still overrides regions and footing content per screen; the host routes those to the
modules that are `ScreenAware`.

### 13.5 Presets shipped

| Preset | Modules | Target size |
| --- | --- | --- |
| `fullscreen()` | `Content`, `TitleBar::controls_only()` | about 8 lines |
| `centered(max_width)` | `Content` (column), `TitleBar` | about 15 lines |
| `sidebar()` | `Nav`, `Content`, `Footing` | about 10 lines |
| `split()` | `Content`, `Sides` (one side panel, resizable), `Footing` | about 12 lines |
| `workspace()` | all modules | about 10 lines |

More presets are added by adding one file, with no change to the kit (open/closed).

### 13.6 Compatibility

- `WorkspaceShell` and `FullscreenShell` stay as public types with their current builder
  methods (`region`, `behaviors`, `behavior`, `resizable`, `region_resize`, `nav_bar`,
  `breakpoints`, `spring`, `content`, `with_title_bar_options`, `with_title_bar_content`, and so
  on). They become thin wrappers over `ShellHost` and the presets, so `oliva` and the existing
  tests compile unchanged.
- The existing shell and app tests (about 3,700 lines in `shell/tests.rs` and `app/tests.rs`)
  are the parity suite. They must pass without edits other than those already forced by earlier
  steps. The maintainer runs them.
- The `Shell` trait stays the registration contract. After refactor R1 it is split into role
  traits, and the host implements them all.

### 13.7 Work stream S (runs in greece-core, in parallel with Wave 2)

It needs refactor R1 (role traits), Wave 1 (`ScrollArea`, tokens) and the core color migration
(agent 6). It touches only `greece-core/src/shell/**`, which no Wave 2 agent owns.

| Step | Agent | Owns | Depends on |
| --- | --- | --- | --- |
| S0 | Integrator (serial) | `shell/kit/{host,spec,parts,frame,width}.rs`, the capability traits, `Content` and `TitleBar` modules, `FullscreenShell` rewritten on the host as proof | R1, Wave 1 |
| S1 | Sides and Resize | `shell/kit/modules/{sides,resize}.rs`, moves springs, behavior and available-size logic out of `workspace/` | S0 |
| S2 | Nav | `shell/kit/modules/nav.rs` | S0 |
| S3 | Footing, Floating | `shell/kit/modules/{footing,floating}.rs` | S0 |
| S4 | Presets and Workspace | `shell/kit/presets/*.rs`, `WorkspaceShell` wrapper, deletes the now-unused code in `shell/workspace/` | S1, S2, S3 |
| S5 | Docs and example | the shells tutorial (`docs/tutorials/shells`), a custom shell example | S4 |

S1, S2 and S3 run in parallel. S4 is the only step that deletes old code, so the parity suite
is checked right after it.

### 13.8 SOLID mapping

| Problem (section 2.1.4) | How the kit resolves it |
| --- | --- |
| R-3 fat `Shell` trait, silent defaults | Authors implement only `ShellLayout`. The host implements `Shell` once. Modules expose capability traits, so an operation is either supported or absent |
| R-4 mirrored wrapper traits | The host is the only `Shell` implementer for kit shells |
| R-5 `WorkspaceShell` with about 40 fields | Each concern is a module with its own small state. `WorkspaceShell` holds a `ShellHost` |
| R-6 `Region` facts scattered | `Sides` and `Resize` read per-region facts from methods on `Region` (done in R1) |

### 13.9 Acceptance

- The `centered` example above compiles as written and renders content in a centered column.
- `workspace()` is at most 60 lines, and no file in `shell/kit/` exceeds 500 lines.
- A shell with only `Nav` and `Content` needs no code that mentions rooms, springs or layout
  context.
- The parity suite passes (run by the maintainer).
- Every module has a unit test with a fake `Frame`, and at least one GPUI render test.
- The shells tutorial shows: a preset, a modified preset, and a bespoke `compose` shell.

### 13.10 Risks

| Risk | Effect | Mitigation |
| --- | --- | --- |
| Behavior drift when logic moves out of `WorkspaceShell` | Regressions in resize, nav and footing | Extract, do not rewrite. The parity suite runs after S4, and S1 to S3 keep the original function bodies |
| The host or `Parts` API is too narrow for a real shell | Authors fall back to hand-written shells | a fourth, unusual example shell is written during S0 to test the API, and the tutorial examples in S5 are real shells |
| Too many small traits | Harder to read | Only four capability traits, each with at least two implementers, in line with SOLID rule 6 |

---

## 14. Gallery app (the test application)

A single binary application, `crates/greece-gallery`, that shows **every component, layer and
shell in this plan**, in every state, in light and dark. It is the manual test bench, the
integration check of the public API, and the living status board of the work.

It replaces "write an example app at the end". It is created in Step 0 as a skeleton that
already lists every planned component, and each agent fills in its own demo as part of its
work.

### 14.1 Purposes

1. **Visual testing.** Look at each component in default, hover, focus, pressed, disabled,
   selected, busy and error states, with long text, in light and dark, with opacity and blur
   on and off, at all six width steps, at different interface scales and with a pseudo-locale.
2. **API check.** It depends only on the `greece` facade, exactly as an application would, so
   a component that is awkward to use, or missing from the facade, shows up immediately.
3. **Status board.** The Overview screen lists every catalogue entry with its status
   (`Planned`, `InProgress`, `Done`), so progress is visible without reading branches.
4. **Headless smoke tests.** Every demo renders in a GPUI test in both themes and at each
   width, and the accessibility tree is checked (section 14.7).

### 14.2 Crate layout

```text
crates/greece-gallery/
├── Cargo.toml                  binary, publish = false, depends on `greece` only
├── assets/
│   ├── icons/                  a small icon set used by demos
│   └── images/                 a busy background picture and sample pictures for layer tests
├── locales/
│   ├── en-US/<group>.ftl       one file per demo group (strings of the gallery itself)
│   └── en-XA/                  generated pseudo-locale (see 14.6), not committed
├── src/
│   ├── main.rs                 App setup: stores, theme, shells, routes, ftl dir
│   ├── route.rs                Route enum: one variant per screen
│   ├── catalog.rs              concatenates every group's entries. Frozen after Step 0
│   ├── frame.rs                DemoFrame, StateRow, WidthProbe, SurfaceStage (see 14.4)
│   ├── controls.rs             the global controls in the footing (see 14.3)
│   ├── overview.rs             the status board and search
│   └── demos/
│       ├── mod.rs              declares every demo module. Frozen after Step 0
│       ├── layers.rs           surfaces, glass, opacity, blur, scrim
│       ├── layout.rs           the six-step ladder, width probe, Room and AppWidth readout
│       ├── motion.rs           springs, hover fade, press scale, presence, flight, cascade
│       ├── scroll.rs           scroll area, scrollbar modes, smooth scroll, scroll to top
│       ├── lists.rs            virtual list (100k rows), lazy, scroll anchor, edge fade, carousel
│       ├── buttons.rs          button variants, sizes, shapes, split button, kbd
│       ├── toggles.rs          checkbox, switch, radio group
│       ├── text_entry.rs       text input, otp, form and field
│       ├── slider.rs           slider, range slider
│       ├── overlays.rs         popover, popup, menu, tooltip
│       ├── modal.rs            modal and dialogs
│       ├── selects.rs          dropdown, menu button, option card
│       ├── feedback.rs         toast, notice, badge, skeleton, spinner, empty state, hint
│       ├── structure.rs        card, panel, separator, tabs, page dots, info card, nav bar
│       ├── text.rs             label variants, clipped text, icon, image, avatar
│       ├── data.rs             table
│       ├── interaction.rs      drag and drop, long press, swipe
│       ├── formatting.rs       number and time helpers
│       ├── window_controls.rs  window buttons in both styles
│       ├── settings.rs         the appearance settings panel
│       └── shells.rs           every shell preset and a custom compose shell
└── tests/
    └── gallery_<group>.rs      one smoke test file per demo group
```

The workspace `Cargo.toml` adds `crates/greece-gallery` as a member in Step 0.

### 14.3 Global controls (always available)

A footing row in the gallery shell (the footing is the new bottom row) holds controls that
change the whole app, so any demo can be checked under any condition without editing code:

| Control | Effect |
| --- | --- |
| Theme | Light, dark, system |
| Scale | Interface scale, 0.5 to 2.0 |
| Rounding | Square, subtle, rounded, round |
| Row size | Compact, regular, spacious |
| Opacity | Window opacity (when transparent) |
| Blur | Frosted surfaces on or off |
| Reduce motion | Instant animations |
| Locale | `en-US`, and `en-XA` (pseudo-locale, 14.6) |
| Readout | Live `Room`, `AppWidth`, content width, and safe insets |

Until the settings component exists (Wave 3), these controls are built from the components
that exist at that point and use `Theme` overrides directly. After agent 22 delivers the
settings panel, `controls.rs` reuses it, so the panel is also tested in place.

### 14.4 Shared demo helpers (`frame.rs`, created in Step 0)

| Helper | Purpose |
| --- | --- |
| `DemoSection` | A titled block (title and description are message keys) with one or more demos |
| `DemoFrame` | A framed stage for one component, with its name, the catalogue status, and a per-frame toggle for disabled |
| `StateRow` | Lays a component out in all its states side by side: default, focused, pressed, disabled, selected, busy, error |
| `WidthProbe` | A container whose width can be set to the minimum of each of the six steps (Tiny to Grand) so responsive components can be checked without resizing the window |
| `SurfaceStage` | A busy background (image and gradient) behind the component, for checking translucent and frosted layers |
| `Note` | A short line explaining what to look for in a demo (also a message key) |

### 14.5 Catalogue registry and ownership

Every component in section 9 has exactly one catalogue entry:

```rust
pub struct Entry {
    pub name: &'static str,           // "ScrollArea"
    pub group: Group,                 // Scroll, Lists, Controls, Overlay, ...
    pub status: Status,               // Planned, InProgress, Done
    pub agent: u8,                    // owner from section 11.3
    pub demo: fn(&mut Window, &mut App) -> AnyElement,
}
```

Each demo file exports `pub fn entries() -> Vec<Entry>`. `catalog.rs` only concatenates those
lists, so no shared file is edited after Step 0. Step 0 creates all demo files with one entry
per planned component, status `Planned`, and a placeholder demo that shows the component
name and "Planned". An agent replaces the placeholders for its components, sets `status`
to `Done`, and adds the demo states required by section 14.8.

| Demo file | Owner (section 11.3) |
| --- | --- |
| `layers.rs` | Agent 1 (surfaces) |
| `layout.rs` | Agent 2 (layout) |
| `motion.rs` | Agent 3 (motion) |
| `scroll.rs` | Agent 4 (scroll core) |
| `lists.rs` | Agent 5 (lists) |
| `buttons.rs` | Agent 7 |
| `toggles.rs` | Agent 8 |
| `text_entry.rs` | Agent 9 |
| `slider.rs` | Agent 10 |
| `overlays.rs` | Agent 11 |
| `modal.rs` | Agent 12 |
| `feedback.rs` | Agent 13 |
| `structure.rs` | Agent 14 |
| `text.rs` | Agent 15 |
| `data.rs` | Agent 16 |
| `selects.rs` | Agent 17 |
| `interaction.rs` | Agent 18 |
| `formatting.rs` | Agent 19 |
| `window_controls.rs` | Agent 20 |
| `settings.rs` | Agent 22 |
| `shells.rs` | Stream S, step S5 |

Agent 6 (shell colors) and agent 21 (coverage) own no demo file. Agent 6's work is visible in
the gallery shell itself, and agent 21 checks the catalogue for gaps.

### 14.6 Localization of the gallery

- Every visible string in the gallery is a message key in its group's `locales/en-US/*.ftl`.
  The gallery follows the same rules as the components.
- A **pseudo-locale** `en-XA` is produced at startup from the `en-US` messages by a function
  in `greece-ui::i18n` (added in Step 0): it accents vowels, wraps text in brackets and
  lengthens it by about 40 percent. Switching to it shows immediately which strings are not
  translated (no accents, no brackets) and which layouts break when text grows. Components
  must pass this check.

### 14.7 Tests (written by agents, run by the maintainer)

| Test | What it checks |
| --- | --- |
| Catalogue completeness | Every component in section 9 has one entry, names are unique, and no entry is left `Planned` at the end of its wave |
| Demo render smoke | Each `Done` demo renders without panic in light and dark and at the minimum width of each of the six steps |
| Accessibility lint | A generic check in `greece-ui::testing` (`a11y_lint`, added in Step 0) walks the accessibility tree of each demo: every focusable or clickable node has a role and a non-empty label, ids are unique, and no two siblings share a position in a set |
| Pseudo-locale | Rendering under `en-XA` finds no visible text node without accents or brackets (so a hard-coded string fails) |
| Token audit | A test searches `greece-ui/src` for color, radius and size literals outside documented constants and reports them |

### 14.8 What each demo must show

For every component the demo file contains:

1. The component in all its states (`StateRow`), including disabled and, where relevant,
   busy, error, selected and indeterminate.
2. A long-text case and a very short one.
3. The component inside a `WidthProbe` if it adapts to width (tabs, table, menu, footing,
   shells).
4. The component on a `SurfaceStage` if it is translucent or frosted.
5. Keyboard operation documented in a `Note` (the keys that work).
6. A live-updating readout for controlled components (the value the caller holds), so that
   controlled behavior is visible.

### 14.9 Step 0 and wave gates

- **Step 0** creates the crate, workspace entry, `main.rs`, routes (one per demo group),
  `frame.rs`, the catalogue with every planned entry as `Planned`, placeholder demos, the
  asset folders, the pseudo-locale function, `a11y_lint`, and a minimal working `controls.rs`
  (theme, locale and readout) built from the components that exist today.
- `cargo check -p greece-gallery` is part of every gate in section 11.1.
- `cargo run -p greece-gallery` is run by the maintainer after each wave, as the visual
  review. The maintainer reports anything wrong against the component, and the owning agent
  fixes it.
- At the end of Wave 3 every entry is `Done` and the Overview shows no `Planned` item.

### 14.10 Risks

| Risk | Effect | Mitigation |
| --- | --- | --- |
| The gallery becomes a second copy of component logic | Drift | Demos only call public APIs, and the crate depends on `greece` alone, so it cannot reach private items |
| Many agents touch the gallery | Merge conflicts | One demo file per agent. `catalog.rs`, `mod.rs` and `route.rs` are frozen after Step 0 |
| Placeholder demos hide missing work | False sense of progress | The completeness test fails when an entry is still `Planned` at the end of its wave |
| Demos are too shallow to catch visual bugs | Bugs reach applications | Section 14.8 lists the required states, and the reviewer sub-agent checks a demo against that list at each gate |

---

## 15. Git and parallel execution protocol

1. The integrator creates one worktree per agent from the merge of Step 0:
   `git worktree add ../wt-<agent> -b ui/<agent>`.
2. All worktrees use the same `CARGO_TARGET_DIR` so GPUI is compiled once. Concurrent cargo
   runs wait for one another's lock, and checks are short once that cache is warm.
3. An agent works only in its worktree, edits only its owned files, and commits to its branch.
4. The integrator merges branches in dependency order. Because ownership is disjoint, merges
   are clean. Conflicts mean an ownership rule was broken and the branch is sent back.
5. After every merge batch the integrator runs `cargo check --workspace --all-targets` and
   reports.
6. **Nobody except the maintainer runs `cargo test`.** Agents run `cargo check` and
   `cargo clippy` only.

### 15.1 Agent brief template

Each agent receives:

- The goal and the exact list of components from section 9 for its row.
- Its owned files (section 11.3) and the files it must not touch.
- The contract of section 10 as a checklist, and the SOLID rules of section 2.1.2.
- The foundation files to read: `theme/tokens.rs`, `msg.rs`, `interactive.rs`, `motion/`,
  and one existing component as a style reference.
- The instruction to stop and report rather than edit a shared file.

### 15.2 Agent report format

Each agent returns: components finished, components partial (with reasons), tokens and keys
it needs that do not exist, gpui limitations found, the SOLID checklist with a yes or no for each rule (and the fix or justification for every no), any `REFACTOR:` items, and the list of files it changed.

### 15.3 Definition of done (per agent)

- `cargo check -p greece-ui --all-targets` clean, no new warnings.
- No color, radius, size or duration literal outside documented constants.
- Every visible string is a `Msg` with a key in its `.ftl`.
- a11y test written for each interactive component.
- Public items documented.
- SOLID checklist (section 2.1.2) filled, and the gate review returned *pass*.

### 15.4 Requests for shared changes

A needed token, metric or helper is written in the report as `REQUEST: <what>, <why>,
<proposed name and value>`. The integrator batches requests, applies them in one commit on the
main line, and rebases the waiting branches. Agents meanwhile use the closest existing token
and leave a `// TODO(token): <name>` that the integrator resolves.

---

## 16. Risks

| Risk | Effect | Mitigation |
| --- | --- | --- |
| GPUI has backdrop blur but no backdrop saturation in the pinned revision | Frosted bars are less vivid than Sonora's look | Accept the difference, or have agent 1 approximate it with a tinted fill. Blur-off fallback stays the solid popover fill |
| GPUI scroll and list APIs differ from the assumptions | Rework in agents 4 and 5 | Those agents prototype against `ListState` and `ScrollHandle` first and report |
| Shared `CARGO_TARGET_DIR` lock contention | Slower checks when many agents run | Short checks; stagger Wave 2 starts if needed |
| Moving `Room` into `greece-ui` (D2) breaks paths | Compile errors in core | Re-exports at the old paths, verified in Step 0 |
| Six-step ladder changes behavior at the extremes | Screens below 360 px or at 1440 px and above change class | `Tiny` acts as `Narrow` and `Grand` as `Spacious` in all existing shell logic until an app opts in (section 7.5) |
| Moving motion into `greece-ui` (D4) breaks imports | Compile errors in core and the `greece` facade | `greece-core::motion` re-exports everything at the same paths. The module has no dependency on the rest of core, verified in Step 0 |
| The shell kit (section 13) changes how shells are built | Regressions in workspace behavior | Parity suite, extract-not-rewrite rule, compatibility wrappers (section 13.6) |
| Light and dark token values both needed in Step 0 | Step 0 takes longer | The token macro forces both columns, and values are reviewed in both themes on one demo screen |
| Token set is incomplete | Agents block or invent literals | Broad token list in Step 0, request process (15.4) |
| Token values look wrong | Visual rework | Step 0 values reviewed by eye on a demo screen before Wave 1 starts |
| Big components (`Table`, `Menu`, `TextInput`) exceed one agent's budget | Partial delivery | Each is split by milestone in the brief (for `Table`: layout, then sort, then selection, then keyboard); partial delivery is reported, not hidden |
| Localization drift | Untranslated strings | Contract item 5, and a test that every key referenced in code exists in `en-US` |
| Accessibility regressions | Screen-reader gaps | Contract item 6, agent 21 audit |
| Over-abstraction in the name of SOLID | More traits than value, slower compile, harder reading | Rule 6 (a trait needs two implementers or a documented seam) and the YAGNI note in section 2.1 |
| Refactors of existing code break public paths | Compile errors downstream | Keep deprecated wrappers for one release and re-exports at old paths. `oliva` is not checked until the maintainer asks (section 18) |
| SOLID review is subjective | Inconsistent verdicts | The ten rules are mechanical yes/no checks with numeric limits |

---

## 17. Out of scope (explicitly not implemented)

- Media and audio widgets: cover art loading and caching, color palettes from images,
  visualizers, level meters, frequency response graphs and sketches, the arrow-ring download
  mark.
- Domain widgets: pins and pinnable rows, links lists of people or artists, the cover-based
  parts of a card, "explicit" and recommendation marks beyond the generic `Badge`.
- Decorative GPU effects: lattice and waves backgrounds, sparkle, wallpaper handling, shaders.
- Filter builders for a specific dataset (range and flag filters). A generic table filter may
  be added later if needed.
- QR code rendering and a runout (marquee) text effect. Both can be added later without
  changing anything here.

---

## 18. Confirmed decisions and assumed defaults

Confirmed by the maintainer: D1, D2, D5, D6, D7, D8 (as the defaults in section 4), **D3 six
steps**, **D4 move core motion into `greece-ui`**, **D9 light and dark from Step 0**, **D10 a
small settings component**.

Smaller points, with the default the plan assumes (change any by editing this list):

1. **Concurrency (D11).** Up to 6 agents in Wave 1, up to 10 in Wave 2, up to 5 in Wave 3.
2. **Six-step names.** `Tiny`, `Narrow`, `Regular`, `Wide`, `Spacious`, `Grand`, with the
   default minimums of section 7.5. Names and numbers can be changed in Step 0 without
   affecting the rest of the plan.
3. **Settings persistence.** The settings component has none. The application stores
   `AppearanceSettings` and calls `apply`.
4. **Theme `System` option.** `AppearanceSettings::theme` includes `System`. Following the OS
   preference uses GPUI's window appearance. If the platform does not report it, `System`
   behaves as `Dark`.
5. **Tests.** Only the maintainer runs `cargo test`. Agents run `cargo check` and
   `cargo clippy`.
6. **Reference application (Sonora).** Sonora is used for visual and behavioral orientation
   only. No code, names or assets are copied (Sonora is GPL-3.0, Greece is MIT). If a future
   decision is to relicense Greece as GPL-compatible, this constraint can be revisited.
7. **Shell kit presets.** `fullscreen`, `centered`, `sidebar`, `split`, `workspace`, with the
   module names of section 13.3. Names can be changed at S0 without affecting the rest.
8. **`oliva`.** It is out of scope for now. No agent builds, edits or ports it, and no wave
   gate checks it. Compatibility is still kept through re-exports and wrappers, so it can be
   brought up to date later in one pass.
9. **Gallery.** One binary crate, `greece-gallery`, depending on the `greece` facade only, created
   in Step 0 and filled in by each agent (section 14). It is a workspace member, it is not
   published, and it does not replace `oliva`, which stays out of scope.
10. **Documentation.** Public items get `///` docs in their branch. The HTML maintainer docs
   under `docs/maintainers/greece-ui/` are updated once, by the integrator, after Wave 3.

---

## 19. Appendix: i18n keys added per group (initial list)

Agents extend this list in their own `.ftl` file.

| File | Keys |
| --- | --- |
| `scroll.ftl` | `greece-scrollbar-label`, `greece-scroll-to-top`, `greece-scroll-area-label` |
| `controls.ftl` | `greece-button-busy`, `greece-checkbox-mixed`, `greece-slider-value`, `greece-input-clear`, `greece-otp-slot` (`{ $index }` of `{ $count }`), `greece-form-required`, `greece-form-submit` |
| `overlay.ftl` | `greece-dialog-close`, `greece-menu-search`, `greece-menu-empty`, `greece-select-placeholder`, `greece-popover-close` |
| `feedback.ftl` | `greece-toast-dismiss`, `greece-toast-error`, `greece-toast-success`, `greece-toast-warning`, `greece-toast-info`, `greece-empty-state`, `greece-loading` (existing) |
| `structure.ftl` | `greece-tabs-list`, `greece-tab-more`, `greece-page-dots`, `greece-page-dot` (`{ $index }` of `{ $count }`), `greece-panel-resize` |
| `data.ftl` | `greece-table-sort-ascending`, `greece-table-sort-descending`, `greece-table-sort-none`, `greece-table-empty`, `greece-table-rows` (`{ $count }` plural) |
| `settings.ftl` | `greece-settings-appearance`, `greece-settings-theme`, `greece-settings-theme-light`, `greece-settings-theme-dark`, `greece-settings-theme-system`, `greece-settings-scale`, `greece-settings-rounding`, `greece-settings-rounding-square`, `greece-settings-rounding-subtle`, `greece-settings-rounding-rounded`, `greece-settings-rounding-round`, `greece-settings-row-size`, `greece-settings-row-compact`, `greece-settings-row-regular`, `greece-settings-row-spacious`, `greece-settings-opacity`, `greece-settings-blur`, `greece-settings-reduce-motion`, `greece-settings-motion-pace` |
| `interaction.ftl` | `greece-drag-handle`, `greece-drop-above`, `greece-drop-below`, `greece-drop-into`, `greece-window-minimize`, `greece-window-maximize`, `greece-window-close` |
