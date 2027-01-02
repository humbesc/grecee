//! Compile-fail cases for `#[derive(Persist)]`. The `.stderr` files were
//! written by hand; if rustc wording differs, refresh them with
//! `TRYBUILD=overwrite` and review the diff.

#[test]
fn persist_derive_rejects_bad_input() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/*.rs");
}

/// A bad key fails in a const assert inside the generated code, so the
/// `.stderr` depends on the compiler version. Run once with
/// `TRYBUILD=overwrite cargo test -p greece-macros -- --ignored` and commit it.
#[test]
#[ignore = "needs a generated .stderr"]
fn persist_derive_rejects_bad_key() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui_const/*.rs");
}
