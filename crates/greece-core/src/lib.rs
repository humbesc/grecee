//! Application orchestration, routing, shell, screen, store, and motion
//! primitives for the Greece framework.

#[cfg(test)]
mod tests {
    #[test]
    fn gpui_test_support_is_available() {
        fn assert_type<T>() {}

        assert_type::<gpui::TestAppContext>();
    }
}
