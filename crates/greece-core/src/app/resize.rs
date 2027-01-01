use gpui::{
    CursorStyle, Decorations, InteractiveElement, IntoElement, MouseButton, Pixels, ResizeEdge,
    SharedString, Styled, div, px,
};

const RESIZE_EDGE_SIZE: Pixels = px(6.0);
const RESIZE_CORNER_SIZE: Pixels = px(12.0);

const CLIENT_RESIZE_EDGES: [ResizeEdge; 8] = [
    ResizeEdge::Top,
    ResizeEdge::TopRight,
    ResizeEdge::Right,
    ResizeEdge::BottomRight,
    ResizeEdge::Bottom,
    ResizeEdge::BottomLeft,
    ResizeEdge::Left,
    ResizeEdge::TopLeft,
];
/// Gap kept between the window buttons and the window edge so the edge
/// handles (and the outer L of the corner handles) stay reachable.
///
/// Returns `(top, right)`; an edge that is tiled or server-decorated has no
/// handle and needs no gap.
pub(super) fn window_controls_inset(decorations: Decorations) -> (Pixels, Pixels) {
    let top = if resize_edge_enabled(decorations, ResizeEdge::Top) {
        RESIZE_EDGE_SIZE
    } else {
        px(0.0)
    };
    let right = if resize_edge_enabled(decorations, ResizeEdge::Right) {
        RESIZE_EDGE_SIZE
    } else {
        px(0.0)
    };
    (top, right)
}

pub(super) fn client_resize_edges(decorations: Decorations) -> impl Iterator<Item = ResizeEdge> {
    CLIENT_RESIZE_EDGES
        .into_iter()
        .filter(move |edge| resize_edge_enabled(decorations, *edge))
}
fn resize_edge_enabled(decorations: Decorations, edge: ResizeEdge) -> bool {
    let Decorations::Client { tiling } = decorations else {
        return false;
    };

    match edge {
        ResizeEdge::Top => !tiling.top,
        ResizeEdge::TopRight => !tiling.top && !tiling.right,
        ResizeEdge::Right => !tiling.right,
        ResizeEdge::BottomRight => !tiling.bottom && !tiling.right,
        ResizeEdge::Bottom => !tiling.bottom,
        ResizeEdge::BottomLeft => !tiling.bottom && !tiling.left,
        ResizeEdge::Left => !tiling.left,
        ResizeEdge::TopLeft => !tiling.top && !tiling.left,
    }
}

fn resize_cursor(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

fn resize_edge_name(edge: ResizeEdge) -> &'static str {
    match edge {
        ResizeEdge::Top => "top",
        ResizeEdge::TopRight => "top-right",
        ResizeEdge::Right => "right",
        ResizeEdge::BottomRight => "bottom-right",
        ResizeEdge::Bottom => "bottom",
        ResizeEdge::BottomLeft => "bottom-left",
        ResizeEdge::Left => "left",
        ResizeEdge::TopLeft => "top-left",
    }
}

fn resize_corner_inset(decorations: Decorations, corner: ResizeEdge) -> Pixels {
    if resize_edge_enabled(decorations, corner) {
        RESIZE_CORNER_SIZE
    } else {
        px(0.0)
    }
}
pub(super) fn client_resize_hit_area(
    edge: ResizeEdge,
    decorations: Decorations,
) -> impl IntoElement {
    let top_left = resize_corner_inset(decorations, ResizeEdge::TopLeft);
    let top_right = resize_corner_inset(decorations, ResizeEdge::TopRight);
    let bottom_left = resize_corner_inset(decorations, ResizeEdge::BottomLeft);
    let bottom_right = resize_corner_inset(decorations, ResizeEdge::BottomRight);
    let name = resize_edge_name(edge);

    let mut area = div()
        .id(SharedString::from(format!("greece-resize-{name}")))
        .debug_selector(|| format!("greece-resize-{name}"))
        .absolute()
        .cursor(resize_cursor(edge))
        .occlude()
        .on_mouse_move(|_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            window.start_window_resize(edge);
        });

    match edge {
        ResizeEdge::TopLeft => {
            area = area.top_0().left_0().size(RESIZE_CORNER_SIZE);
        }
        ResizeEdge::Top => {
            area = area
                .top_0()
                .left(top_left)
                .right(top_right)
                .h(RESIZE_EDGE_SIZE);
        }
        ResizeEdge::TopRight => {
            area = area.top_0().right_0().size(RESIZE_CORNER_SIZE);
        }
        ResizeEdge::Right => {
            area = area
                .right_0()
                .top(top_right)
                .bottom(bottom_right)
                .w(RESIZE_EDGE_SIZE);
        }
        ResizeEdge::BottomRight => {
            area = area.bottom_0().right_0().size(RESIZE_CORNER_SIZE);
        }
        ResizeEdge::Bottom => {
            area = area
                .bottom_0()
                .left(bottom_left)
                .right(bottom_right)
                .h(RESIZE_EDGE_SIZE);
        }
        ResizeEdge::BottomLeft => {
            area = area.bottom_0().left_0().size(RESIZE_CORNER_SIZE);
        }
        ResizeEdge::Left => {
            area = area
                .left_0()
                .top(top_left)
                .bottom(bottom_left)
                .w(RESIZE_EDGE_SIZE);
        }
    }

    area
}
