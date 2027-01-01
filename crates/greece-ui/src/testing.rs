//! Headless accessibility-tree inspection for application tests.
//!
//! This module is enabled by default for development. Production builds that do
//! not want GPUI's test support can depend on `greece-ui` with
//! `default-features = false`.

use std::ops::{Deref, DerefMut};

use gpui::accesskit::{Node, NodeId, TreeUpdate};
use gpui::{
    AnyElement, AnyView, AnyWindowHandle, Entity, IntoElement, Render, Role, TestAppContext,
    VisualTestContext, Window, WindowHandle,
};

/// An owned, inspectable accessibility tree.
///
/// The wrapper dereferences to AccessKit's [`TreeUpdate`], so callers can use
/// the standard `nodes`, `tree`, `tree_id`, and `focus` fields directly.
#[derive(Clone, Debug, PartialEq)]
pub struct A11yTree {
    /// The raw AccessKit update captured after rendering.
    pub update: TreeUpdate,
}

impl A11yTree {
    /// Wraps a raw AccessKit tree update.
    pub fn new(update: TreeUpdate) -> Self {
        Self { update }
    }

    /// Returns all nodes as `(id, node)` pairs.
    pub fn nodes(&self) -> impl Iterator<Item = (NodeId, &Node)> {
        self.update.nodes.iter().map(|(id, node)| (*id, node))
    }

    /// Looks up a node by its AccessKit id.
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.update
            .nodes
            .iter()
            .find_map(|(candidate, node)| (*candidate == id).then_some(node))
    }

    /// Finds the first node with `role`.
    pub fn find_by_role(&self, role: Role) -> Option<&Node> {
        self.update
            .nodes
            .iter()
            .find_map(|(_, node)| (node.role() == role).then_some(node))
    }

    /// Finds the first node with an exact accessible label.
    pub fn find_by_label(&self, label: &str) -> Option<&Node> {
        self.update
            .nodes
            .iter()
            .find_map(|(_, node)| (node.label() == Some(label)).then_some(node))
    }

    /// Finds the first node with both `role` and an exact accessible label.
    pub fn find_by_role_and_label(&self, role: Role, label: &str) -> Option<&Node> {
        self.update.nodes.iter().find_map(|(_, node)| {
            (node.role() == role && node.label() == Some(label)).then_some(node)
        })
    }

    /// Finds a node by its externally visible author id.
    pub fn find_by_author_id(&self, author_id: &str) -> Option<&Node> {
        self.update
            .nodes
            .iter()
            .find_map(|(_, node)| (node.author_id() == Some(author_id)).then_some(node))
    }

    /// Returns whether a node with `role` and `label` exists.
    pub fn contains_role_and_label(&self, role: Role, label: &str) -> bool {
        self.find_by_role_and_label(role, label).is_some()
    }

    /// Returns the focused node, if it is present in this update.
    pub fn focused_node(&self) -> Option<&Node> {
        self.node(self.update.focus)
    }

    /// Returns the raw AccessKit update.
    pub fn into_inner(self) -> TreeUpdate {
        self.update
    }

    /// Formats the tree as one line per node for assertion messages.
    pub fn summary(&self) -> String {
        self.update
            .nodes
            .iter()
            .map(|(id, node)| {
                format!(
                    "{id:?}: {:?} label={:?} author_id={:?} position={:?} size={:?}",
                    node.role(),
                    node.label(),
                    node.author_id(),
                    node.position_in_set(),
                    node.size_of_set()
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl Deref for A11yTree {
    type Target = TreeUpdate;

    fn deref(&self) -> &Self::Target {
        &self.update
    }
}

impl DerefMut for A11yTree {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.update
    }
}

impl From<TreeUpdate> for A11yTree {
    fn from(update: TreeUpdate) -> Self {
        Self::new(update)
    }
}

/// Checks the generic accessibility rules of section 14.7 of the design plan.
///
/// Returns one message per problem, empty when the tree is clean:
/// - every focusable or clickable node has a non-empty label,
/// - author ids are unique,
/// - no two siblings share a position in a set.
pub fn a11y_lint(tree: &A11yTree) -> Vec<String> {
    use gpui::accesskit::Action;
    use std::collections::HashSet;

    let mut problems = Vec::new();
    let mut seen_ids = HashSet::new();
    for (id, node) in tree.nodes() {
        let interactive =
            node.supports_action(Action::Focus) || node.supports_action(Action::Click);
        if interactive && node.label().is_none_or(|label| label.trim().is_empty()) {
            problems.push(format!(
                "{id:?} ({:?}) is interactive but has no label",
                node.role()
            ));
        }
        if let Some(author_id) = node.author_id()
            && !seen_ids.insert(author_id.to_string())
        {
            problems.push(format!("duplicate author id {author_id:?}"));
        }
        let mut positions = HashSet::new();
        for child in node.children() {
            let position = tree.node(*child).and_then(Node::position_in_set);
            if let Some(position) = position
                && !positions.insert(position)
            {
                problems.push(format!("{id:?} has two children at position {position}"));
            }
        }
    }
    problems
}

/// A value that can be rendered as the root of a headless accessibility test.
///
/// Implemented for entities, type-erased views, and existing test window
/// handles. Entities that already are a window's root reuse that window.
pub trait A11yTreeSource {
    /// Opens or locates the window that should be rendered.
    fn open_for_a11y(self, cx: &mut TestAppContext) -> AnyWindowHandle;
}

struct EntityHost<V> {
    view: Entity<V>,
}

impl<V: Render> Render for EntityHost<V> {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        self.view.clone()
    }
}

struct AnyViewHost {
    view: AnyView,
}

impl Render for AnyViewHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        self.view.clone()
    }
}

