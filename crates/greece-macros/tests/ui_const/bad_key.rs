use greece_macros::Persist;
#[derive(Persist)]
#[persist(key = "Bad Key")]
struct S {
    #[persist]
    v: u8,
}
fn main() {}
