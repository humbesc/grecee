//! A value slider and a two-handle range slider.
//!
//! Responsibility: the public builders and the meaning of a change
//! (one value, or a low and high pair). Drawing lives in `lane`, input in `input`, and
//! the number math in `scale`.
//!
//! Layer: sits on whatever surface holds it. States: default, hover, pressed
//! (dragging), focus-visible, disabled. The handle shows a value bubble while
//! dragged or focused when `bubble(true)` is set.
//!
//! Keyboard (on a focused handle): Right or Up adds one step, Left or Down
//! subtracts one, Page Up and Page Down move by the page step, Home and End
//! jump to the ends. Screen readers can use increment and decrement. The
//! pointer moves the nearest handle to the press and drags it.
//!
//! ```ignore
//! Slider::new("volume", value)
//!     .label("app-volume")
//!     .range(0.0, 100.0)
//!     .step(5.0)
//!     .on_change(|next, _window, cx| { /* store `next` */ });
//! ```

mod input;
mod lane;
mod scale;

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, ElementId, RenderOnce, Window};

use self::lane::{Lane, OnChange, ValueText};
use self::scale::Scale;
use crate::msg::Msg;

/// Callback that receives the next value of a `Slider`.
type OnValue = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// Callback that receives the next `(low, high)` of a `RangeSlider`.
type OnRange = Rc<dyn Fn(f32, f32, &mut Window, &mut App)>;

/// Formats `value` with as many decimals as `step` has, so 0.25 steps show 0.25.
fn plain_text(step: f32) -> ValueText {
    let decimals = if step > 0.0 {
        let text = step.to_string();
        text.split_once('.').map_or(0, |(_, frac)| frac.len())
    } else {
        2
    };
    Rc::new(move |v| Msg::literal(format!("{v:.decimals$}")))
}

/// Settings both sliders share; each builder forwards to one of these.
struct Common {
    min: f32,
    max: f32,
    step: f32,
    page: Option<f32>,
    label: Option<Msg>,
    disabled: bool,
    bubble: bool,
    text: Option<ValueText>,
}

impl Common {
    fn new() -> Self {
        Self {
            min: 0.0,
            max: 1.0,
            step: 0.0,
            page: None,
            label: None,
            disabled: false,
            bubble: false,
            text: None,
        }
    }

    /// The handle name. A slider without a label has no spoken name.
    fn name(&self, id: &ElementId) -> Msg {
        debug_assert!(self.label.is_some(), "slider `{id}` has no spoken name");
        self.label.clone().unwrap_or_else(|| Msg::literal(""))
    }

    fn lane(
        self,
        id: ElementId,
        values: Vec<f32>,
        names: Vec<Msg>,
        on_change: Option<OnChange>,
    ) -> Lane {
        let scale = Scale::new(self.min, self.max, self.step, self.page);
        Lane {
            values: values.into_iter().map(|v| scale.snap(v)).collect(),
            text: self.text.unwrap_or_else(|| plain_text(scale.step)),
            scale,
            id,
            names,
            disabled: self.disabled,
            bubble: self.bubble,
            on_change,
        }
    }
}

/// Generates the builder methods both sliders share, forwarding to `common`.
macro_rules! common_builders {
    () => {
        /// Sets the smallest and largest value. Default `0.0` to `1.0`.
        pub fn range(mut self, min: f32, max: f32) -> Self {
            self.common.min = min;
            self.common.max = max;
            self
        }

        /// Sets the smallest change. `0.0` (the default) is continuous.
        pub fn step(mut self, step: f32) -> Self {
            self.common.step = step;
            self
        }

        /// Sets the change for Page Up and Page Down. Default: ten steps.
        pub fn page_step(mut self, page: f32) -> Self {
            self.common.page = Some(page);
            self
        }

        /// Sets the accessible name. A `&'static str` is an i18n key.
        pub fn label(mut self, label: impl Into<Msg>) -> Self {
            self.common.label = Some(label.into());
            self
        }

        /// Sets whether the slider is disabled.
        pub fn disabled(mut self, disabled: bool) -> Self {
            self.common.disabled = disabled;
            self
        }

        /// Shows the value above a handle while it is dragged or focused.
        pub fn bubble(mut self, bubble: bool) -> Self {
            self.common.bubble = bubble;
            self
        }

        /// Sets how a value is written in the bubble and read by screen readers.
        pub fn value_text(mut self, text: impl Fn(f32) -> Msg + 'static) -> Self {
            self.common.text = Some(Rc::new(text));
            self
        }
    };
}

/// A controlled slider for one value.
///
/// Changes are reported through `on_change`; the application stores the value.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    value: f32,
    common: Common,
    on_change: Option<OnValue>,
}

impl Slider {
    /// Creates a slider with a stable id and a controlled value.
    pub fn new(id: impl Into<ElementId>, value: f32) -> Self {
        Self {
            id: id.into(),
            value,
            common: Common::new(),
            on_change: None,
        }
    }

    common_builders!();

    /// Reports the next value, already snapped to the step and the range.
    pub fn on_change(mut self, handler: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let name = self.common.name(&self.id);
        let on_change = self.on_change.map(|f| {
            Rc::new(move |_: usize, v, w: &mut Window, cx: &mut App| f(v, w, cx)) as OnChange
        });
        self.common
            .lane(self.id, vec![self.value], vec![name], on_change)
            .render(window, cx)
    }
}

/// A controlled slider with a low and a high handle. The handles never cross.
#[derive(IntoElement)]
pub struct RangeSlider {
    id: ElementId,
    low: f32,
    high: f32,
    common: Common,
    on_change: Option<OnRange>,
}

impl RangeSlider {
    /// Creates a range slider with a stable id and a controlled `low` and `high`.
    pub fn new(id: impl Into<ElementId>, low: f32, high: f32) -> Self {
        Self {
            id: id.into(),
            low,
            high: high.max(low),
            common: Common::new(),
            on_change: None,
        }
    }

    common_builders!();

    /// Reports the next `(low, high)` pair, with `low <= high`.
    pub fn on_change(
        mut self,
        handler: impl Fn(f32, f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for RangeSlider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = self.common.name(&self.id);
        let names = vec![
            Msg::key("greece-range-slider-low").arg("label", base.resolve().to_string()),
            Msg::key("greece-range-slider-high").arg("label", base.resolve().to_string()),
        ];
        let (low, high) = (self.low, self.high);
        let on_change = self.on_change.map(|f| {
            Rc::new(move |index: usize, v: f32, w: &mut Window, cx: &mut App| {
                let (l, h) = if index == 0 { (v, high) } else { (low, v) };
                f(l, h, w, cx)
            }) as OnChange
        });
        self.common
            .lane(self.id, vec![low, high], names, on_change)
            .render(window, cx)
    }
}
