//! Behavior and size resolution for [`Sides`].

use crate::room::AppWidth;
use crate::shell::kit::capability::Measured;
use crate::shell::kit::frame::Frame;
use crate::shell::{Panel, Region, RegionBehavior, RegionGeometry};
use gpui::{Edges, Pixels, px};

use super::Sides;
use crate::shell::kit::modules::resize::{AvailableSize, Resize, SIDE_REGION_MIN_SIZE};

/// Region geometry of the side panels and the space the two sides claim.
pub struct SideGeometry {
    /// One entry per effective region (the nav's Left entry is added by the host).
    pub regions: Vec<RegionGeometry>,
    /// Inline size claimed on the left.
    pub left: f32,
    /// Inline size claimed on the right.
    pub right: f32,
}

impl Sides {
    /// Adaptive behavior of a Left or Right panel at `frame.app_width`.
    pub fn adaptive_behavior(&self, region: Region, frame: &Frame) -> RegionBehavior {
        if self.hidden_by_drag.contains(&region) {
            return RegionBehavior::Hidden;
        }
        let Some(panel) = self.regions.get(&region) else {
            return RegionBehavior::Hidden;
        };
        match frame.app_width.classic() {
            AppWidth::Narrow => RegionBehavior::Hidden,
            AppWidth::Regular => {
                let current = frame
                    .resizer()
                    .resized_inline_size(region)
                    .unwrap_or_else(|| panel.desired_inline_size());
                if current < SIDE_REGION_MIN_SIZE {
                    RegionBehavior::Hidden
                } else if current > px(200.0) {
                    RegionBehavior::Collapsed(px(200.0))
                } else {
                    RegionBehavior::Visible
                }
            }
            _ => RegionBehavior::Visible,
        }
    }

    /// Behavior of `region` at `frame.app_width` and `frame.room`.
    pub fn behavior_of(&self, region: Region, frame: &Frame) -> RegionBehavior {
        if self.is_adaptive(region) {
            self.adaptive_behavior(region, frame)
        } else {
            self.behaviors.get(region, frame.room)
        }
    }

    /// The inline size of `region` including any user resize and the limits.
    pub fn resolved_inline_size(&self, region: Region, panel: &Panel, frame: &Frame) -> Pixels {
        frame
            .resizer()
            .resolved_inline_size(region, panel.desired_inline_size())
    }

    fn behavior_inline_size(&self, region: Region, panel: &Panel, frame: &Frame) -> Pixels {
        match self.behavior_of(region, frame) {
            RegionBehavior::Visible => frame
                .resizer()
                .resolved_inline_size(region, panel.desired_inline_size()),
            RegionBehavior::Collapsed(width) => width.max(px(0.0)),
            RegionBehavior::Overlay | RegionBehavior::Hidden => px(0.0),
        }
    }

    /// The inline size `region` takes now, scaled by its open spring.
    pub fn inline_size(&self, region: Region, frame: &Frame) -> Pixels {
        let Some(panel) = self.regions.get(&region) else {
            return px(0.0);
        };
        px(self.behavior_inline_size(region, panel, frame).as_f32() * self.open_factor(region))
    }

    /// The extent of `region` drawn as an overlay, scaled by its open spring.
    pub fn overlay_size(&self, region: Region, frame: &Frame) -> Pixels {
        let Some(panel) = self.regions.get(&region) else {
            return px(0.0);
        };
        let extent = match self.behavior_of(region, frame) {
            RegionBehavior::Overlay => self.resolved_inline_size(region, panel, frame),
            RegionBehavior::Visible if region == Region::Floating => {
                self.resolved_inline_size(region, panel, frame)
            }
            _ => px(0.0),
        };
        px(extent.as_f32() * self.open_factor(region))
    }

