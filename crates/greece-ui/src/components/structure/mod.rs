//! Cards, panels, tabs and page structure.

mod card;
mod container;
mod info_card;
mod layout_spring;
mod nav_bar;
mod nav_group;
mod option_card;
mod page_dots;
mod panel;
mod separator;
mod tabs;

use gpui::{ElementId, SharedString};

/// An id for a part of a component, derived from the component's own id.
pub(super) fn child_id(id: &ElementId, part: impl Into<SharedString>) -> ElementId {
    ElementId::NamedChild(std::sync::Arc::new(id.clone()), part.into())
}

pub use card::Card;
pub use container::Container;
pub use info_card::{Fact, InfoCard};
pub use nav_bar::{NavBar, NavBarGroup, NavBarItem, nav_bar};
pub use option_card::{OptionCard, OptionCardGroup};
pub use page_dots::PageDots;
pub use panel::{PanelSide, SidePanel};
pub use separator::{Separator, separator};
pub use tabs::{Tab, TabBar, TabKey, TabStyle, Tabs};
