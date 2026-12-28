//! The request loop: one answer a request, until standard input closes or `close`.

use std::io::{self, BufRead, Write};
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use peroun_reader_protocol::limits::{Limits, READER_LIMITS_ENV, READER_ONE_FILE, TEST_ONLY};
use peroun_reader_protocol::{
    Answer, CellRef, LineError, Op, ReaderEcho, png_answer, read_request, write_answer,
};
use peroun_tables::{PAGE_MAX, Table, TableError, TablePage};
use serde_json::{Value, json};

use crate::alloc::Bounded;

const PIPE_EXIT: i32 = 1;
const LIMITS_EXIT: i32 = 3;
const BAD_LINE_EXIT: i32 = 4;
const CRASH_EXIT: i32 = 101;

/// The program's entry: `--serve` alone, else status 2.
pub fn main(alloc: &'static Bounded) -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args != ["--serve"] {
        return 2;
    }
    let limits = Limits::from_env(std::env::var(READER_LIMITS_ENV).ok().as_deref());
    if crate::memory::apply(alloc, &limits).is_err() {
        return LIMITS_EXIT;
    }
    serve(io::stdin().lock(), io::stdout().lock(), &limits)
}

pub fn serve(mut input: impl BufRead, mut output: impl Write, limits: &Limits) -> i32 {
    let mut state = State::new(limits);
    loop {
        let request = match read_request(&mut input, limits.line) {
            Ok(None) => return 0,
            Ok(Some(request)) => request,
            Err(LineError::TooLong | LineError::NotJson) => return BAD_LINE_EXIT,
            Err(LineError::Io) => return PIPE_EXIT,
        };
        let step = panic::catch_unwind(AssertUnwindSafe(|| state.handle(request.op)))
            .unwrap_or_else(|_| Step::Answer(Err(unreadable())));
        let (answered, then) = match step {
            Step::Answer(answered) => (answered, None),
            Step::Last(answered) => (answered, Some(0)),
            Step::Exit(code) => return code,
        };
        let answer = match answered {
            Ok(ok) => Answer::Ok { id: request.id, ok },
            Err(err) => Answer::Err {
                id: request.id,
                err,
            },
        };
        if write_answer(&mut output, &answer).is_err() {
            return PIPE_EXIT;
        }
        if let Some(code) = then {
            return code;
        }
    }
}

enum Step {
    Answer(Result<Value, String>),
    /// Answered, then the reader ends with status 0.
    Last(Result<Value, String>),
    /// The reader ends with this status without answering.
    Exit(i32),
}

fn unreadable() -> String {
    message(TableError::Unreadable)
}

fn message(err: TableError) -> String {
    err.message().to_string()
}

fn json_error(_: serde_json::Error) -> String {
    unreadable()
}

fn is_test_only(op: &Op) -> bool {
    matches!(
        op,
        Op::TestAllocate { .. }
            | Op::TestCrash
            | Op::TestHang
            | Op::TestSlowRows { .. }
            | Op::TestEcho
            | Op::TestOpen { .. }
    )
}

struct State<'a> {
    limits: &'a Limits,
    table: Option<Table>,
    /// The pause before the next `rows` answer.
    slow: Option<Duration>,
    echo: echo::Echo,
}

impl<'a> State<'a> {
    fn new(limits: &'a Limits) -> Self {
        Self {
            limits,
            table: None,
            slow: None,
            echo: echo::Echo::new(limits.test),
        }
    }

    fn handle(&mut self, op: Op) -> Step {
        if is_test_only(&op) && !self.limits.test {
            return Step::Answer(Err(TEST_ONLY.to_string()));
        }
        Step::Answer(match op {
            Op::Open { path, root, format } => {
                if self.table.is_some() {
                    return Step::Answer(Err(READER_ONE_FILE.to_string()));
                }
                let table = match crate::open::open(&path, &root, format) {
                    Ok(table) => table,
                    Err(err) => return Step::Answer(Err(err)),
                };
                if crate::memory::seal().is_err() {
                    return Step::Exit(LIMITS_EXIT);
                }
                let info = serde_json::to_value(table.info()).map_err(json_error);
                self.table = Some(table);
                info
            }
            Op::Thumbnail { path, root, side } => {
                crate::thumbnail::answer(&path, &root, side, self.limits.preview_bytes)
                    .map(|png| png_answer(&png))
            }
            Op::Close => return Step::Last(Ok(json!({}))),
            Op::TestCrash => return Step::Exit(CRASH_EXIT),
            Op::TestHang => loop {
                sleep(Duration::from_secs(3600));
            },
            Op::TestAllocate { bytes } => allocate(bytes),
            Op::TestSlowRows { seconds } => {
                self.slow = Some(Duration::from_secs(u64::from(seconds)));
                Ok(json!({}))
            }
            Op::TestEcho => self.echo.answer(),
            Op::TestOpen { path } => Ok(try_open(path)),
            op => match self.table.as_mut() {
                Some(table) => table_op(table, op, &mut self.slow),
                None => Err(unreadable()),
            },
        })
    }
}