    /// True when `region` should show a drag handle.
    ///
    /// Handles belong to effective, open edge regions that were declared
    /// resizable and whose behavior is Visible or Overlay. Hidden, Collapsed,
    /// Center and Floating regions never get a handle. While the nav owns the
    /// Left region, the handle follows the nav rules.
    pub fn handle_visible(&self, region: Region, frame: &Frame) -> bool {
        if region == Region::Left && frame.nav.active {
            return frame.nav.flexible && frame.resizer().is_resizable(region);
        }
        let Some(panel) = self.regions.get(&region) else {
            return false;
        };
        if !frame.resizer().is_resizable(region) || !panel.is_open() {
            return false;
        }
        matches!(
            self.behavior_of(region, frame),
            RegionBehavior::Visible | RegionBehavior::Overlay
        )
    }

    /// Geometry of each effective region, skipping Left while the nav owns it.
    pub fn geometry(&self, frame: &Frame) -> SideGeometry {
        let mut regions = Vec::new();
        let mut left = 0.0;
        let mut right = 0.0;
        for region in Region::ALL {
            if region == Region::Left && frame.nav.active {
                continue;
            }
            if !self.regions.contains_key(&region) {
                continue;
            }
            let inline_size = self.inline_size(region, frame);
            if region.is_horizontal() {
                if region.is_trailing() {
                    right = inline_size.as_f32();
                } else {
                    left = inline_size.as_f32();
                }
            }
            regions.push(RegionGeometry {
                region,
                behavior: self.behavior_of(region, frame),
                inline_size,
            });
        }
        SideGeometry {
            regions,
            left,
            right,
        }
    }

    /// Inline space the sides claim at their open target, ignoring springs.
    ///
    /// Used to settle the room: the in-flight spring would make the limit
    /// change during every frame of an open/close animation.
    pub fn target_inset(&self, frame: &Frame) -> f32 {
        let mut inset = 0.0;
        for region in [Region::Left, Region::Right] {
            if region == Region::Left && frame.nav.active {
                continue;
            }
            let Some(panel) = self.regions.get(&region) else {
                continue;
            };
            inset +=
                self.behavior_inline_size(region, panel, frame).as_f32() * Self::open_target(panel);
        }
        inset
    }

    /// The size contribution of `region` when computing dynamic limits.
    ///
    /// Deliberately uses the static resize limits and the open target, not the
    /// dynamic limit or the in-flight spring: an already clamped size would
    /// make two opposite regions feed back into each other.
    pub fn available_size(&self, region: Region, frame: &Frame) -> AvailableSize {
        if region == Region::Left && frame.nav.active {
            return frame.nav.available();
        }
        let Some(panel) = self.regions.get(&region) else {
            return AvailableSize::fixed(px(0.0));
        };
        if !panel.is_open() {
            return AvailableSize::fixed(px(0.0));
        }
        match self.behavior_of(region, frame) {
            RegionBehavior::Visible | RegionBehavior::Overlay => {
                let base = frame
                    .resizer()
                    .resolved_inline_size_without_available(region, panel.desired_inline_size());
                let min = frame.resizer().resize_config(region).min_inline_size;
                AvailableSize::flexible(base, min)
            }
            RegionBehavior::Collapsed(width) => AvailableSize::fixed(width.max(px(0.0))),
            RegionBehavior::Hidden => AvailableSize::fixed(px(0.0)),
        }
    }

    /// The dynamic available inline size of Left and Right.
    pub fn available_inline_sizes(&self, frame: &Frame) -> [(Region, Pixels); 2] {
        Resize::available_pair(
            frame.viewport.width,
            self.available_size(Region::Left, frame),
            self.available_size(Region::Right, frame),
        )
    }
}

impl Measured for Sides {
    fn insets(&self, frame: &Frame) -> Edges<Pixels> {
        let geometry = self.geometry(frame);
        Edges {
            top: px(0.0),
            right: px(geometry.right),
            bottom: px(0.0),
            left: px(geometry.left),
        }
    }
}
