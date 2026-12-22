use std::path::Path;

#[test]
fn sidecar_marker_list_matches() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sidecar/src/claude/env.ts");
    let text = std::fs::read_to_string(path).unwrap();
    let start = text.find("NESTED_SESSION_VARS = [").unwrap();
    let body = &text[start..start + text[start..].find("];").unwrap()];
    let names: Vec<&str> = body.split('"').skip(1).step_by(2).collect();
    assert_eq!(names, peroun_paths::NESTED_SESSION_VARS);
}
