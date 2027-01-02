use greece_macros::Persist;
#[derive(Persist)]
#[persist(key = "k")]
struct S { v: u8 }
fn main() {}
