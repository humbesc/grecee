use greece_macros::Persist;
#[derive(Persist)]
#[persist(key = "k", version = "2")]
struct S { #[persist] v: u8 }
fn main() {}
