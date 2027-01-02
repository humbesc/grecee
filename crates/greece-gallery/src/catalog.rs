//! The catalogue: every planned component, its status and its demo.
//!
//! Frozen after Step 0. Each demo file exports `entries()`; this file only
//! concatenates them, so no shared file is edited when a component lands.

#![allow(dead_code)]

use greece::Msg;
use greece::gpui::{AnyElement, App, IntoElement, Window};

use crate::demos;
use crate::frame::placeholder;

/// Demo groups, one route and one demo file each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// Layers demos.
    Layers,
    /// Layout demos.
    Layout,
    /// Motion demos.
    Motion,
    /// Scroll demos.
    Scroll,
    /// Lists demos.
    Lists,
    /// Buttons demos.
    Buttons,
    /// Toggles demos.
    Toggles,
    /// TextEntry demos.
    TextEntry,
    /// Slider demos.
    Slider,
    /// Overlays demos.
    Overlays,
    /// Modal demos.
    Modal,
    /// Selects demos.
    Selects,
    /// Feedback demos.
    Feedback,
    /// Structure demos.
    Structure,
    /// Text demos.
    Text,
    /// Data demos.
    Data,
    /// Interaction demos.
    Interaction,
    /// Formatting demos.
    Formatting,
    /// WindowControls demos.
    WindowControls,
    /// Settings demos.
    Settings,
    /// Shells demos.
    Shells,
}

impl Group {
    /// Every group in display order.
    pub const ALL: [Group; 21] = [
        Group::Layers,
        Group::Layout,
        Group::Motion,
        Group::Scroll,
        Group::Lists,
        Group::Buttons,
        Group::Toggles,
        Group::TextEntry,
        Group::Slider,
        Group::Overlays,
        Group::Modal,
        Group::Selects,
        Group::Feedback,
        Group::Structure,
        Group::Text,
        Group::Data,
        Group::Interaction,
        Group::Formatting,
        Group::WindowControls,
        Group::Settings,
        Group::Shells,
    ];

    /// Kebab-case slug used in message keys, for example `text-entry`.
    pub fn slug(self) -> &'static str {
        match self {
            Group::Layers => "layers",
            Group::Layout => "layout",
            Group::Motion => "motion",
            Group::Scroll => "scroll",
            Group::Lists => "lists",
            Group::Buttons => "buttons",
            Group::Toggles => "toggles",
            Group::TextEntry => "text-entry",
            Group::Slider => "slider",
            Group::Overlays => "overlays",
            Group::Modal => "modal",
            Group::Selects => "selects",
            Group::Feedback => "feedback",
            Group::Structure => "structure",
            Group::Text => "text",
            Group::Data => "data",
            Group::Interaction => "interaction",
            Group::Formatting => "formatting",
            Group::WindowControls => "window-controls",
            Group::Settings => "settings",
            Group::Shells => "shells",
        }
    }

    /// The localized group title.
    pub fn title(self) -> Msg {
        Msg::key(format!("gallery-group-{}", self.slug()))
    }

    /// The localized group description.
    pub fn description(self) -> Msg {
        Msg::key(format!("gallery-group-{}-description", self.slug()))
    }
}

/// How far a component has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Not started. The demo is a placeholder.
    Planned,
    /// Being built by its owner.
    InProgress,
    /// Finished, with a full demo.
    Done,
}

impl Status {
    /// The message key of the status label.
    pub fn key(self) -> &'static str {
        match self {
            Status::Planned => "gallery-status-planned",
            Status::InProgress => "gallery-status-in-progress",
            Status::Done => "gallery-status-done",
        }
    }
}

/// Draws one demo.
pub type DemoFn = fn(&mut Window, &mut App) -> AnyElement;

/// One component in the catalogue.
pub struct Entry {
    /// Component name, for example `ScrollArea`. Not translated.
    pub name: &'static str,
    /// The group it belongs to.
    pub group: Group,
    /// Progress of the component.
    pub status: Status,
    /// Owning agent from section 11.3 of the plan. 0 is the shell kit stream.
    pub agent: u8,
    /// Draws the demo.
    pub demo: DemoFn,
}

impl Entry {
    /// A planned component with the placeholder demo.
    pub fn planned(name: &'static str, group: Group, agent: u8) -> Self {
        Self {
            name,
            group,
            status: Status::Planned,
            agent,
            demo: |_window, _cx| placeholder().into_any_element(),
        }
    }
}

/// Every entry of every group, in display order.
pub fn all() -> Vec<Entry> {
    let mut entries = Vec::new();
    entries.extend(demos::layers::entries());
    entries.extend(demos::layout::entries());
    entries.extend(demos::motion::entries());
    entries.extend(demos::blocks::entries());
    entries.extend(demos::scroll::entries());
    entries.extend(demos::lists::entries());
    entries.extend(demos::buttons::entries());
    entries.extend(demos::toggles::entries());
    entries.extend(demos::text_entry::entries());
    entries.extend(demos::slider::entries());
    entries.extend(demos::overlays::entries());
    entries.extend(demos::modal::entries());
    entries.extend(demos::selects::entries());
    entries.extend(demos::feedback::entries());
    entries.extend(demos::structure::entries());
    entries.extend(demos::text::entries());
    entries.extend(demos::data::entries());
    entries.extend(demos::interaction::entries());
    entries.extend(demos::formatting::entries());
    entries.extend(demos::window_controls::entries());
    entries.extend(demos::settings::entries());
    entries.extend(demos::shells::entries());
    entries
}

/// Entries of one group.
pub fn of_group(group: Group) -> Vec<Entry> {
    all()
        .into_iter()
        .filter(|entry| entry.group == group)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_are_unique_and_every_group_has_entries() {
        let entries = all();
        let names: HashSet<_> = entries.iter().map(|entry| entry.name).collect();
        assert_eq!(names.len(), entries.len(), "duplicate catalogue names");
        for group in Group::ALL {
            assert!(
                entries.iter().any(|entry| entry.group == group),
                "{group:?}"
            );
        }
    }
}
