use greece_macros::Persist;
#[derive(Persist)]
#[persist(key = "k")]
enum E { A }
fn main() {}
