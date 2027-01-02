use greece_macros::Persist;
#[derive(Persist)]
#[persist(key = "k", scope = "screen")]
struct S { #[persist] v: u8 }
fn main() {}