fn existing_root_window<V: Render>(
    view: &Entity<V>,
    cx: &mut TestAppContext,
) -> Option<AnyWindowHandle> {
    let view_id = view.entity_id();
    cx.windows().into_iter().find(|window| {
        window
            .downcast::<V>()
            .and_then(|handle| handle.entity(cx).ok())
            .is_some_and(|root| root.entity_id() == view_id)
    })
}

impl<V: Render> A11yTreeSource for Entity<V> {
    fn open_for_a11y(self, cx: &mut TestAppContext) -> AnyWindowHandle {
        if let Some(window) = existing_root_window(&self, cx) {
            return window;
        }
        cx.add_window(|_, _| EntityHost { view: self }).into()
    }
}

impl<V: Render> A11yTreeSource for &Entity<V> {
    fn open_for_a11y(self, cx: &mut TestAppContext) -> AnyWindowHandle {
        self.clone().open_for_a11y(cx)
    }
}

impl A11yTreeSource for AnyView {
    fn open_for_a11y(self, cx: &mut TestAppContext) -> AnyWindowHandle {
        cx.add_window(|_, _| AnyViewHost { view: self }).into()
    }
}

impl A11yTreeSource for &AnyView {
    fn open_for_a11y(self, cx: &mut TestAppContext) -> AnyWindowHandle {
        self.clone().open_for_a11y(cx)
    }
}

impl<V: Render> A11yTreeSource for WindowHandle<V> {
    fn open_for_a11y(self, _cx: &mut TestAppContext) -> AnyWindowHandle {
        self.into()
    }
}

impl A11yTreeSource for AnyWindowHandle {
    fn open_for_a11y(self, _cx: &mut TestAppContext) -> AnyWindowHandle {
        self
    }
}

/// Renders `view` headlessly and returns its accessibility tree.
///
/// `view` can be an `Entity<V>`, `&Entity<V>`, `AnyView`, or an existing test
/// window handle. The helper enables GPUI's simulated accessibility client,
/// draws one frame, and clones the resulting AccessKit tree.
pub fn a11y_tree(view: impl A11yTreeSource, cx: &mut TestAppContext) -> A11yTree {
    let window = view.open_for_a11y(cx);
    let mut cx = VisualTestContext::from_window(window, cx);
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    let update = cx.update(|window, _| {
        window
            .last_a11y_tree_update()
            .cloned()
            .expect("accessibility tree should exist after a headless draw")
    });
    A11yTree::new(update)
}

/// Alias for [`a11y_tree`] with the view name spelled out.
pub fn accessibility_tree(view: impl A11yTreeSource, cx: &mut TestAppContext) -> A11yTree {
    a11y_tree(view, cx)
}

/// Renders a one-off element in a host view and returns its accessibility tree.
pub fn a11y_tree_for_element(element: impl IntoElement, cx: &mut TestAppContext) -> A11yTree {
    let content = element.into_any_element();
    let (view, _) = cx.add_window_view(move |_, _| ElementHost {
        content: Some(content),
    });
    a11y_tree(view, cx)
}

struct ElementHost {
    content: Option<AnyElement>,
}

impl Render for ElementHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        self.content
            .take()
            .unwrap_or_else(|| gpui::Empty.into_any_element())
    }
}

#[cfg(test)]
mod lint_tests {
    use super::*;
    use gpui::accesskit::{Action, NodeId, TreeId, TreeInfo};

    fn tree(nodes: Vec<(NodeId, Node)>) -> A11yTree {
        A11yTree::new(TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(NodeId(1))),
            tree_id: TreeId::ROOT,
            focus: NodeId(1),
        })
    }

    #[test]
    fn lint_accepts_labeled_controls_and_flags_unlabeled_ones() {
        let mut button = Node::new(Role::Button);
        button.add_action(Action::Click);
        button.set_label("Save");
        assert!(a11y_lint(&tree(vec![(NodeId(1), button)])).is_empty());

        let mut bare = Node::new(Role::Button);
        bare.add_action(Action::Click);
        let problems = a11y_lint(&tree(vec![(NodeId(1), bare)]));
        assert_eq!(problems.len(), 1, "{problems:?}");
    }

    #[test]
    fn lint_flags_duplicate_ids_and_sibling_positions() {
        let mut a = Node::new(Role::ListItem);
        a.set_author_id("same");
        a.set_position_in_set(1);
        let mut b = Node::new(Role::ListItem);
        b.set_author_id("same");
        b.set_position_in_set(1);
        let mut root = Node::new(Role::List);
        root.set_children(vec![NodeId(2), NodeId(3)]);
        let problems = a11y_lint(&tree(vec![
            (NodeId(1), root),
            (NodeId(2), a),
            (NodeId(3), b),
        ]));
        assert_eq!(problems.len(), 2, "{problems:?}");
    }
}
