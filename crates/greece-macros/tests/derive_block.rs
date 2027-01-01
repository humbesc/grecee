//! Tests for `#[derive(Block)]` against stub level traits.
//!
//! The derive names `::greece_ui::blocks::..`; aliasing this test crate as
//! `greece_ui` lets the generated code compile against the stubs below.

extern crate self as greece_ui;

pub mod blocks {
    #[derive(Default)]
    pub struct FrameData {
        pub n: u32,
    }
    #[derive(Default)]
    pub struct ControlData {
        pub frame: FrameData,
        pub n: u32,
    }
    #[derive(Default)]
    pub struct PressData {
        pub control: ControlData,
        pub n: u32,
    }
    #[derive(Default)]
    pub struct FieldData {
        pub control: ControlData,
    }
    #[derive(Default)]
    pub struct OverlayData {
        pub n: u32,
    }
    pub struct ContainerData;
    pub struct ChosenData;
    pub struct RowData;

    macro_rules! ident { ($($t:ident),*) => { $(impl AsMut<$t> for $t { fn as_mut(&mut self) -> &mut $t { self } })* }; }
    ident!(FrameData, ControlData, PressData, FieldData, OverlayData);
    impl AsMut<FrameData> for ControlData {
        fn as_mut(&mut self) -> &mut FrameData {
            &mut self.frame
        }
    }
    impl AsMut<ControlData> for PressData {
        fn as_mut(&mut self) -> &mut ControlData {
            &mut self.control
        }
    }
    impl AsMut<FrameData> for PressData {
        fn as_mut(&mut self) -> &mut FrameData {
            &mut self.control.frame
        }
    }
    impl AsMut<ControlData> for FieldData {
        fn as_mut(&mut self) -> &mut ControlData {
            &mut self.control
        }
    }
    impl AsMut<FrameData> for FieldData {
        fn as_mut(&mut self) -> &mut FrameData {
            &mut self.control.frame
        }
    }

    pub trait Frame {
        fn frame_mut(&mut self) -> &mut FrameData;
    }
    pub trait Container: Frame {
        fn container_mut(&mut self) -> &mut ContainerData;
    }
    pub trait Control: Frame {
        fn control_mut(&mut self) -> &mut ControlData;
    }
    pub trait Pressable: Control {
        fn press_mut(&mut self) -> &mut PressData;
    }
    pub trait Chosen: Pressable {
        fn chosen_mut(&mut self) -> &mut ChosenData;
    }
    pub trait Row: Pressable {
        fn row_mut(&mut self) -> &mut RowData;
    }
    pub trait FieldBox: Control {
        fn field_mut(&mut self) -> &mut FieldData;
    }
    pub trait Overlay {
        fn overlay_mut(&mut self) -> &mut OverlayData;
    }
}

use blocks::*;

#[derive(greece_macros::Block)]
#[block(level = Frame)]
struct FrameOnly {
    base: FrameData,
}

#[derive(greece_macros::Block)]
#[block(level = Control, field = data)]
struct Ctl {
    data: ControlData,
}

#[derive(greece_macros::Block)]
#[block(level = Pressable)]
struct Button {
    base: PressData,
}

#[derive(greece_macros::Block)]
#[block(level = Pressable, via = button)]
struct IconButton {
    button: Button,
}

#[derive(greece_macros::Block)]
#[block(level = FieldBox, field = base)]
#[block(level = Overlay, field = overlay)]
struct Dropdown {
    base: FieldData,
    overlay: OverlayData,
}

#[derive(greece_macros::Block)]
#[block(level = Control)]
struct Generic<'a, T: Clone>
where
    T: Default,
{
    base: ControlData,
    _t: (T, &'a ()),
}

#[derive(greece_macros::Block)]
#[block(level = Control)]
struct Inner {
    base: ControlData,
}

#[derive(greece_macros::Block)]
#[block(level = Control, via = inner)]
struct Wrapper {
    inner: Inner,
}

fn needs_frame<T: Frame>(_: &mut T) {}
fn needs_control<T: Control>(_: &mut T) {}
fn needs_field<T: FieldBox + Overlay>(_: &mut T) {}

#[test]
fn frame_level_emits_frame_only() {
    let mut b = FrameOnly {
        base: FrameData { n: 1 },
    };
    needs_frame(&mut b);
    assert_eq!(b.frame_mut().n, 1);
}

#[test]
fn custom_field_name() {
    let mut c = Ctl {
        data: ControlData {
            n: 2,
            ..Default::default()
        },
    };
    assert_eq!(c.control_mut().n, 2);
}

#[test]
fn two_attributes_give_two_chains() {
    let mut d = Dropdown {
        base: FieldData::default(),
        overlay: OverlayData { n: 4 },
    };
    needs_field(&mut d);
    assert_eq!(d.field_mut().control.n, 0);
    assert_eq!(d.overlay_mut().n, 4);
}

#[test]
fn generics_and_where_clause() {
    let mut g = Generic::<u8> {
        base: ControlData {
            n: 5,
            ..Default::default()
        },
        _t: (0, &()),
    };
    needs_control(&mut g);
    assert_eq!(g.control_mut().n, 5);
}

#[test]
fn via_forwards_to_inner_component() {
    let mut w = Wrapper {
        inner: Inner {
            base: ControlData {
                n: 6,
                ..Default::default()
            },
        },
    };
    needs_control(&mut w);
    w.control_mut().n = 7;
    assert_eq!(w.inner.base.n, 7);
}

#[test]
fn pressable_reaches_every_ancestor() {
    let mut b = Button {
        base: PressData::default(),
    };
    b.frame_mut().n = 1;
    b.control_mut().n = 2;
    b.press_mut().n = 3;
    assert_eq!(
        (b.base.control.frame.n, b.base.control.n, b.base.n),
        (1, 2, 3)
    );
}

#[test]
fn via_on_pressable_forwards_each_ancestor() {
    let mut i = IconButton {
        button: Button {
            base: PressData::default(),
        },
    };
    i.frame_mut().n = 4;
    i.press_mut().n = 5;
    assert_eq!((i.button.base.control.frame.n, i.button.base.n), (4, 5));
}
