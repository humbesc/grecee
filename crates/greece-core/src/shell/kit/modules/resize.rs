//! The resize module: drag handles, limits and dynamic size caps.

use crate::shell::{
    MIN_CONTENT_GUTTER, Region, RegionResize, RegionResizer, ResizeHandleStyle, ShellId,
    clamp_inline_size,
};
use gpui::{AnyElement, App, IntoElement, Pixels, Window, px};
use greece_ui::ThemeContextExt;
use greece_ui::ui_memory::{UiKey, recall, remember};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

use crate::shell::kit::updater::Updater;

/// Real minimum visible size for ordinary side regions.
pub const SIDE_REGION_MIN_SIZE: Pixels = px(150.0);

/// A region's size contribution when computing dynamic available limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvailableSize {
    /// Size before the dynamic limit is applied.
    pub base: Pixels,
    /// Minimum size when the region can be dynamically reduced.
    pub min: Pixels,
    /// True when a dynamic limit can change the region's size.
    pub flexible: bool,
}

impl AvailableSize {
    /// A region whose size a dynamic limit never changes.
    pub const fn fixed(size: Pixels) -> Self {
        Self {
            base: size,
            min: size,
            flexible: false,
        }
    }

    /// A region that can shrink from `base` down to `min`.
    pub const fn flexible(base: Pixels, min: Pixels) -> Self {
        Self {
            base,
            min,
            flexible: true,
        }
    }
}

/// Key of the nav's set of folded group labels.
fn folded_key() -> UiKey {
    UiKey::new(["nav", "groups", "folded"])
}

/// Restores shell facts the first time each is seen and saves changes after.
///
/// Called once per frame from [`Modules::sync`](super::Modules::sync). A fact
/// of the wrong shape (NaN, a string for a number) is ignored; a size is
/// clamped by the resizer's own limits (8.6).
pub(super) fn sync_facts(modules: &mut super::Modules, cx: &mut App) {
    let super::Modules {
        resize, sides, nav, ..
    } = modules;
    for region in [Region::Left, Region::Right] {
        let size_key = resize.fact_key(region, "size");
        if resize.resizer.is_resizable(region) {
            if resize.facts.sizes.insert(region) {
                if let Some(size) =
                    recall::<f32>(&size_key, cx).filter(|s| s.is_finite() && *s > 0.0)
                {
                    resize.resizer.resize_region(region, px(size));
                }
                if let Some(size) = resize.resizer.resized_inline_size(region) {
                    resize.facts.seed(&size_key, &size.as_f32());
                }
            }
            if let Some(size) = resize.resizer.resized_inline_size(region) {
                resize.facts.publish(&size_key, &size.as_f32(), cx);
            }
        }
        let Some(sides) = sides.as_mut() else {
            continue;
        };
        if !sides.has_default_region(region) {
            continue;
        }
        let open_key = resize.fact_key(region, "open");
        let hidden_key = resize.fact_key(region, "hidden_by_drag");
        if resize.facts.panels.insert(region) {
            if let Some(open) = recall::<bool>(&open_key, cx) {
                sides.restore_open(region, open);
            }
            if let Some(hidden) = recall::<bool>(&hidden_key, cx) {
                sides.restore_hidden_by_drag(region, hidden);
            }
            if let Some(open) = sides.default_open(region) {
                resize.facts.seed(&open_key, &open);
            }
            if sides.is_adaptive(region) {
                resize
                    .facts
                    .seed(&hidden_key, &sides.hidden_by_drag(region));
            }
        }
        if let Some(open) = sides.default_open(region) {
            resize.facts.publish(&open_key, &open, cx);
        }
        if sides.is_adaptive(region) {
            let hidden = sides.hidden_by_drag(region);
            resize.facts.publish(&hidden_key, &hidden, cx);
        }
    }
    if let Some(nav) = nav.as_mut() {
        let key = folded_key();
        if !resize.facts.nav {
            resize.facts.nav = true;
            if let Some(labels) = recall::<Vec<String>>(&key, cx) {
                nav.restore_folded(labels);
            }
            resize.facts.seed(&key, &nav.folded_labels());
        }
        resize.facts.publish(&key, &nav.folded_labels(), cx);
    }
}

