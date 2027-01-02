use greece_ui::ui_memory::{ActiveScreen, FakeMemory, UiKey, UiScope, forget, recall, remember};
use gpui::TestAppContext;

#[test]
fn escapes_slash_and_percent() {
    assert_eq!(UiKey::new(["a/b", "50%"]).as_str(), "a%2fb/50%25");
    assert_eq!(UiKey::new(["a", "b"]).as_str(), "a/b");
}

#[test]
fn scoped_uses_app_without_scope() {
    assert_eq!(UiKey::scoped("scroll", "x").as_str(), "app/scroll/x");
}

#[test]
fn scope_nests_and_restores() {
    assert!(ActiveScreen::current().is_none());
    {
        let _a = UiScope::enter("a/1");
        assert_eq!(UiKey::scoped("tab", "t").as_str(), "screen/a%2f1/tab/t");
        {
            let _b = UiScope::enter("b");
            assert_eq!(&*ActiveScreen::current().unwrap(), "b");
        }
        assert_eq!(&*ActiveScreen::current().unwrap(), "a/1");
    }
    assert!(ActiveScreen::current().is_none());
}

#[gpui::test]
fn no_memory_is_noop(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let k = UiKey::new(["k"]);
        remember(&k, &1_i32, cx);
        forget(&k, cx);
        assert_eq!(recall::<i32>(&k, cx), None);
    });
}

#[gpui::test]
fn fake_memory_round_trip(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let mem = FakeMemory::new();
        mem.install(cx);
        let k = UiKey::new(["k"]);
        remember(&k, &vec![1_i32, 2], cx);
        assert_eq!(recall::<Vec<i32>>(&k, cx), Some(vec![1, 2]));
        assert_eq!(recall::<String>(&k, cx), None);
        forget(&k, cx);
        assert!(mem.is_empty());
    });
}
