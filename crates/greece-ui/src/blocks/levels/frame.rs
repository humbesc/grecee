//! Level `frame`: layer, shape, size and spacing (design 2.3).

use gpui::{App, Styled};

use crate::blocks::visual::{Layer, Radius, Shape, Size};
use crate::theme::Theme;

/// A step of the spacing scale. Maps to `metrics.spacing_1..4`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spacing {
    S1,
    S2,
    S3,
    S4,
}

impl Spacing {
    fn step(self) -> u8 {
        match self {
            Spacing::S1 => 1,
            Spacing::S2 => 2,
            Spacing::S3 => 3,
            Spacing::S4 => 4,
        }
    }
}

/// Data every Frame carries.
///
/// shortcut: no `transitions` field yet, the `Transitions` type lands with the
/// animator in phase 2 (T3). Add it there; the builders `transition` and
/// `still` come with it.
#[derive(Clone, Debug, Default)]
pub struct FrameData {
    /// Which surface recipe.
    pub layer: Layer,
    /// Radius and border width.
    pub shape: Shape,
    /// Control size.
    pub size: Size,
    /// Padding. `None` keeps the level's default.
    pub pad: Option<Spacing>,
    /// Gap between children. `None` keeps the level's default.
    pub gap: Option<Spacing>,
}

impl AsMut<FrameData> for FrameData {
    fn as_mut(&mut self) -> &mut FrameData {
        self
    }
}

impl FrameData {
    /// The one place that turns layer, shape, padding and gap into style.
    pub fn paint<E: Styled>(&self, el: E, theme: &Theme, cx: &App) -> E {
        let mut el = self.shape.apply(self.layer.paint(el, cx), theme);
        let metrics = &theme.metrics;
        if let Some(pad) = self.pad {
            el = el.p(metrics.spacing_px(pad.step()));
        }
        if let Some(gap) = self.gap {
            el = el.gap(metrics.spacing_px(gap.step()));
        }
        el
    }
}

/// Builders of the frame level. Implemented by `#[derive(Block)]`.
pub trait Frame: Sized {
    /// Accessor to the frame data.
    fn frame_mut(&mut self) -> &mut FrameData;

    /// Sets the surface layer.
    fn layer(mut self, layer: Layer) -> Self {
        self.frame_mut().layer = layer;
        self
    }

    /// Sets radius and border.
    fn shape(mut self, shape: Shape) -> Self {
        self.frame_mut().shape = shape;
        self
    }

    /// Sets the radius, keeping the border.
    fn radius(mut self, radius: Radius) -> Self {
        self.frame_mut().shape.radius = radius;
        self
    }

    /// Sets the size.
    fn size(mut self, size: Size) -> Self {
        self.frame_mut().size = size;
        self
    }

    /// Sets the padding.
    fn pad(mut self, pad: Spacing) -> Self {
        self.frame_mut().pad = Some(pad);
        self
    }

    /// Sets the gap between children. Named `spacing` because `Styled::gap` exists.
    fn spacing(mut self, gap: Spacing) -> Self {
        self.frame_mut().gap = Some(gap);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Probe(FrameData);
    impl Frame for Probe {
        fn frame_mut(&mut self) -> &mut FrameData {
            &mut self.0
        }
    }

    #[test]
    fn builders_write_frame_data() {
        let probe = Probe(FrameData::default())
            .size(Size::Lg)
            .pad(Spacing::S2)
            .spacing(Spacing::S4);
        assert_eq!(probe.0.size, Size::Lg);
        assert_eq!(probe.0.pad, Some(Spacing::S2));
        assert_eq!(probe.0.gap, Some(Spacing::S4));
    }

    #[test]
    fn spacing_steps_map_to_metrics() {
        let metrics = Theme::light().metrics;
        assert_eq!(metrics.spacing(Spacing::S3.step()), metrics.spacing_3);
    }
}
