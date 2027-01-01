//! An `IconButton` must lay its icon out with real size inside the button.

use std::borrow::Cow;
use std::sync::{Arc, Mutex};

use gpui::{
    AssetSource, Context, IntoElement, ParentElement, Render, Role, SharedString, Styled,
    TestAppContext, Window, div, px,
};
use greece_ui::{IconButton, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(200.0))
            .child(IconButton::new("ib", "icons/demo.svg", "Star"))
    }
}

#[test]
fn icon_button_icon_has_nonzero_bounds_inside_button() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);
    let icon = tree
        .find_by_role(Role::Image)
        .unwrap_or_else(|| panic!("icon node in:\n{}", tree.summary()));
    let button = tree.find_by_role(Role::Button).expect("button node");
    let (i, b) = (
        icon.bounds().expect("icon bounds"),
        button.bounds().expect("button bounds"),
    );
    assert!(
        i.x1 - i.x0 > 1.0 && i.y1 - i.y0 > 1.0,
        "icon is empty: {i:?}"
    );
    assert!(
        i.x0 >= b.x0 && i.x1 <= b.x1 && i.y0 >= b.y0 && i.y1 <= b.y1,
        "icon {i:?} clipped by {b:?}"
    );
}

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M2 2h12v12H2z"/></svg>"#;

/// Serves one svg and records every path the renderer asked for.
struct Recorder(Arc<Mutex<Vec<String>>>);

impl AssetSource for Recorder {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        self.0.lock().unwrap().push(path.to_owned());
        Ok(Some(Cow::Borrowed(SVG.as_bytes())))
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

#[test]
fn icon_button_svg_is_requested_from_the_asset_source() {
    let loads = Arc::new(Mutex::new(Vec::new()));
    let mut cx = TestAppContext::builder()
        .with_assets(Arc::new(Recorder(loads.clone())))
        .build();
    let window = cx.add_window(|_, _| Host);
    let _ = a11y_tree(window, &mut cx);
    assert!(
        loads.lock().unwrap().iter().any(|p| p == "icons/demo.svg"),
        "svg never painted, loads: {:?}",
        loads.lock().unwrap()
    );
}
