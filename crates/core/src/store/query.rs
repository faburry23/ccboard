//! Read-only SQL for scripts and user panes (PLAN 1.11): the database opened read-only,
//! only read-only statements, a row limit, and a time limit.

use std::path::Path;
use std::time::{Duration, Instant};

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, params_from_iter};
use serde::Serialize;
use serde_json::Value;

/// Rows returned when no limit is given.
pub const DEFAULT_LIMIT: usize = 50;
/// The most rows a query may return.
pub const MAX_LIMIT: usize = 1000;
/// A query is stopped after this long.
pub const TIME_LIMIT: Duration = Duration::from_secs(5);

/// A query's result.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Rows {
    /// The column names.
    pub columns: Vec<String>,
    /// The rows, each value as JSON.
    pub rows: Vec<Vec<Value>>,
}

/// Why a query was refused or failed.
#[derive(Debug)]
pub enum QueryError {
    /// The statement could change the database.
    NotReadOnly,
    /// It ran longer than [`TIME_LIMIT`].
    TooSlow,
    /// SQLite said no.
    Sql(rusqlite::Error),
}

impl std::fmt::Display for QueryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotReadOnly => write!(
                f,
                "only read-only statements (SELECT, WITH ... SELECT) are allowed"
            ),
            Self::TooSlow => write!(
                f,
                "the query was stopped after {} seconds",
                TIME_LIMIT.as_secs()
            ),
            Self::Sql(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for QueryError {}

/// Open the database file read-only.
pub fn open_readonly(path: &Path) -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    Ok(conn)
}

fn json(v: ValueRef) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::from(i),
        ValueRef::Real(f) => Value::from(f),
        ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => Value::String(format!("<{} bytes>", b.len())),
    }
}

/// Run `sql` as `SELECT * FROM (<sql>) LIMIT n` with `params` bound in order. The
/// statement must be read-only; it is stopped after [`TIME_LIMIT`]; `limit` is capped
/// at [`MAX_LIMIT`].
pub fn query_readonly(
    conn: &mut Connection,
    sql: &str,
    params: &[String],
    limit: Option<usize>,
) -> Result<Rows, QueryError> {
    let inner = sql.trim().trim_end_matches(';').trim();
    let limit = limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT);
    // the statement as written must be read-only, not only the wrapper around it
    let readonly = conn.prepare(inner).map_err(QueryError::Sql)?.readonly();
    if !readonly {
        return Err(QueryError::NotReadOnly);
    }
    let wrapped = format!("SELECT * FROM ({inner}) LIMIT {limit}");
    let start = Instant::now();
    conn.progress_handler(10_000, Some(move || start.elapsed() > TIME_LIMIT))
        .map_err(QueryError::Sql)?;
    let result = run(conn, &wrapped, params);
    conn.progress_handler(10_000, None::<fn() -> bool>)
        .map_err(QueryError::Sql)?;
    match result {
        Err(QueryError::Sql(e))
            if start.elapsed() > TIME_LIMIT
                && e.sqlite_error_code() == Some(rusqlite::ErrorCode::OperationInterrupted) =>
        {
            Err(QueryError::TooSlow)
        }
        other => other,
    }
}

fn run(conn: &Connection, sql: &str, params: &[String]) -> Result<Rows, QueryError> {
    let mut stmt = conn.prepare(sql).map_err(QueryError::Sql)?;
    if !stmt.readonly() {
        return Err(QueryError::NotReadOnly);
    }
    let columns: Vec<String> = stmt.column_names().map(|c| c.to_string()).collect();
    let n = columns.len();
    let mut rows = Vec::new();
    let mut found = stmt
        .query(params_from_iter(params))
        .map_err(QueryError::Sql)?;
    while let Some(row) = found.next().map_err(QueryError::Sql)? {
        rows.push(
            (0..n)
                .map(|i| row.get_ref(i).map(json).unwrap_or(Value::Null))
                .collect(),
        );
    }
    Ok(Rows { columns, rows })
}
