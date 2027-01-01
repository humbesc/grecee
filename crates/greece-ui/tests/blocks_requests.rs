//! Tests of the small block requests: Row cells/untinted, `TextDir::locale`.

use gpui::prelude::*;
use gpui::{Context, Render, Role, TestAppContext, Window, div, px};
use greece_ui::blocks::prelude::*;
use greece_ui::{Msg, a11y_tree};

#[derive(IntoElement, greece_ui::Block)]
#[block(level = Row)]
struct RowProbe {
    base: RowData,
}

impl RenderOnce for RowProbe {
    fn render(mut self, window: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        self.base.root(window, cx)
    }
}

struct Host(Box<dyn Fn() -> gpui::AnyElement>);

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size(px(200.0)).child((self.0)())
    }
}

#[test]
fn untinted_cells_row_keeps_its_name() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| {
        Host(Box::new(|| {
            RowProbe {
                base: RowData::new(ControlData::new("r", Role::Row), "Name"),
            }
            .untinted()
            .cells([div().child("a").into_any_element(), div().child("b").into_any_element()])
            .into_any_element()
        }))
    });
    let tree = a11y_tree(window, &mut cx);
    assert!(
        tree.find_by_role_and_label(Role::Row, "Name").is_some(),
        "missing row in:\n{}",
        tree.summary()
    );
    let _ = Msg::literal("");
}

#[test]
fn locale_direction_defaults_to_ltr() {
    assert_eq!(greece_ui::blocks::TextDir::locale(), greece_ui::blocks::TextDir::Ltr);
}
