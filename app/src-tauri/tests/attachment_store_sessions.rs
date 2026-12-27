use peroun_lib::{AttachmentStore, LiveSession, MAX_IMAGE_BYTES, MAX_PENDING_IMAGE_BYTES};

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

fn live(key: &str, state: &str) -> LiveSession {
    LiveSession {
        key: key.to_string(),
        cwd: "/work".to_string(),
        resume_id: None,
        agent_session_id: None,
        profile_id: None,
        permission_mode: None,
        model: None,
        state: state.to_string(),
        agent_id: None,
    }
}

#[test]
fn closed_sessions_stop_counting_against_the_limit_for_all() {
    let store = AttachmentStore::default();
    let full = png(MAX_IMAGE_BYTES);
    for session in 1..=4 {
        for n in 0..MAX_PENDING_IMAGE_BYTES / MAX_IMAGE_BYTES {
            store
                .add_image(&format!("s-{session}"), full.clone(), &format!("{n}.png"))
                .unwrap();
        }
    }
    let sessions = [
        live("s-1", "closed"),
        live("s-2", "ready"),
        live("s-3", "starting"),
        live("s-5", "ready"),
    ];
    store.drop_closed(&sessions);
    assert_eq!(store.held_bytes(), 2 * MAX_PENDING_IMAGE_BYTES);
    store.add_image("s-5", png(MIB), "one.png").unwrap();
}
