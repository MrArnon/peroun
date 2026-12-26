use std::path::PathBuf;

use peroun_index::{FileState, ListQuery, SessionMeta, Store};

#[test]
fn rows_carry_the_project_folder() {
    let mut store = Store::open_in_memory().unwrap();
    let meta = SessionMeta {
        id: "s1".into(),
        title: "Moved".into(),
        file: PathBuf::from("s1.jsonl"),
        agent: "claude-code".into(),
        updated_ms: Some(1),
        cwd: Some("/work/app/sub".into()),
        project_cwd: Some("/work/app".into()),
        ..SessionMeta::default()
    };
    store
        .put_session(&meta, &[], FileState { offset: 0, size: 0 })
        .unwrap();
    let rows = store
        .list(&ListQuery {
            repo: None,
            limit: 10,
            offset: 0,
            agent: None,
        })
        .unwrap();
    assert_eq!(rows[0].cwd.as_deref(), Some("/work/app/sub"));
    assert_eq!(rows[0].project_cwd.as_deref(), Some("/work/app"));
    let value = serde_json::to_value(&rows[0]).unwrap();
    assert_eq!(value["projectCwd"], "/work/app");
}
