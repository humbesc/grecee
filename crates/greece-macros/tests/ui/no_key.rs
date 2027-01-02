use greece_macros::Persist;
#[derive(Persist)]
#[persist(version = 1)]
struct S { #[persist] v: u8 }
fn main() {}