/// Resize state shared by the side panels and the nav.
///
/// Usable alone: a shell with one resizable panel needs no `Sides`.
#[derive(Clone)]
pub struct Resize {
    resizer: RegionResizer,
    style: Option<ResizeHandleStyle>,
    /// Names the shell in saved facts (`shell/<id>/<region>/...`).
    shell: ShellId,
    facts: Facts,
}

/// What was restored and what was last handed to [`UiMemory`](greece_ui::ui_memory::UiMemory).
///
/// Facts are saved by comparing the live state with `last` once per frame, so
/// the code that changes a size or an open state needs no save call (8.4).
#[derive(Clone, Default)]
struct Facts {
    last: BTreeMap<String, serde_json::Value>,
    sizes: BTreeSet<Region>,
    panels: BTreeSet<Region>,
    nav: bool,
}

impl Facts {
    /// Remembers `value` unless it is what was already remembered or restored.
    fn publish<T: Serialize>(&mut self, key: &UiKey, value: &T, cx: &mut App) {
        let Ok(json) = serde_json::to_value(value) else {
            return;
        };
        if self.last.get(key.as_str()) != Some(&json) {
            self.last.insert(key.as_str().to_owned(), json);
            remember(key, value, cx);
        }
    }

    /// Marks `value` as already stored, so a restore is not written back.
    fn seed<T: Serialize>(&mut self, key: &UiKey, value: &T) {
        if let Ok(json) = serde_json::to_value(value) {
            self.last.insert(key.as_str().to_owned(), json);
        }
    }
}

impl Default for Resize {
    fn default() -> Self {
        Self::new()
    }
}

impl Resize {
    /// Left and Right are resizable with the real side minimum.
    pub fn new() -> Self {
        let mut resizer = RegionResizer::new();
        for region in [Region::Left, Region::Right] {
            resizer.set_region_resize(region, RegionResize::new(SIDE_REGION_MIN_SIZE, None));
        }
        Self {
            resizer,
            style: None,
            shell: ShellId::DEFAULT,
            facts: Facts::default(),
        }
    }

    /// Names the shell these facts belong to. Two shells with one name share
    /// their saved sizes.
    pub fn set_shell(&mut self, shell: ShellId) {
        self.shell = shell;
    }

    /// Key of a shell fact: `shell/<shell id>/<region>/<fact>`. The id is
    /// escaped as one segment, so a `/` in it cannot split the path.
    pub fn fact_key(&self, region: Region, fact: &str) -> UiKey {
        UiKey::new(["shell", self.shell.as_str(), region.name(), fact])
    }

    /// Declares whether `region` can be resized by the user.
    pub fn resizable(mut self, region: Region, resizable: bool) -> Self {
        self.resizer.set_resizable(region, resizable);
        self
    }

    /// Sets the limits of `region`.
    pub fn limits(mut self, region: Region, min: Pixels, max: impl Into<Option<Pixels>>) -> Self {
        self.resizer
            .set_region_resize(region, RegionResize::new(min, max));
        self
    }