fn allocate(bytes: u64) -> Result<Value, String> {
    let bytes = usize::try_from(bytes).map_err(|_| unreadable())?;
    let mut held: Vec<u8> = Vec::with_capacity(bytes);
    held.resize(bytes, 1);
    std::hint::black_box(&held);
    Ok(json!({}))
}

fn try_open(path: PathBuf) -> Value {
    match std::fs::File::open(path) {
        Ok(_) => json!({ "opened": true, "error": null }),
        Err(err) => json!({ "opened": false, "error": err.to_string() }),
    }
}

fn table_op(table: &mut Table, op: Op, slow: &mut Option<Duration>) -> Result<Value, String> {
    match op {
        Op::Info => {}
        Op::SelectSheet { sheet } => {
            let sheet = usize::try_from(sheet).map_err(|_| unreadable())?;
            table.select_sheet(sheet).map_err(message)?;
        }
        Op::SetHeader { header } => table.set_header(header).map_err(message)?,
        Op::Sort { column, descending } => {
            let column = column.and_then(|c| usize::try_from(c).ok());
            table.sort(column, descending).map_err(message)?;
        }
        Op::Filter { filter } => table.filter(filter).map_err(message)?,
        Op::Rows { offset, limit } => {
            if let Some(pause) = slow.take() {
                sleep(pause);
            }
            let limit = usize::try_from(limit).unwrap_or(PAGE_MAX).min(PAGE_MAX);
            let rows = table.rows(offset, limit).map_err(message)?;
            let numbers = table.row_numbers(offset, rows.len()).map_err(message)?;
            return serde_json::to_value(TablePage { rows, numbers }).map_err(json_error);
        }
        Op::Find {
            query,
            from,
            backwards,
        } => {
            let from = from.map(|c| (c.row, c.column as usize));
            let found = table.find(&query, from, backwards).map_err(message)?;
            return serde_json::to_value(found.map(|(row, column)| CellRef {
                row,
                column: u32::try_from(column).unwrap_or(u32::MAX),
            }))
            .map_err(json_error);
        }
        _ => return Err(unreadable()),
    }
    serde_json::to_value(table.info()).map_err(json_error)
}

/// `testEcho`: what the reader was started with and the limits it runs under.
mod echo {
    use std::path::PathBuf;

    use serde_json::Value;

    use super::{ReaderEcho, json_error};

    /// Read at start when test requests are on: after the seal no file opens, and macOS reads
    /// the working folder through one.
    pub(super) struct Echo {
        cwd: Option<PathBuf>,
        #[cfg(target_os = "linux")]
        files: Option<linux::Proc>,
    }

    /// CoreFoundation sets this in every macOS process that links it, before `main`; the
    /// parent never passed it.
    fn set_by_the_system(name: &std::ffi::OsStr) -> bool {
        cfg!(target_os = "macos") && name == "__CF_USER_TEXT_ENCODING"
    }

    impl Echo {
        pub(super) fn new(test: bool) -> Self {
            Self {
                cwd: test.then(|| std::env::current_dir().ok()).flatten(),
                #[cfg(target_os = "linux")]
                files: test.then(linux::Proc::open).flatten(),
            }
        }

        pub(super) fn answer(&self) -> Result<Value, String> {
            let lossy = |s: std::ffi::OsString| s.to_string_lossy().into_owned();
            let echo = ReaderEcho {
                env: std::env::vars_os()
                    .filter(|(k, _)| !set_by_the_system(k))
                    .map(|(k, v)| (lossy(k), lossy(v)))
                    .collect(),
                args: std::env::args_os().map(lossy).collect(),
                cwd: match &self.cwd {
                    Some(cwd) => cwd.clone(),
                    None => std::env::current_dir().map_err(|e| e.to_string())?,
                },
                limits: self.limits().map_err(|e| e.to_string())?,
            };
            serde_json::to_value(echo).map_err(json_error)
        }

