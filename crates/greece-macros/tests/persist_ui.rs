//! Compile-fail cases for `#[derive(Persist)]`. The `.stderr` files are
//! generated with `TRYBUILD=overwrite` and reviewed by hand.
//! `secret_on_non_string` is added with the secret codegen.

#[test]
fn persist_derive_rejects_bad_input() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/*.rs");
}