    /// Draws handles with `style` instead of the theme's.
    pub fn handle_style(mut self, style: ResizeHandleStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Replaces the whole resize state.
    pub fn with_resizer(mut self, resizer: RegionResizer) -> Self {
        self.resizer = resizer;
        self
    }

    /// The resize state.
    pub fn resizer(&self) -> &RegionResizer {
        &self.resizer
    }

    /// The resize state, mutably.
    pub fn resizer_mut(&mut self) -> &mut RegionResizer {
        &mut self.resizer
    }

    /// A drag handle for `region`, or `None` when it cannot be resized.
    ///
    /// `on_resize` receives the new size while dragging.
    pub fn handle(
        &self,
        region: Region,
        start_size: Pixels,
        cx: &App,
        on_resize: impl Fn(Pixels, &mut Window, &mut App) + 'static,
    ) -> Option<AnyElement> {
        let style = self
            .style
            .unwrap_or_else(|| ResizeHandleStyle::from_theme(cx.theme()));
        self.resizer
            .resize_handle_with_style(region, start_size, style, on_resize)
            .map(IntoElement::into_any_element)
    }

    /// A drag handle for `region` that reports to the shell's modules.
    ///
    /// Dragging calls [`Modules::resize_region`](super::Modules::resize_region)
    /// through `updater` and repaints when the size was applied.
    pub fn drag_handle(
        &self,
        region: Region,
        start_size: Pixels,
        updater: &Updater,
        cx: &App,
    ) -> Option<AnyElement> {
        let updater = updater.clone();
        self.handle(region, start_size, cx, move |size, _window, cx| {
            updater.update(cx, |modules| {
                let applied = modules.resize_region(region, size).is_some();
                ((), applied)
            });
        })
    }

    /// Resolves the final sizes of two opposite regions for an available
    /// extent. The result is a fixed point of the rule "each region may use
    /// the space left by the other, minus the content gutter".
    pub fn resolve_pair(extent: Pixels, a: AvailableSize, b: AvailableSize) -> (Pixels, Pixels) {
        let total = (extent - MIN_CONTENT_GUTTER).max(px(0.0));
        match (a.flexible, b.flexible) {
            (false, false) => (a.base, b.base),
            (true, false) => {
                let available = (total - b.base).max(px(0.0));
                (clamp_inline_size(a.base, a.min, Some(available)), b.base)
            }
            (false, true) => {
                let available = (total - a.base).max(px(0.0));
                (a.base, clamp_inline_size(b.base, b.min, Some(available)))
            }
            (true, true) => Self::allocate_flexible_pair(total, a, b),
        }
    }

    /// Splits `total` between two flexible regions without oscillation.
    ///
    /// When the regions fit, both keep their base size. Otherwise the smaller
    /// base is preserved and the larger takes the rest, unless both exceed
    /// half of the available extent, in which case they share it equally.
    /// Minimums win when the viewport is too small.
    fn allocate_flexible_pair(
        total: Pixels,
        a: AvailableSize,
        b: AvailableSize,
    ) -> (Pixels, Pixels) {
        let a_base = a.base.max(a.min);
        let b_base = b.base.max(b.min);
        if a_base + b_base <= total {
            return (a_base, b_base);
        }
        if a.min + b.min >= total {
            return (a.min, b.min);
        }

        let half = px(total.as_f32() * 0.5);
        let (mut a_size, mut b_size) = if a_base.min(b_base) <= half {
            if a_base <= b_base {
                (a_base, (total - a_base).max(px(0.0)))
            } else {
                ((total - b_base).max(px(0.0)), b_base)
            }
        } else {
            (half, half)
        };

        a_size = a_size.max(a.min);
        b_size = b_size.max(b.min);
        if a_size + b_size > total {
            if a_size == a.min && b_size > b.min {
                b_size = (total - a_size).max(b.min);
            } else if b_size == b.min && a_size > a.min {
                a_size = (total - b_size).max(a.min);
            }
        }
        (a_size, b_size)
    }

    /// The dynamic available inline size of Left and Right, given what each
    /// contributes. Each side may use what the other leaves, minus the gutter.
    pub fn available_pair(
        extent: Pixels,
        left: AvailableSize,
        right: AvailableSize,
    ) -> [(Region, Pixels); 2] {
        let (left_size, right_size) = Self::resolve_pair(extent, left, right);
        [
            (
                Region::Left,
                (extent - right_size - MIN_CONTENT_GUTTER).max(px(0.0)),
            ),
            (
                Region::Right,
                (extent - left_size - MIN_CONTENT_GUTTER).max(px(0.0)),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_that_fit_keep_their_size() {
        let (a, b) = Resize::resolve_pair(
            px(1000.0),
            AvailableSize::flexible(px(200.0), px(150.0)),
            AvailableSize::flexible(px(300.0), px(150.0)),
        );
        assert_eq!((a, b), (px(200.0), px(300.0)));
    }

    #[test]
    fn minimums_win_in_a_tiny_window() {
        let (a, b) = Resize::resolve_pair(
            px(200.0),
            AvailableSize::flexible(px(200.0), px(150.0)),
            AvailableSize::flexible(px(300.0), px(150.0)),
        );
        assert_eq!((a, b), (px(150.0), px(150.0)));
    }

    #[test]
    fn a_fixed_neighbor_limits_a_flexible_region() {
        let [(_, left_cap), (_, right_cap)] = Resize::available_pair(
            px(600.0),
            AvailableSize::flexible(px(400.0), px(150.0)),
            AvailableSize::fixed(px(200.0)),
        );
        assert_eq!(left_cap, px(390.0));
        assert_eq!(right_cap, px(200.0));
    }

    #[test]
    fn new_declares_the_side_minimum() {
        let resize = Resize::new();
        assert_eq!(
            resize.resizer().resize_config(Region::Left).min_inline_size,
            SIDE_REGION_MIN_SIZE
        );
    }
}
