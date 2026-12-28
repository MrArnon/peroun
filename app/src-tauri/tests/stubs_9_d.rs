use std::path::PathBuf;

use peroun_lib::attachments::tree::{TREE_ATTACH_MAX, admit_tree_paths};

const NOT_AVAILABLE: &str = "Not available yet";

#[test]
fn tree_attach_stub_answers_not_available() {
    assert_eq!(peroun_lib::viewer::NOT_AVAILABLE, NOT_AVAILABLE);
    let known = vec![PathBuf::from("/fake/work")];
    let one = vec!["/fake/work/a.txt".to_string()];
    let many: Vec<String> = (0..=TREE_ATTACH_MAX)
        .map(|i| format!("/fake/work/f{i}.txt"))
        .collect();
    for paths in [Vec::new(), one, many] {
        assert_eq!(
            admit_tree_paths(&paths, &known),
            Err(NOT_AVAILABLE.to_string()),
            "{paths:?}"
        );
    }
    assert_eq!(
        admit_tree_paths(&["/fake/elsewhere/b.txt".to_string()], &[]),
        Err(NOT_AVAILABLE.to_string())
    );
}
