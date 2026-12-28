use std::fs::File;
use std::path::Path;

use peroun_docs::notebook::ImageBudget;
use peroun_docs::{DeckError, MAX_NOTEBOOK_IMAGES, Output, ansi, layout, widgets};
use serde_json::json;

const NOT_AVAILABLE: &str = "Not available yet";

fn fixture(rel: &str) -> File {
    File::open(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/viewers-4b")
            .join(rel),
    )
    .unwrap()
}

#[test]
fn lane_d_stubs_answer_not_available() {
    assert!(matches!(
        layout::read_layout(fixture("slides/rho-layout.pptx")),
        Err(DeckError::Unreadable)
    ));

    let view = json!({ "model_id": "fake-model-1", "version_major": 2, "version_minor": 0 });
    let state =
        json!({ "fake-model-1": { "model_name": "IntSliderModel", "state": { "value": 3 } } });
    let mut budget = ImageBudget {
        left: MAX_NOTEBOOK_IMAGES,
    };
    match widgets::resolve(&view, Some(&state), &mut budget) {
        Output::Widget { widget, reason } => {
            if let Some(node) = widget {
                assert!(!node.shown, "the stub shows no widget");
            }
            assert_eq!(reason.as_deref(), Some(NOT_AVAILABLE));
        }
        other => panic!("not a widget output: {other:?}"),
    }
    assert_eq!(budget.left, MAX_NOTEBOOK_IMAGES, "the stub spends nothing");

    assert!(ansi::spans("\u{1b}[31mfake red\u{1b}[0m plain").is_none());
    assert!(ansi::spans("fake plain").is_none());
}
