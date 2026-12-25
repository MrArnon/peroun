use peroun_lib::AttachmentStore;

const MIB: usize = 1024 * 1024;

fn png(len: usize) -> Vec<u8> {
    let mut out = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    out.extend_from_slice(&13u32.to_be_bytes());
    out.extend_from_slice(b"IHDR");
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    out.resize(len, 0);
    out
}

#[test]
fn a_send_that_fails_after_close_holds_nothing() {
    let store = AttachmentStore::default();
    let added = store.add_image("s-1", png(MIB), "shot.png").unwrap();
    let held = store.hold("s-1", &[added.id]).unwrap();
    store.drop_session("s-1");
    store.put_back("s-1", held);
    assert_eq!(store.held_bytes(), 0);
}