        #[cfg(target_os = "linux")]
        fn limits(&self) -> std::io::Result<String> {
            match &self.files {
                Some(files) => files.limits(),
                None => Err(std::io::Error::other("the limits were not opened")),
            }
        }

        #[cfg(all(unix, not(target_os = "linux")))]
        fn limits(&self) -> std::io::Result<String> {
            use nix::sys::resource::{RLIM_INFINITY, Resource, getrlimit};
            let shown = |v: u64| {
                if v == RLIM_INFINITY {
                    "unlimited".to_string()
                } else {
                    v.to_string()
                }
            };
            let mut text = String::new();
            for (name, resource) in [
                ("RLIMIT_AS", Resource::RLIMIT_AS),
                ("RLIMIT_FSIZE", Resource::RLIMIT_FSIZE),
                ("RLIMIT_NOFILE", Resource::RLIMIT_NOFILE),
            ] {
                let (soft, hard) = getrlimit(resource)?;
                text.push_str(&format!("{name} {} {}\n", shown(soft), shown(hard)));
            }
            Ok(text)
        }

        #[cfg(windows)]
        fn limits(&self) -> std::io::Result<String> {
            serde_json::to_string(&peroun_winproc::current_job_limits()?)
                .map_err(std::io::Error::other)
        }
    }

    /// The proc files, opened before the seal allows no later open.
    #[cfg(target_os = "linux")]
    mod linux {
        use std::fs::File;
        use std::io;
        use std::os::unix::fs::FileExt;

        pub(super) struct Proc {
            limits: File,
            status: File,
        }

        fn read_all(file: &File) -> io::Result<String> {
            let mut text = Vec::new();
            let mut buf = [0_u8; 4096];
            loop {
                let n = file.read_at(&mut buf, text.len() as u64)?;
                if n == 0 {
                    return String::from_utf8(text).map_err(io::Error::other);
                }
                text.extend_from_slice(&buf[..n]);
            }
        }

        impl Proc {
            pub(super) fn open() -> Option<Proc> {
                Some(Proc {
                    limits: File::open("/proc/self/limits").ok()?,
                    status: File::open("/proc/self/status").ok()?,
                })
            }

            pub(super) fn limits(&self) -> io::Result<String> {
                let mut text = read_all(&self.limits)?;
                let status = read_all(&self.status)?;
                if let Some(line) = status.lines().find(|l| l.starts_with("NoNewPrivs:")) {
                    text.push_str(line);
                    text.push('\n');
                }
                Ok(text)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static ALLOC: Bounded = Bounded::new();

    #[test]
    fn the_program_wants_its_one_argument() {
        assert_eq!(main(&ALLOC), 2);
    }

    fn served(input: &[u8], limits: &Limits) -> (i32, String) {
        let mut output = Vec::new();
        let code = serve(input, &mut output, limits);
        (code, String::from_utf8(output).unwrap())
    }

    #[test]
    fn a_request_before_open_is_unreadable_and_a_bad_line_ends_the_loop() {
        let (code, out) = served(
            b"{\"id\":2,\"op\":\"info\"}\nnot json\n",
            &Limits::default(),
        );
        assert_eq!(code, BAD_LINE_EXIT);
        assert_eq!(out.lines().count(), 1, "{out}");
        assert!(
            out.contains("\"err\":\"The file could not be read\""),
            "{out}"
        );
    }

    #[test]
    fn test_requests_need_the_flag_and_close_ends_the_loop() {
        let input =
            b"{\"id\":1,\"op\":\"testSlowRows\",\"seconds\":0}\n{\"id\":2,\"op\":\"close\"}\n";
        let (code, out) = served(input, &Limits::default());
        assert_eq!(code, 0);
        assert!(out.contains("\"err\":\"Not available\""), "{out}");
        assert_eq!(out.lines().count(), 2, "{out}");
        assert!(out.contains("\"ok\":{}"), "{out}");
    }

    struct Closed;

    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("fake closed"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_closed_output_ends_the_loop() {
        let input = b"{\"id\":2,\"op\":\"info\"}\n";
        assert_eq!(serve(&input[..], Closed, &Limits::default()), 1);
    }
}
