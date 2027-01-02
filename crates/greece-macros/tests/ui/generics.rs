use greece_macros::Persist;
#[derive(Persist)]
#[persist(key = "k")]
struct S<T> { #[persist] v: T }
fn main() {}
