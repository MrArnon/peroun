use peroun_lib::{AGENT_NOT_FOUND, agent_not_found_in};

#[test]
fn agent_not_found_names_no_product() {
    assert!(AGENT_NOT_FOUND.contains("agent CLI"), "{AGENT_NOT_FOUND}");
    assert!(!AGENT_NOT_FOUND.contains("Claude"), "{AGENT_NOT_FOUND}");
    assert_eq!(
        AGENT_NOT_FOUND,
        "The agent CLI was not found; install it and make sure it is on your PATH"
    );

    let message = agent_not_found_in(&["/a".into(), "/b".into()]);
    assert!(message.contains("agent CLI"), "{message}");
    assert!(!message.contains("Claude"), "{message}");
    assert!(message.ends_with("Looked in: /a, /b"), "{message}");
    assert_eq!(message, "The agent CLI was not found. Looked in: /a, /b");
}
