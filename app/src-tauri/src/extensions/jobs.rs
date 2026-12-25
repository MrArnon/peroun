use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use serde::Serialize;
use serde_json::Value;

use super::errors::{ErrorCode, JobError};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ExtEvent {
    Job(JobEvent),
    Changed(Changed),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobEvent {
    pub job_id: String,
    pub kind: JobKind,
    pub state: JobState,
    pub result: Option<Value>,
    pub error: Option<JobError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum JobKind {
    Plugins,
    PluginDetails,
    PluginAction,
    Marketplaces,
    MarketplaceAction,
    McpList,
    McpGet,
    McpAdd,
    McpRemove,
    HealthRun,
}

// Without `Copy`, so a `.clone()` on it stays free of lint warnings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum JobState {
    Queued,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub what: ChangedWhat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangedWhat {
    Plugins,
    Marketplaces,
    Mcp,
}

pub(crate) type Emit = Arc<dyn Fn(ExtEvent) + Send + Sync>;
pub(crate) type Work = Box<dyn FnOnce() -> Result<Value, JobError> + Send>;

pub(crate) const MAX_READERS: usize = 4;
pub(crate) const MAX_WAITING: usize = 64;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(crate) struct Job {
    pub id: String,
    pub kind: JobKind,
    pub changes: &'static [ChangedWhat],
    pub work: Work,
}

struct Pool {
    limit: usize,
    state: Mutex<PoolState>,
}

#[derive(Default)]
struct PoolState {
    waiting: VecDeque<Job>,
    workers: usize,
}

type Spawn = fn(Box<dyn FnOnce() + Send>) -> std::io::Result<()>;

fn spawn_thread(work: Box<dyn FnOnce() + Send>) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("peroun-ext-job".into())
        .spawn(work)
        .map(drop)
}

/// Runs jobs in submit order: writes one at a time, reads at most [`MAX_READERS`] at once.
pub(crate) struct Scheduler {
    emit: Emit,
    writes: Arc<Pool>,
    reads: Arc<Pool>,
    pending: Arc<(Mutex<usize>, Condvar)>,
    spawn: Spawn,
}

const NO_WORKER: &str = "Peroun could not start this request; try again";

impl Scheduler {
    pub fn new(emit: Emit) -> Scheduler {
        Scheduler::with_spawn(emit, spawn_thread)
    }

    fn with_spawn(emit: Emit, spawn: Spawn) -> Scheduler {
        let pool = |limit| {
            Arc::new(Pool {
                limit,
                state: Mutex::new(PoolState::default()),
            })
        };
        Scheduler {
            emit,
            writes: pool(1),
            reads: pool(MAX_READERS),
            pending: Arc::new((Mutex::new(0), Condvar::new())),
            spawn,
        }
    }

    /// Refuses a job when [`MAX_WAITING`] are already queued in its pool.
    pub fn submit(&self, job: Job, write: bool) -> Result<(), JobError> {
        let pool = if write { &self.writes } else { &self.reads };
        let mut state = lock(&pool.state);
        if state.waiting.len() >= MAX_WAITING {
            return Err(JobError::new(ErrorCode::Failed, "Too many requests"));
        }
        *lock(&self.pending.0) += 1;
        let id = job.id.clone();
        (self.emit)(ExtEvent::Job(event(&id, job.kind, JobState::Queued)));
        state.waiting.push_back(job);
        if state.workers < pool.limit {
            state.workers += 1;
            drop(state);
            let (worker, emit, pending) = (
                Arc::clone(pool),
                Arc::clone(&self.emit),
                Arc::clone(&self.pending),
            );
            if (self.spawn)(Box::new(move || drain(&worker, &emit, &pending))).is_err() {
                return self.no_worker(pool, &id);
            }
        }
        Ok(())
    }

    /// With no worker left, every job still waiting fails at once rather than wait forever; the
    /// caller's job is refused unless a running worker already took it.
    fn no_worker(&self, pool: &Pool, id: &str) -> Result<(), JobError> {
        let orphans: Vec<Job> = {
            let mut state = lock(&pool.state);
            state.workers -= 1;
            if state.workers > 0 {
                Vec::new()
            } else {
                state.waiting.drain(..).collect()
            }
        };
        let refused = orphans.iter().any(|job| job.id == id);
        for job in orphans {
            let error = JobError::new(ErrorCode::Failed, NO_WORKER);
            (self.emit)(ExtEvent::Job(JobEvent {
                error: Some(error),
                ..event(&job.id, job.kind, JobState::Failed)
            }));
            drop(job);
            finished(&self.pending);
        }
        if refused {
            Err(JobError::new(ErrorCode::Failed, NO_WORKER))
        } else {
            Ok(())
        }
    }

    pub fn wait_idle(&self) {
        let (count, idle) = &*self.pending;
        let mut count = lock(count);
        while *count > 0 {
            count = idle
                .wait(count)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

fn drain(pool: &Pool, emit: &Emit, pending: &(Mutex<usize>, Condvar)) {
    loop {
        let next = {
            let mut state = lock(&pool.state);
            let next = state.waiting.pop_front();
            if next.is_none() {
                state.workers -= 1;
            }
            next
        };
        let Some(job) = next else { break };
        // A panic in `emit` must not lose this worker's count or the pending job.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(job, emit)));
        finished(pending);
    }
}

fn finished(pending: &(Mutex<usize>, Condvar)) {
    let (count, idle) = pending;
    let mut count = lock(count);
    *count -= 1;
    if *count == 0 {
        idle.notify_all();
    }
}

fn event(id: &str, kind: JobKind, state: JobState) -> JobEvent {
    JobEvent {
        job_id: id.to_string(),
        kind,
        state,
        result: None,
        error: None,
    }
}

fn run(job: Job, emit: &Emit) {
    let Job {
        id,
        kind,
        changes,
        work,
    } = job;
    emit(ExtEvent::Job(event(&id, kind, JobState::Running)));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err(JobError::new(ErrorCode::Failed, "The command failed")));
    match outcome {
        Ok(result) => {
            emit(ExtEvent::Job(JobEvent {
                result: Some(result),
                ..event(&id, kind, JobState::Done)
            }));
            for &what in changes {
                emit(ExtEvent::Changed(Changed { what }));
            }
        }
        Err(error) => emit(ExtEvent::Job(JobEvent {
            error: Some(error),
            ..event(&id, kind, JobState::Failed)
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_queue_refuses_more_jobs() {
        let scheduler = Scheduler::new(Arc::new(|_| {}));
        let (release, gate) = std::sync::mpsc::channel::<()>();
        let job = |work: Work| Job {
            id: "job".into(),
            kind: JobKind::PluginAction,
            changes: &[],
            work,
        };
        let (started, running) = std::sync::mpsc::channel();
        scheduler
            .submit(
                job(Box::new(move || {
                    let _ = started.send(());
                    let _ = gate.recv();
                    Ok(Value::Null)
                })),
                true,
            )
            .unwrap();
        running.recv().unwrap();
        for _ in 0..MAX_WAITING {
            scheduler
                .submit(job(Box::new(|| Ok(Value::Null))), true)
                .unwrap();
        }
        let refused = scheduler.submit(job(Box::new(|| Ok(Value::Null))), true);
        assert_eq!(refused.unwrap_err().message, "Too many requests");
        assert!(
            scheduler
                .submit(job(Box::new(|| Ok(Value::Null))), false)
                .is_ok()
        );
        drop(release);
        scheduler.wait_idle();
    }

    #[test]
    fn a_panicking_emit_keeps_the_write_pool_going() {
        let ran = Arc::new(Mutex::new(Vec::new()));
        let scheduler = Scheduler::new(Arc::new(|e| {
            if let ExtEvent::Job(j) = e
                && j.job_id == "bad"
                && j.state == JobState::Running
            {
                panic!("emit failed");
            }
        }));
        for id in ["bad", "good"] {
            let seen = Arc::clone(&ran);
            let job = Job {
                id: id.into(),
                kind: JobKind::PluginAction,
                changes: &[],
                work: Box::new(move || {
                    seen.lock().unwrap().push(id);
                    Ok(Value::Null)
                }),
            };
            scheduler.submit(job, true).unwrap();
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while *lock(&scheduler.pending.0) > 0 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(*lock(&scheduler.pending.0), 0, "a job stayed pending");
        assert_eq!(*ran.lock().unwrap(), ["good"]);
        assert_eq!(lock(&scheduler.writes.state).workers, 0);
    }

    #[test]
    fn without_a_thread_a_job_is_refused_and_nothing_waits() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let scheduler =
            Scheduler::with_spawn(Arc::new(move |e| sink.lock().unwrap().push(e)), |_| {
                Err(std::io::Error::other("no threads"))
            });
        let ran = Arc::new(Mutex::new(false));
        let flag = Arc::clone(&ran);
        let refused = scheduler.submit(
            Job {
                id: "job-1".into(),
                kind: JobKind::McpList,
                changes: &[],
                work: Box::new(move || {
                    *flag.lock().unwrap() = true;
                    Ok(Value::Null)
                }),
            },
            false,
        );
        assert_eq!(refused.unwrap_err().message, NO_WORKER);
        scheduler.wait_idle();
        assert!(
            !*ran.lock().unwrap(),
            "the job never runs on the caller's thread"
        );
        let states: Vec<JobState> = events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                ExtEvent::Job(j) => Some(j.state.clone()),
                ExtEvent::Changed(_) => None,
            })
            .collect();
        assert_eq!(states, [JobState::Queued, JobState::Failed]);
        assert_eq!(lock(&scheduler.reads.state).workers, 0);
    }
}
