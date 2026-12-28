use peroun_reader::alloc::Bounded;

#[global_allocator]
static ALLOC: Bounded = Bounded::new();

const MIB: usize = 1 << 20;

#[test]
fn bounded_counts_allocations() {
    let before = ALLOC.allocated();
    let held: Vec<u8> = Vec::with_capacity(8 * MIB);
    let during = ALLOC.allocated();
    assert!(during >= before + 8 * MIB, "{before} then {during}");

    assert_eq!(
        ALLOC.set_limit(MIB),
        Err(()),
        "a limit below the allocated bytes is refused"
    );
    assert_eq!(ALLOC.set_limit(during + 64 * MIB), Ok(()));

    drop(held);
    let after = ALLOC.allocated();
    assert!(after + 8 * MIB <= during + MIB, "{during} then {after}");
    assert_eq!(ALLOC.set_limit(usize::MAX), Ok(()));
}
