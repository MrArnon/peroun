use std::fs::File;
use std::path::PathBuf;

use peroun_reader::{serve, thumbnail};
use peroun_reader_protocol::limits::Limits;
use peroun_reader_protocol::{Answer, Op, Request, read_answer, write_request};
use peroun_tables::{IsolatedFormat, PrescanLimits, Table, TableError, prescan};
use serde_json::json;

const NOT_AVAILABLE: &str = "Not available yet";
const PREVIEW_NONE: &str = "The system has no preview for this file";

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("peroun-stubs-a-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn lane_a_stubs_answer_not_available() {
    let mut input = Vec::new();
    for (id, op) in [(1, Op::Info), (2, Op::TestEcho), (3, Op::Close)] {
        write_request(&mut input, &Request { id, op }).unwrap();
    }
    let mut output = Vec::new();
    let limits = Limits::from_env(Some(&json!({ "test": true }).to_string()));
    let status = serve::serve(&input[..], &mut output, &limits);
    assert_eq!(status, 0, "the stub ends when its input closes");
    let mut answers: &[u8] = &output;
    let mut seen = Vec::new();
    while let Ok(Some(answer)) = read_answer(&mut answers, 1 << 20) {
        match answer {
            Answer::Err { id, err } => {
                assert_eq!(err, NOT_AVAILABLE, "{id}");
                seen.push(id);
            }
            Answer::Ok { id, .. } => panic!("{id} answered ok"),
        }
    }
    assert_eq!(seen, [1, 2, 3]);

    let scratch = Scratch::new("files");
    let path = scratch.0.join("fake.xls");
    std::fs::write(&path, b"fake bytes, not a workbook").unwrap();
    for format in [
        IsolatedFormat::Parquet,
        IsolatedFormat::Xls,
        IsolatedFormat::Xlsb,
        IsolatedFormat::Ods,
    ] {
        match Table::open_isolated(&path, &scratch.0, format) {
            Err(e) => assert_eq!(e, TableError::Unsupported),
            Ok(_) => panic!("the stub opened a table"),
        }
        let mut file = File::open(&path).unwrap();
        assert_eq!(
            prescan::check(&mut file, format),
            Ok(()),
            "the stub pre-scans pass"
        );
        let mut file = File::open(&path).unwrap();
        assert_eq!(
            prescan::check_with_limits(&mut file, format, &PrescanLimits::DEFAULT),
            Ok(())
        );
    }

    assert_eq!(
        thumbnail::answer(&path, &scratch.0, 256, 1 << 20),
        Err(PREVIEW_NONE.to_string())
    );
}
