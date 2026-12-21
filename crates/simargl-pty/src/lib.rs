//! Pseudo-terminals for running agents and shells.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};

const READ_CHUNK: usize = 8192;
// ConPTY only reports end-of-output once the pseudo-console closes, so a late reader is not awaited forever.
const DRAIN_WAIT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtySpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    pub cols: u16,
    pub rows: u16,
}

pub struct Pty {
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    writer: Mutex<Box<dyn Write + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
}

fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn to_io(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

impl Pty {
    pub fn spawn(
        spec: PtySpec,
        on_output: impl Fn(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Option<i32>) + Send + 'static,
    ) -> io::Result<Pty> {
        let pair = native_pty_system()
            .openpty(size(spec.cols, spec.rows))
            .map_err(to_io)?;
        let mut cmd = CommandBuilder::new(&spec.program);
        cmd.args(&spec.args);
        cmd.cwd(&spec.cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        let mut child = pair.slave.spawn_command(cmd).map_err(to_io)?;
        drop(pair.slave);
        let killer = child.clone_killer();
        let mut reader = pair.master.try_clone_reader().map_err(to_io)?;
        let writer = pair.master.take_writer().map_err(to_io)?;
        let master = Mutex::new(Some(pair.master));

        let (drained_tx, drained_rx) = mpsc::channel::<()>();
        thread::Builder::new()
            .name("simargl-pty-read".into())
            .spawn(move || {
                let mut buf = [0u8; READ_CHUNK];
                while let Ok(n) = reader.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    on_output(buf[..n].to_vec());
                }
                let _ = drained_tx.send(());
            })?;

        let pty = Pty {
            master,
            writer: Mutex::new(writer),
            killer: Mutex::new(killer),
        };
        thread::Builder::new()
            .name("simargl-pty-wait".into())
            .spawn(move || {
                let code = child
                    .wait()
                    .ok()
                    .and_then(|s| i32::try_from(s.exit_code()).ok());
                let _ = drained_rx.recv_timeout(DRAIN_WAIT);
                on_exit(code);
            })?;
        Ok(pty)
    }

    pub fn write(&self, data: &[u8]) -> io::Result<()> {
        let mut w = lock(&self.writer);
        w.write_all(data)?;
        w.flush()
    }

    pub fn resize(&self, cols: u16, rows: u16) -> io::Result<()> {
        match lock(&self.master).as_ref() {
            Some(m) => m.resize(size(cols, rows)).map_err(to_io),
            None => Err(io::Error::from(io::ErrorKind::BrokenPipe)),
        }
    }

    pub fn kill(&self) -> io::Result<()> {
        lock(&self.killer).kill()
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        let _ = self.kill();
        lock(&self.master).take();
    }
}
