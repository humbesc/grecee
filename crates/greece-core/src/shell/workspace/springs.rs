//! Springs helpers for [`WorkspaceShell`].

use crate::motion::{MotionSettings, Sprung};

use super::super::{Panel, Region};
use super::WorkspaceShell;

impl WorkspaceShell {
    pub(super) fn open_target(panel: &Panel) -> f32 {
        if panel.is_open() { 1.0 } else { 0.0 }
    }

    pub(super) fn current_open_factor(&self, region: Region) -> f32 {
        let Some(panel) = self.regions.get(&region) else {
            return 0.0;
        };
        let target = Self::open_target(panel);
        self.springs
            .get(&region)
            .map(|state| state.value)
            .unwrap_or(target)
            .clamp(0.0, 1.0)
    }

    #[cfg(test)]
    pub(in crate::shell) fn advance_springs(&mut self, dt: f32) {
        self.advance_springs_with(dt, MotionSettings::default());
    }

    pub(super) fn advance_springs_with(&mut self, dt: f32, settings: MotionSettings) {
        let spring_config = self.spring;
        for region in Region::ALL {
            let Some(panel) = self.regions.get(&region) else {
                continue;
            };
            let target = Self::open_target(panel);

            if !self.springs.contains_key(&region) {
                self.springs.insert(
                    region,
                    Sprung::with_config(
                        target,
                        target,
                        spring_config.stiffness,
                        spring_config.damping,
                        0.01,
                    ),
                );
            }

            let spring = self
                .springs
                .get_mut(&region)
                .expect("panel spring was just inserted");
            spring.stiffness = spring_config.stiffness;
            spring.damping = spring_config.damping;
            spring.target = target;
            spring.follow_with(dt, settings.pace, settings.reduce_motion);
        }
    }

    pub(super) fn animation_pending(&self) -> bool {
        self.springs.iter().any(|(region, spring)| {
            let Some(panel) = self.regions.get(region) else {
                return false;
            };
            spring.target == Self::open_target(panel) && !spring.resting()
        })
    }
}
