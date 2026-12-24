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

/// Runs jobs in submit order: writes one at a time, reads at most [`MAX_READERS`] at once.
pub(crate) struct Scheduler {
    emit: Emit,
    writes: Arc<Pool>,
    reads: Arc<Pool>,
    pending: Arc<(Mutex<usize>, Condvar)>,
}

impl Scheduler {
    pub fn new(emit: Emit) -> Scheduler {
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
        (self.emit)(ExtEvent::Job(event(&job.id, job.kind, JobState::Queued)));
        state.waiting.push_back(job);
        if state.workers < pool.limit {
            state.workers += 1;
            drop(state);
            self.spawn_worker(Arc::clone(pool));
        }
        Ok(())
    }

    fn spawn_worker(&self, pool: Arc<Pool>) {
        let (emit, pending) = (Arc::clone(&self.emit), Arc::clone(&self.pending));
        let fallback = Arc::clone(&pool);
        let spawned = std::thread::Builder::new()
            .name("peroun-ext-job".into())
            .spawn(move || drain(&pool, &emit, &pending));
        if spawned.is_err() {
            // Without a thread the queued job could never finish, so this one runs it.
            drain(&fallback, &self.emit, &self.pending);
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
        run(job, emit);
        let (count, idle) = pending;
        let mut count = lock(count);
        *count -= 1;
        if *count == 0 {
            idle.notify_all();
        }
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
}
