use peroun_reader::alloc::Bounded;

#[global_allocator]
static ALLOC: Bounded = Bounded::new();

fn main() {
    std::process::exit(peroun_reader::serve::main(&ALLOC))
}
