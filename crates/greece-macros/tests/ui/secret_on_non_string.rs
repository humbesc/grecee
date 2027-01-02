use greece_macros::Persist;
#[derive(Persist)]
#[persist(key = "k")]
struct S {
    #[persist(secret)]
    v: u8,
}
fn main() {}
