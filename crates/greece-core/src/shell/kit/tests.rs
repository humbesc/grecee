//! Kit-level tests: host render, module geometry, size budgets.

use super::modules::{Content, Sides};
use super::{ShellHost, SpecLayout, centered, fullscreen, sidebar, split, workspace};
use crate::layout::LayoutContext;
use crate::shell::{Panel, Region};
use gpui::{
    AppContext, Context, Entity, IntoElement, Render, Size, Styled, TestAppContext,
    VisualTestContext, Window, div, px,
};

struct Probe;

impl Render for Probe {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

fn open(
    viewport: Size<gpui::Pixels>,
    shell: ShellHost<SpecLayout>,
    cx: &mut TestAppContext,
) -> (Entity<ShellHost<SpecLayout>>, VisualTestContext) {
    let shell = cx.update(|cx| shell.content(cx.new(|_| Probe)));
    let window = cx.open_window(viewport, |_, _| shell);
    let entity = window.entity(cx).expect("shell root entity");
    (entity, VisualTestContext::from_window(window.into(), cx))
}

fn layout(cx: &mut VisualTestContext) -> LayoutContext {
    cx.update(|_, cx| cx.global::<LayoutContext>().clone())
}

#[gpui::test]
fn every_preset_renders_and_publishes_a_layout(cx: &mut TestAppContext) {
    for spec in [
        fullscreen(),
        centered(px(300.0)),
        sidebar(),
        split(),
        workspace(),
    ] {
        let (_, mut visual) = open(Size::new(px(900.0), px(600.0)), spec.build(), cx);
        visual.run_until_parked_with_frame();
        assert_eq!(layout(&mut visual).content_width, px(900.0));
    }
}

#[gpui::test]
fn a_left_panel_narrows_the_content_area(cx: &mut TestAppContext) {
    let shell = cx.update(|cx| {
        split().build().region(
            Region::Left,
            Panel::new(cx.new(|_| Probe)).inline_size(px(240.0)),
        )
    });
    let (_, mut visual) = open(Size::new(px(1400.0), px(800.0)), shell, cx);
    visual.run_until_parked_with_frame();
    assert_eq!(layout(&mut visual).safe_insets.left, px(240.0));
}

#[gpui::test]
fn geometry_of_a_shell_without_sides_is_the_whole_window(cx: &mut TestAppContext) {
    let (shell, visual) = open(
        Size::new(px(500.0), px(400.0)),
        centered(px(200.0)).build(),
        cx,
    );
    let geometry = visual.read(|cx| shell.read(cx).geometry(Size::new(px(500.0), px(400.0))));
    assert_eq!(geometry.content_width, px(500.0));
    assert!(geometry.regions.is_empty());
}

#[test]
fn sides_module_builds_without_a_window() {
    let sides = Sides::adaptive().scroll(false);
    assert!(!sides.has_panel(Region::Left));
    let _ = Content::new().scroll(true);
}

fn lines(path: &std::path::Path) -> usize {
    std::fs::read_to_string(path).map_or(0, |text| text.lines().count())
}

fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("kit directory") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn kit_files_stay_within_the_size_budget() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shell/kit");
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    for file in files {
        let text = std::fs::read_to_string(&file).expect("kit source");
        // Tests are measured apart from the code they test.
        let code = text.split("#[cfg(test)]").next().unwrap_or("");
        assert!(
            code.lines().count() <= 500,
            "{} is over 500 lines",
            file.display()
        );
    }
    for preset in ["fullscreen", "centered", "sidebar", "split"] {
        let file = root.join(format!("presets/{preset}.rs"));
        assert!(lines(&file) <= 40, "{preset} preset is over 40 lines");
    }
    assert!(lines(&root.join("presets/workspace.rs")) <= 60);
}
