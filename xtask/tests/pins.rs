use std::path::Path;

use xtask::pins::{dockerfile_findings, scan, workflow_findings};
use xtask::references::Finding;

const DOCKERFILE: &str = "xtask/docker/linux.Dockerfile";
const WORKFLOW: &str = ".github/workflows/ci.yml";

fn digest() -> String {
    "0123456789abcdef".repeat(4)
}

fn sha40() -> String {
    "0123456789abcdef0123456789abcdef01234567".to_string()
}

fn finding(path: &str, line: usize, rule: &str) -> Finding {
    Finding {
        path: path.into(),
        line,
        rule: rule.into(),
    }
}

#[test]
fn digest_pinned_from_passes() {
    let text = format!(
        "FROM node:24-bookworm-slim@sha256:{d} AS node\n\
         FROM --platform=linux/amd64 rust:1@sha256:{d}\n\
         COPY --from=node /usr/local/bin/node /usr/local/bin/node\n",
        d = digest()
    );
    let findings = dockerfile_findings(DOCKERFILE, &text);
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn from_without_a_digest_is_found() {
    for from in [
        "FROM rust:1-bookworm".to_string(),
        "FROM rust@sha256:abc".to_string(),
        format!("FROM rust:1@sha256:{}", digest().to_uppercase()),
    ] {
        let text = format!("# base image\n{from}\n");
        assert_eq!(
            dockerfile_findings(DOCKERFILE, &text),
            vec![finding(DOCKERFILE, 2, "FROM without a digest")],
            "{from}"
        );
    }
}

#[test]
fn stage_names_pass() {
    let pinned = format!("FROM node:24@sha256:{} AS build\nRUN true\n", digest());
    let text = format!("{pinned}FROM build\n");
    let findings = dockerfile_findings(DOCKERFILE, &text);
    assert!(findings.is_empty(), "{findings:?}");

    let text = format!("{pinned}FROM other\n");
    assert_eq!(
        dockerfile_findings(DOCKERFILE, &text),
        vec![finding(DOCKERFILE, 3, "FROM without a digest")]
    );
}

fn with_from(body: &str) -> String {
    format!("FROM rust:1@sha256:{}\n{body}", digest())
}

#[test]
fn downloads_need_a_checksum() {
    let url = "https://example.test/tool.tgz";
    for fetch in [
        format!("curl -fsSL {url} -o f"),
        format!("wget -q {url} -O f"),
    ] {
        let bare = with_from(&format!("RUN {fetch} \\\n    && tar -xzf f\n"));
        assert_eq!(
            dockerfile_findings(DOCKERFILE, &bare),
            vec![finding(DOCKERFILE, 2, "download without a checksum")],
            "{fetch}"
        );

        let checked = with_from(&format!(
            "RUN {fetch} \\\n    && echo \"{}  f\" | sha256sum -c - \\\n    && tar -xzf f\n",
            digest()
        ));
        let findings = dockerfile_findings(DOCKERFILE, &checked);
        assert!(findings.is_empty(), "{fetch}: {findings:?}");

        let long = with_from(&format!(
            "RUN {fetch} \\\n    && echo \"{}  f\" > f.sha256 \\\n    && sha256sum --check f.sha256\n",
            digest()
        ));
        let findings = dockerfile_findings(DOCKERFILE, &long);
        assert!(findings.is_empty(), "{fetch}: {findings:?}");
    }
}

#[test]
fn actions_need_a_full_sha() {
    let pinned = format!(
        "jobs:\n  a:\n    steps:\n      - uses: actions/checkout@{} # v7\n      - uses: ./local\n",
        sha40()
    );
    let findings = workflow_findings(WORKFLOW, &pinned);
    assert!(findings.is_empty(), "{findings:?}");

    for uses in [
        "actions/checkout@v7".to_string(),
        format!("actions/checkout@{}", &sha40()[..39]),
        "owner/repo/path@main".to_string(),
    ] {
        let text = format!("jobs:\n  a:\n    steps:\n      - uses: {uses}\n");
        assert_eq!(
            workflow_findings(WORKFLOW, &text),
            vec![finding(WORKFLOW, 4, "action not pinned by SHA")],
            "{uses}"
        );
    }
}

#[test]
fn the_repository_is_pinned() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let findings = scan(root).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}
