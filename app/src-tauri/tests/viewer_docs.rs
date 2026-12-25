use peroun_lib::viewer::docs::notebook_read_with;
use serde_json::{Value, json};

const PNG_B64: &str = "iVBORw0KGgo=";

fn image() -> Value {
    json!({ "mediaType": "image/png", "dataBase64": PNG_B64 })
}

#[test]
fn notebook_dto_shapes() {
    let notebook = json!({
        "nbformat": 4,
        "nbformat_minor": 5,
        "metadata": { "kernelspec": { "name": "fake", "language": "python", "display_name": "Fake" } },
        "cells": [
            {
                "cell_type": "markdown",
                "metadata": {},
                "source": "![fake](attachment:alpha.png)",
                "attachments": { "alpha.png": { "image/png": PNG_B64 } },
            },
            {
                "cell_type": "code",
                "execution_count": 7,
                "metadata": {},
                "source": "fake_call()",
                "outputs": [
                    { "output_type": "stream", "name": "stdout", "text": "fake out\n" },
                    { "output_type": "stream", "name": "stderr", "text": "fake err\n" },
                    { "output_type": "execute_result", "execution_count": 7, "metadata": {},
                      "data": { "text/plain": "fake plain" } },
                    { "output_type": "display_data", "metadata": {},
                      "data": { "image/png": PNG_B64 } },
                    { "output_type": "display_data", "metadata": {},
                      "data": { "text/html": "<b>fake</b>" } },
                    { "output_type": "display_data", "metadata": {},
                      "data": { "text/markdown": "*fake*" } },
                    { "output_type": "error", "ename": "FakeError", "evalue": "fake value",
                      "traceback": ["fake line"] },
                    { "output_type": "display_data", "metadata": {},
                      "data": { "application/vnd.fake+json": { "fake": true } } },
                ],
            },
            {
                "cell_type": "code",
                "execution_count": null,
                "metadata": {},
                "source": "",
                "outputs": [],
            },
            { "cell_type": "raw", "metadata": {}, "source": "fake raw" },
        ],
    });
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake.ipynb");
    std::fs::write(&path, serde_json::to_vec(&notebook).unwrap()).unwrap();

    let dto = serde_json::to_value(notebook_read_with(&path).unwrap()).unwrap();
    let expected = json!({
        "language": "python",
        "truncated": false,
        "cells": [
            { "kind": "markdown", "source": "![fake](attachment:alpha.png)",
              "attachments": { "alpha.png": image() } },
            { "kind": "code", "source": "fake_call()", "executionCount": 7, "outputs": [
                { "kind": "text", "stream": "stdout", "text": "fake out\n" },
                { "kind": "text", "stream": "stderr", "text": "fake err\n" },
                { "kind": "text", "stream": null, "text": "fake plain" },
                { "kind": "image", "mediaType": "image/png", "dataBase64": PNG_B64 },
                { "kind": "html", "html": "<b>fake</b>" },
                { "kind": "markdown", "text": "*fake*" },
                { "kind": "error", "name": "FakeError", "value": "fake value",
                  "traceback": ["fake line"] },
                { "kind": "omitted", "mediaTypes": ["application/vnd.fake+json"] },
            ] },
            { "kind": "code", "source": "", "executionCount": null, "outputs": [] },
            { "kind": "raw", "source": "fake raw" },
        ],
    });
    assert_eq!(dto, expected);
}
