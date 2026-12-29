use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::session::{AGENT, SessionMeta};
use crate::source::{ListedSession, is_plain_local_folder};

const MAX_FTS_ROWS: i64 = 20_000;
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileState {
    pub offset: u64,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListQuery {
    pub repo: Option<String>,
    pub limit: u32,
    pub offset: u32,
    /// Only this agent's sessions.
    #[serde(default)]
    pub agent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRow {
    pub id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub cwd: Option<String>,
    /// The folder the session started in, where the agent looks for it when resuming.
    pub project_cwd: Option<String>,
    pub git_branch: Option<String>,
    pub updated_ms: Option<i64>,
    pub user_messages: u32,
    pub child_count: u32,
    pub agent: String,
    /// The id the agent knows the session by.
    pub agent_session_id: String,
    /// Known from the agent's own list, with no transcript file here.
    pub listed: bool,
    /// The connection whose projects folder holds the transcript.
    pub connection: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchField {
    Title,
    Prompt,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub session: SessionRow,
    pub matched_in: MatchField,
    pub via_child: Option<String>,
}

#[derive(Debug)]
pub struct Store {
    conn: Connection,
    roots: Vec<(String, PathBuf)>,
}

/// The connection of a session no other root holds: the owner's own settings.
pub const OWN_CONNECTION: &str = "inherit";

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    parent_id TEXT,
    agent TEXT NOT NULL,
    file TEXT NOT NULL,
    cwd TEXT,
    project_cwd TEXT,
    git_branch TEXT,
    title TEXT NOT NULL,
    first_prompt TEXT,
    started_ms INTEGER,
    updated_ms INTEGER,
    model TEXT,
    input_tokens INTEGER NOT NULL,
    output_tokens INTEGER NOT NULL,
    files TEXT NOT NULL,
    user_messages INTEGER NOT NULL,
    malformed_lines INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS sessions_parent ON sessions(parent_id);
CREATE INDEX IF NOT EXISTS sessions_file ON sessions(file);
CREATE INDEX IF NOT EXISTS sessions_cwd ON sessions(cwd, updated_ms);
CREATE TABLE IF NOT EXISTS files (
    path TEXT PRIMARY KEY,
    offset INTEGER NOT NULL,
    size INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS docs (
    id INTEGER PRIMARY KEY,
    sid TEXT NOT NULL,
    field INTEGER NOT NULL,
    text TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS docs_sid ON docs(sid, field);
CREATE VIRTUAL TABLE IF NOT EXISTS fts USING fts5(text, content='docs', content_rowid='id');
CREATE TRIGGER IF NOT EXISTS docs_ai AFTER INSERT ON docs BEGIN
    INSERT INTO fts(rowid, text) VALUES (new.id, new.text);
END;
CREATE TRIGGER IF NOT EXISTS docs_ad AFTER DELETE ON docs BEGIN
    INSERT INTO fts(fts, rowid, text) VALUES ('delete', old.id, old.text);
END;
";

const TITLE: i64 = 0;
const PROMPT: i64 = 1;
const FILE: i64 = 2;

const ROW_COLUMNS: &str = "s.id, s.parent_id, s.title, s.cwd, s.git_branch, s.updated_ms, \
    s.user_messages, (SELECT COUNT(*) FROM sessions c WHERE c.parent_id = s.id), s.project_cwd, \
    s.agent, substr(s.file, 1, length('listed:')) = 'listed:', s.file";

/// The most rows one agent's listing keeps.
pub const MAX_LISTED_PER_AGENT: usize = 5_000;

const LISTED_PREFIX: &str = "listed:";
const UNTITLED: &str = "(untitled)";
const MAX_LISTED_SESSION_ID_CHARS: usize = 128;
const MAX_LISTED_TITLE_CHARS: usize = 500;
const MAX_PATH_CHARS: usize = 4_096;

fn valid_listed_agent(agent: &str) -> bool {
    !agent.is_empty()
        && agent != AGENT
        && agent
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// The protocol's session id pattern, `^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$`.
fn valid_listed_session_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    bytes.first().is_some_and(u8::is_ascii_alphanumeric)
        && bytes.len() <= MAX_LISTED_SESSION_ID_CHARS
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'))
}

impl ListedSession {
    /// Whether `replace_listed` keeps this row: a protocol session id and a plain local folder.
    pub fn is_storable(&self) -> bool {
        valid_listed_session_id(&self.session_id)
            && self.cwd.chars().count() <= MAX_PATH_CHARS
            && is_plain_local_folder(&self.cwd)
    }
}

fn listed_title(title: Option<&str>) -> String {
    match title.filter(|t| !t.trim().is_empty()) {
        Some(t) => t.chars().take(MAX_LISTED_TITLE_CHARS).collect(),
        None => UNTITLED.to_string(),
    }
}

/// The id the agent knows: a listed row's id after its `acp:<agent>:` prefix.
fn agent_session_id(id: &str, agent: &str, listed: bool) -> String {
    let prefix = format!("acp:{agent}:");
    match id.strip_prefix(&prefix) {
        Some(rest) if listed => rest.to_string(),
        _ => id.to_string(),
    }
}

fn row_of(r: &rusqlite::Row<'_>, roots: &[(String, PathBuf)]) -> rusqlite::Result<SessionRow> {
    let id: String = r.get(0)?;
    let agent: String = r.get(9)?;
    let listed: bool = r.get(10)?;
    let file: String = r.get(11)?;
    let connection = roots
        .iter()
        .find(|(_, root)| !listed && Path::new(&file).starts_with(root))
        .map_or(OWN_CONNECTION, |(id, _)| id.as_str())
        .to_string();
    Ok(SessionRow {
        connection,
        agent_session_id: agent_session_id(&id, &agent, listed),
        agent,
        listed,
        id,
        parent_id: r.get(1)?,
        title: r.get(2)?,
        cwd: r.get(3)?,
        git_branch: r.get(4)?,
        updated_ms: r.get(5)?,
        user_messages: r.get(6)?,
        child_count: r.get(7)?,
        project_cwd: r.get(8)?,
    })
}

fn path_key(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

// Every term is a quoted phrase so user text can never be parsed as FTS5 syntax.
fn fts_query(text: &str) -> Option<String> {
    let terms: Vec<&str> = text.split_whitespace().collect();
    let last = terms.len().checked_sub(1)?;
    let parts: Vec<String> = terms
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let quoted = format!("\"{}\"", t.replace('"', "\"\""));
            if i == last {
                format!("{quoted}*")
            } else {
                quoted
            }
        })
        .collect();
    Some(parts.join(" "))
}

fn field_of(v: i64) -> MatchField {
    match v {
        TITLE => MatchField::Title,
        PROMPT => MatchField::Prompt,
        _ => MatchField::File,
    }
}

#[derive(Debug)]
struct SchemaMismatch {
    found: String,
    expected: String,
}

impl std::fmt::Display for SchemaMismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "index schema version {}, expected {}",
            self.found, self.expected
        )
    }
}

impl std::error::Error for SchemaMismatch {}

#[derive(Debug)]
struct IndexCorrupt(String);

impl std::fmt::Display for IndexCorrupt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "index failed its integrity check: {}", self.0)
    }
}

