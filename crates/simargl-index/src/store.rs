use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use crate::session::SessionMeta;

const MAX_FTS_ROWS: i64 = 20_000;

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
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRow {
    pub id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub cwd: Option<String>,
    pub git_branch: Option<String>,
    pub updated_ms: Option<i64>,
    pub user_messages: u32,
    pub child_count: u32,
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
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    parent_id TEXT,
    provider TEXT NOT NULL,
    file TEXT NOT NULL,
    cwd TEXT,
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
    s.user_messages, (SELECT COUNT(*) FROM sessions c WHERE c.parent_id = s.id)";

fn row_of(r: &rusqlite::Row<'_>) -> rusqlite::Result<SessionRow> {
    Ok(SessionRow {
        id: r.get(0)?,
        parent_id: r.get(1)?,
        title: r.get(2)?,
        cwd: r.get(3)?,
        git_branch: r.get(4)?,
        updated_ms: r.get(5)?,
        user_messages: r.get(6)?,
        child_count: r.get(7)?,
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

impl Store {
    pub const SCHEMA_VERSION: u32 = 1;

    pub fn open(path: &Path) -> Result<Store> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Store> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Store> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.execute_batch(SCHEMA)?;
        let store = Store { conn };
        let current = store.meta_value("schema_version")?;
        if current.as_deref() != Some(&Self::SCHEMA_VERSION.to_string()) {
            store.set_meta_value("schema_version", &Self::SCHEMA_VERSION.to_string())?;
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
            "INSERT OR REPLACE INTO sessions(id, parent_id, provider, file, cwd, git_branch, \
             title, first_prompt, started_ms, updated_ms, model, input_tokens, output_tokens, \
             files, user_messages, malformed_lines) \
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)",
            params![
                meta.id,
                meta.parent_id,
                meta.provider,
                file,
                meta.cwd,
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
                "SELECT id, parent_id, provider, file, cwd, git_branch, title, first_prompt, \
                 started_ms, updated_ms, model, input_tokens, output_tokens, files, \
                 user_messages, malformed_lines FROM sessions WHERE id = ?1",
                [id],
                |r| {
                    let files: String = r.get(13)?;
                    Ok((
                        SessionMeta {
                            id: r.get(0)?,
                            parent_id: r.get(1)?,
                            provider: r.get(2)?,
                            file: r.get::<_, String>(3)?.into(),
                            cwd: r.get(4)?,
                            git_branch: r.get(5)?,
                            title: r.get(6)?,
                            first_prompt: r.get(7)?,
                            started_ms: r.get(8)?,
                            updated_ms: r.get(9)?,
                            model: r.get(10)?,
                            input_tokens: r.get::<_, i64>(11)? as u64,
                            output_tokens: r.get::<_, i64>(12)? as u64,
                            files: BTreeSet::new(),
                            user_messages: r.get(14)?,
                            malformed_lines: r.get(15)?,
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
             AND (?1 IS NULL OR s.cwd = ?1) \
             ORDER BY s.updated_ms IS NULL, s.updated_ms DESC, s.id LIMIT ?2 OFFSET ?3"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![q.repo, q.limit, q.offset], row_of)?;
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
        let rows = stmt.query_map([parent_id], row_of)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn row(&self, id: &str) -> Result<Option<SessionRow>> {
        let sql = format!("SELECT {ROW_COLUMNS} FROM sessions s WHERE s.id = ?1");
        Ok(self.conn.query_row(&sql, [id], row_of).optional()?)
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
        tx.execute_batch(
            "DELETE FROM docs; DELETE FROM sessions; DELETE FROM files; \
             INSERT INTO fts(fts) VALUES ('delete-all');",
        )?;
        tx.commit()?;
        Ok(())
    }
}