impl std::error::Error for IndexCorrupt {}

fn needs_rebuild(e: &anyhow::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    e.is::<SchemaMismatch>()
        || e.is::<IndexCorrupt>()
        || e.downcast_ref::<rusqlite::Error>()
            .is_some_and(|e| matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase)))
}

fn db_files(path: &Path) -> Vec<PathBuf> {
    let mut files = vec![path.to_path_buf()];
    for suffix in ["-wal", "-shm"] {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        files.push(PathBuf::from(name));
    }
    files
}

fn remove_db_files(path: &Path) -> Result<()> {
    // The main file goes last so a crash never leaves an orphan journal beside a new db.
    for file in db_files(path).into_iter().rev() {
        match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(unix)]
mod private {
    use std::fs::{OpenOptions, Permissions};
    use std::io;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    use std::path::Path;

    pub(super) fn create_file(path: &Path) -> io::Result<()> {
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(path)
            .map(drop)
    }

    pub(super) fn restrict_file(path: &Path) -> io::Result<()> {
        match std::fs::set_permissions(path, Permissions::from_mode(0o600)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

#[cfg(not(unix))]
mod private {
    use std::io;
    use std::path::Path;

    pub(super) fn create_file(_path: &Path) -> io::Result<()> {
        Ok(())
    }

    pub(super) fn restrict_file(_path: &Path) -> io::Result<()> {
        Ok(())
    }
}

impl Store {
    pub const SCHEMA_VERSION: u32 = 2;

    /// Fails when the file is not an index of this schema version.
    pub fn open(path: &Path) -> Result<Store> {
        Self::init(Connection::open(path)?)
    }

    /// The index is a cache, so a file that is corrupt or from another schema version is
    /// deleted and built again; any other open error (a lock, a permission) leaves the files
    /// alone. On Unix the files are readable by the owner only.
    pub fn open_or_rebuild(path: &Path) -> Result<Store> {
        let store = match private::create_file(path)
            .map_err(anyhow::Error::from)
            .and_then(|()| Self::open_checked(path))
        {
            Ok(store) => store,
            Err(e) if needs_rebuild(&e) => {
                remove_db_files(path)?;
                private::create_file(path)?;
                Self::open_checked(path)?
            }
            Err(e) => return Err(e),
        };
        for file in db_files(path) {
            private::restrict_file(&file)?;
        }
        Ok(store)
    }

    fn open_checked(path: &Path) -> Result<Store> {
        let store = Self::open(path)?;
        let verdict: String = store
            .conn
            .query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if verdict != "ok" {
            return Err(IndexCorrupt(verdict).into());
        }
        Ok(store)
    }

    /// Which connection each projects folder belongs to, for the rows' `connection`.
    pub fn set_connections(&mut self, roots: Vec<(String, PathBuf)>) {
        self.roots = roots;
    }

    pub fn open_in_memory() -> Result<Store> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Store> {
        conn.busy_timeout(BUSY_TIMEOUT)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        let expected = Self::SCHEMA_VERSION.to_string();
        // Before SCHEMA: an older layout would make its statements fail with a plain error.
        let has_meta: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'meta')",
            [],
            |r| r.get(0),
        )?;
        if has_meta {
            let found: Option<String> = conn
                .query_row(
                    "SELECT value FROM meta WHERE key = 'schema_version'",
                    [],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(v) = found.filter(|v| *v != expected) {
                return Err(SchemaMismatch { found: v, expected }.into());
            }
        }
        conn.execute_batch(SCHEMA)?;
        let store = Store {
            conn,
            roots: Vec::new(),
        };
        match store.meta_value("schema_version")? {
            None => store.set_meta_value("schema_version", &expected)?,
            Some(v) if v == expected => {}
            Some(v) => {
                return Err(SchemaMismatch { found: v, expected }.into());
            }
        }
        Ok(store)
    }

    fn meta_value(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    fn set_meta_value(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO meta(key, value) VALUES (?1, ?2)",
            [key, value],
        )?;
        Ok(())
    }

    pub fn parser_version(&self) -> Result<Option<u32>> {
        Ok(self
            .meta_value("parser_version")?
            .and_then(|v| v.parse().ok()))
    }

    pub fn set_parser_version(&self, v: u32) -> Result<()> {
        self.set_meta_value("parser_version", &v.to_string())
    }

    pub fn file_state(&self, path: &Path) -> Result<Option<FileState>> {
        Ok(self
            .conn
            .query_row(
                "SELECT offset, size FROM files WHERE path = ?1",
                [path_key(path)],
                |r| {
                    Ok(FileState {
                        offset: r.get::<_, i64>(0)? as u64,
                        size: r.get::<_, i64>(1)? as u64,
                    })
                },
            )
            .optional()?)
    }

    pub fn put_session(
        &mut self,
        meta: &SessionMeta,
        new_prompts: &[String],
        state: FileState,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        let file = path_key(&meta.file);
        let files_json = serde_json::to_string(&meta.files)?;
        tx.execute(
            "INSERT OR REPLACE INTO sessions(id, parent_id, agent, file, cwd, project_cwd, git_branch, \
             title, first_prompt, started_ms, updated_ms, model, input_tokens, output_tokens, \
             files, user_messages, malformed_lines) \
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)",
            params![
                meta.id,
                meta.parent_id,
                meta.agent,
                file,
                meta.cwd,
                meta.project_cwd,
                meta.git_branch,
                meta.title,
                meta.first_prompt,
                meta.started_ms,
                meta.updated_ms,
                meta.model,
                meta.input_tokens as i64,
                meta.output_tokens as i64,
                files_json,
                meta.user_messages,
                meta.malformed_lines,
            ],
        )?;
        tx.execute(
            "DELETE FROM docs WHERE sid = ?1 AND field IN (?2, ?3)",
            params![meta.id, TITLE, FILE],
        )?;
        let mut insert = tx.prepare("INSERT INTO docs(sid, field, text) VALUES (?1, ?2, ?3)")?;
        insert.execute(params![meta.id, TITLE, meta.title])?;
        if !meta.files.is_empty() {
            let joined = meta.files.iter().cloned().collect::<Vec<_>>().join("\n");
            insert.execute(params![meta.id, FILE, joined])?;
        }
        for p in new_prompts {
            insert.execute(params![meta.id, PROMPT, p])?;
        }
        drop(insert);
        tx.execute(
            "INSERT OR REPLACE INTO files(path, offset, size) VALUES (?1, ?2, ?3)",
            params![file, state.offset as i64, state.size as i64],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn remove_file(&mut self, path: &Path) -> Result<()> {
        let tx = self.conn.transaction()?;
        let key = path_key(path);
        let mut doomed: Vec<(String, String)> = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT id, file FROM sessions WHERE file = ?1 \
                 UNION SELECT c.id, c.file FROM sessions c \
                 JOIN sessions p ON c.parent_id = p.id WHERE p.file = ?1",
            )?;
            let rows = stmt.query_map([&key], |r| Ok((r.get(0)?, r.get(1)?)))?;
            for r in rows {
                doomed.push(r?);
            }
        }
        for (id, file) in &doomed {
            tx.execute("DELETE FROM docs WHERE sid = ?1", [id])?;
            tx.execute("DELETE FROM sessions WHERE id = ?1", [id])?;
            tx.execute("DELETE FROM files WHERE path = ?1", [file])?;
        }
        tx.execute("DELETE FROM files WHERE path = ?1", [&key])?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn tracked_files(&self) -> Result<Vec<PathBuf>> {
        let mut stmt = self.conn.prepare("SELECT path FROM files")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows
            .map(|p| p.map(PathBuf::from))
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn forget_session(&mut self, id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM files WHERE path IN (SELECT file FROM sessions WHERE id = ?1)",
            [id],
        )?;
        tx.execute("DELETE FROM docs WHERE sid = ?1", [id])?;
        tx.execute("DELETE FROM sessions WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<Option<SessionMeta>> {
        let row = self
            .conn
            .query_row(
                "SELECT id, parent_id, agent, file, cwd, project_cwd, git_branch, title, first_prompt, \
                 started_ms, updated_ms, model, input_tokens, output_tokens, files, \
                 user_messages, malformed_lines FROM sessions WHERE id = ?1",
                [id],
                |r| {
                    let files: String = r.get(14)?;
                    Ok((
                        SessionMeta {
                            id: r.get(0)?,
                            parent_id: r.get(1)?,
                            agent: r.get(2)?,
                            file: r.get::<_, String>(3)?.into(),
                            cwd: r.get(4)?,
                            project_cwd: r.get(5)?,
                            git_branch: r.get(6)?,
                            title: r.get(7)?,
                            first_prompt: r.get(8)?,
                            started_ms: r.get(9)?,
                            updated_ms: r.get(10)?,
                            model: r.get(11)?,
                            input_tokens: r.get::<_, i64>(12)? as u64,
                            output_tokens: r.get::<_, i64>(13)? as u64,
                            files: BTreeSet::new(),
                            user_messages: r.get(15)?,
                            malformed_lines: r.get(16)?,
                        },
                        files,
                    ))
                },
            )
            .optional()?;
        match row {
            None => Ok(None),
            Some((mut meta, files)) => {
                meta.files = serde_json::from_str(&files)?;
                Ok(Some(meta))
            }
        }
    }

    pub fn list(&self, q: &ListQuery) -> Result<Vec<SessionRow>> {
        let sql = format!(
            "SELECT {ROW_COLUMNS} FROM sessions s WHERE s.parent_id IS NULL \
             AND (?1 IS NULL OR s.cwd = ?1) AND (?4 IS NULL OR s.agent = ?4) \
             ORDER BY s.updated_ms IS NULL, s.updated_ms DESC, s.id LIMIT ?2 OFFSET ?3"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![q.repo, q.limit, q.offset, q.agent], |r| {
            row_of(r, &self.roots)
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Replaces `agent`'s listed rows with `rows`, answering how many it kept.
    pub fn replace_listed(&mut self, agent: &str, rows: &[ListedSession]) -> Result<usize> {
        if !valid_listed_agent(agent) {
            anyhow::bail!("not an agent whose sessions can be listed: {agent:?}");
        }
        let file = format!("{LISTED_PREFIX}{agent}");
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "DELETE FROM docs WHERE sid IN (SELECT id FROM sessions WHERE agent = ?1 AND file = ?2)",
            params![agent, file],
        )?;
        tx.execute(
            "DELETE FROM sessions WHERE agent = ?1 AND file = ?2",
            params![agent, file],
        )?;
        let mut inserted = 0;
        {
            let mut session = tx.prepare(
                "INSERT OR IGNORE INTO sessions(id, parent_id, agent, file, cwd, project_cwd, \
                 git_branch, title, first_prompt, started_ms, updated_ms, model, input_tokens, \
                 output_tokens, files, user_messages, malformed_lines) \
                 VALUES (?1, NULL, ?2, ?3, ?4, ?4, NULL, ?5, NULL, ?6, ?6, NULL, 0, 0, '[]', 0, 0)",
            )?;
            let mut doc = tx.prepare("INSERT INTO docs(sid, field, text) VALUES (?1, ?2, ?3)")?;
            for row in rows {
                if inserted == MAX_LISTED_PER_AGENT {
                    break;
                }
                if !row.is_storable() {
                    continue;
                }
                let id = format!("acp:{agent}:{}", row.session_id);
                let title = listed_title(row.title.as_deref());
                let changed =
                    session.execute(params![id, agent, file, row.cwd, title, row.updated_ms])?;
                if changed > 0 {
                    doc.execute(params![id, TITLE, title])?;
                    inserted += 1;
                }
            }
        }
        tx.commit()?;
        Ok(inserted)
    }

    pub fn project_cwds(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT project_cwd FROM sessions \
             WHERE parent_id IS NULL AND project_cwd IS NOT NULL AND project_cwd <> '' \
             GROUP BY project_cwd \
             ORDER BY MAX(updated_ms) IS NULL, MAX(updated_ms) DESC, project_cwd",
        )?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn count_sessions(&self) -> Result<u32> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM sessions WHERE parent_id IS NULL",
            [],
            |r| r.get(0),
        )?)
    }

    pub fn children(&self, parent_id: &str) -> Result<Vec<SessionRow>> {
        let sql = format!(
            "SELECT {ROW_COLUMNS} FROM sessions s WHERE s.parent_id = ?1 \
             ORDER BY s.updated_ms IS NULL, s.updated_ms DESC, s.id"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([parent_id], |r| row_of(r, &self.roots))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn row(&self, id: &str) -> Result<Option<SessionRow>> {
        let sql = format!("SELECT {ROW_COLUMNS} FROM sessions s WHERE s.id = ?1");
        Ok(self
            .conn
            .query_row(&sql, [id], |r| row_of(r, &self.roots))
            .optional()?)
    }

    pub fn search(&self, text: &str, limit: u32) -> Result<Vec<SearchHit>> {
        let Some(query) = fts_query(text) else {
            return Ok(Vec::new());
        };
        let mut stmt = self.conn.prepare(
            "SELECT d.sid, d.field, s.parent_id FROM fts \
             JOIN docs d ON d.id = fts.rowid JOIN sessions s ON s.id = d.sid \
             WHERE fts MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![query, MAX_FTS_ROWS], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?;

        struct Group {
            own: Option<i64>,
            child: Option<(String, i64)>,
        }
        let mut order: Vec<String> = Vec::new();
        let mut groups: HashMap<String, Group> = HashMap::new();
        for r in rows {
            let (sid, field, parent) = r?;
            let key = parent.clone().unwrap_or_else(|| sid.clone());
            let g = groups.entry(key.clone()).or_insert_with(|| {
                order.push(key);
                Group {
                    own: None,
                    child: None,
                }
            });
            if parent.is_none() {
                g.own = Some(g.own.map_or(field, |f| f.min(field)));
            } else {
                match &mut g.child {
                    Some((_, f)) if *f <= field => {}
                    Some((id, f)) if *id == sid => *f = field,
                    Some(_) => {}
                    None => g.child = Some((sid, field)),
                }
            }
        }

        let mut hits = Vec::new();
        for key in order {
            if hits.len() >= limit as usize {
                break;
            }
            let Some(g) = groups.remove(&key) else {
                continue;
            };
            let Some(session) = self.row(&key)? else {
                continue;
            };
            let (field, via_child) = match (g.own, g.child) {
                (Some(f), _) => (f, None),
                (None, Some((id, f))) => (f, Some(id)),
                (None, None) => continue,
            };
            hits.push(SearchHit {
                session,
                matched_in: field_of(field),
                via_child,
            });
        }
        Ok(hits)
    }

    pub fn clear(&mut self) -> Result<()> {
        let tx = self.conn.transaction()?;
        // Listed rows come from the agents, not from the files a new parser reads again.
        tx.execute_batch(
            "DELETE FROM docs WHERE sid NOT IN \
                 (SELECT id FROM sessions WHERE substr(file, 1, length('listed:')) = 'listed:'); \
             DELETE FROM sessions WHERE substr(file, 1, length('listed:')) <> 'listed:'; \
             DELETE FROM files;",
        )?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: &str) -> SessionMeta {
        SessionMeta {
            id: id.into(),
            title: "t".into(),
            file: PathBuf::from(format!("{id}.jsonl")),
            ..Default::default()
        }
    }

    fn state() -> FileState {
        FileState { offset: 1, size: 1 }
    }

    #[test]
    fn open_rejects_another_schema_version() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("index.db");
        Store::open(&db)
            .unwrap()
            .set_meta_value("schema_version", "0")
            .unwrap();
        let err = Store::open(&db).unwrap_err().to_string();
        assert!(err.contains("schema version 0"), "{err}");
    }

    #[test]
    fn rebuilds_on_schema_mismatch() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("index.db");
        {
            let mut store = Store::open_or_rebuild(&db).unwrap();
            store.put_session(&session("old"), &[], state()).unwrap();
            store.set_meta_value("schema_version", "999").unwrap();
        }
        let store = Store::open_or_rebuild(&db).unwrap();
        assert_eq!(store.get("old").unwrap(), None);
        assert_eq!(
            store.meta_value("schema_version").unwrap(),
            Some(Store::SCHEMA_VERSION.to_string())
        );
    }

    #[test]
    fn rebuilds_a_file_that_is_not_a_database() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("index.db");
        std::fs::write(&db, vec![0xA5u8; 8192]).unwrap();
        std::fs::write(dir.path().join("index.db-wal"), b"junk").unwrap();
        let mut store = Store::open_or_rebuild(&db).unwrap();
        store.put_session(&session("fresh"), &[], state()).unwrap();
        assert!(store.get("fresh").unwrap().is_some());
        drop(store);
        assert!(Store::open(&db).unwrap().get("fresh").unwrap().is_some());
    }

    #[test]
    fn keeps_a_healthy_index() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("index.db");
        Store::open_or_rebuild(&db)
            .unwrap()
            .put_session(&session("kept"), &[], state())
            .unwrap();
        let store = Store::open_or_rebuild(&db).unwrap();
        assert!(store.get("kept").unwrap().is_some());
    }

    #[test]
    fn reports_a_path_that_cannot_hold_an_index() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Store::open_or_rebuild(&dir.path().join("missing").join("index.db")).is_err());
    }

    #[test]
    fn connections_wait_for_a_busy_writer() {
        let store = Store::open_in_memory().unwrap();
        let ms: i64 = store
            .conn
            .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ms, 5000);
    }

    #[cfg(unix)]
    #[test]
    fn index_files_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("index.db");
        let mut store = Store::open_or_rebuild(&db).unwrap();
        store.put_session(&session("s"), &[], state()).unwrap();
        let second = Store::open_or_rebuild(&db).unwrap();
        for file in db_files(&db) {
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{}", file.display());
        }
        drop((store, second));
    }
    fn listed(id: &str, cwd: &str, title: Option<&str>) -> ListedSession {
        ListedSession {
            session_id: id.into(),
            cwd: cwd.into(),
            title: title.map(str::to_string),
            updated_ms: Some(1),
        }
    }

    #[test]
    fn listed_titles_are_cut() {
        let mut store = Store::open_in_memory().unwrap();
        let whole = "é".repeat(MAX_LISTED_TITLE_CHARS);
        let over = "é".repeat(MAX_LISTED_TITLE_CHARS + 1);
        let n = store
            .replace_listed(
                "beta-agent",
                &[
                    listed("s1", "/w", Some(&whole)),
                    listed("s2", "/w", Some(&over)),
                ],
            )
            .unwrap();
        assert_eq!(n, 2);
        let title_of = |id: &str| store.get(id).unwrap().unwrap().title;
        assert_eq!(title_of("acp:beta-agent:s1"), whole);
        assert_eq!(title_of("acp:beta-agent:s2"), whole);
    }

    #[test]
    fn listed_rows_skip_overlong_folders() {
        let mut store = Store::open_in_memory().unwrap();
        let fits = format!("/{}", "a".repeat(MAX_PATH_CHARS - 1));
        let over = format!("/{}", "a".repeat(MAX_PATH_CHARS));
        assert!(listed("s1", &fits, None).is_storable());
        assert!(!listed("s2", &over, None).is_storable());
        let n = store
            .replace_listed(
                "beta-agent",
                &[listed("s1", &fits, None), listed("s2", &over, None)],
            )
            .unwrap();
        assert_eq!(n, 1);
        assert!(store.get("acp:beta-agent:s2").unwrap().is_none());
    }
}
