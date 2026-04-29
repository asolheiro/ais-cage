use rusqlite::{params, Connection};
use std::path::Path;
use std::str::FromStr;

use super::{
    metadata::{Project, ProjectId, ProjectStatus, Stack},
    ProjectError, Result,
};

/// Abre (ou cria) o banco SQLite no caminho fornecido e garante que o schema existe.
pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(SCHEMA)?;
    Ok(conn)
}

const SCHEMA: &str = "
PRAGMA journal_mode=WAL;

CREATE TABLE IF NOT EXISTS projects (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    goal            TEXT NOT NULL,
    stack           TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'active',
    path            TEXT NOT NULL,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL,
    tokens_consumed INTEGER NOT NULL DEFAULT 0
);
";

pub fn insert(conn: &Connection, project: &Project) -> Result<()> {
    conn.execute(
        "INSERT INTO projects (id, name, goal, stack, status, path, created_at, updated_at, tokens_consumed)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            project.id.as_str(),
            project.name,
            project.goal,
            project.stack.as_str(),
            project.status.to_string(),
            project.path.to_string_lossy(),
            project.created_at.to_rfc3339(),
            project.updated_at.to_rfc3339(),
            project.tokens_consumed,
        ],
    )?;
    Ok(())
}

pub fn find_by_id(conn: &Connection, id: &ProjectId) -> Result<Project> {
    let mut stmt = conn.prepare(
        "SELECT id, name, goal, stack, status, path, created_at, updated_at, tokens_consumed
         FROM projects WHERE id = ?1",
    )?;

    let project = stmt.query_row(params![id.as_str()], row_to_project)?;
    Ok(project)
}

pub fn list_all(conn: &Connection) -> Result<Vec<Project>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, goal, stack, status, path, created_at, updated_at, tokens_consumed
         FROM projects ORDER BY updated_at DESC",
    )?;

    let projects = stmt
        .query_map([], row_to_project)?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    Ok(projects)
}

pub fn update_status(conn: &Connection, id: &ProjectId, status: &ProjectStatus) -> Result<()> {
    let now = chrono::Utc::now().to_rfc3339();
    let updated = conn.execute(
        "UPDATE projects SET status = ?1, updated_at = ?2 WHERE id = ?3",
        params![status.to_string(), now, id.as_str()],
    )?;

    if updated == 0 {
        return Err(ProjectError::NotFound(id.clone()));
    }
    Ok(())
}

pub fn add_tokens(conn: &Connection, id: &ProjectId, tokens: u64) -> Result<()> {
    let now = chrono::Utc::now().to_rfc3339();
    let updated = conn.execute(
        "UPDATE projects SET tokens_consumed = tokens_consumed + ?1, updated_at = ?2 WHERE id = ?3",
        params![tokens, now, id.as_str()],
    )?;

    if updated == 0 {
        return Err(ProjectError::NotFound(id.clone()));
    }
    Ok(())
}

fn row_to_project(row: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
    let id_str: String = row.get(0)?;
    let path_str: String = row.get(5)?;
    let created_str: String = row.get(6)?;
    let updated_str: String = row.get(7)?;

    Ok(Project {
        id: ProjectId::from_str(&id_str).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
        })?,
        name: row.get(1)?,
        goal: row.get(2)?,
        stack: Stack::new(row.get::<_, String>(3)?),
        status: ProjectStatus::from_str(&row.get::<_, String>(4)?).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(
                4,
                rusqlite::types::Type::Text,
                Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
            )
        })?,
        path: std::path::PathBuf::from(path_str),
        created_at: chrono::DateTime::parse_from_rfc3339(&created_str)
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    6,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?,
        updated_at: chrono::DateTime::parse_from_rfc3339(&updated_str)
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    7,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?,
        tokens_consumed: row.get::<_, i64>(8)? as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn in_memory() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        conn
    }

    fn sample_project() -> Project {
        Project::new(
            "Teste",
            "Objetivo de teste",
            Stack::new("rust"),
            PathBuf::from("/tmp/teste"),
        )
    }

    #[test]
    fn insert_and_find_roundtrip() {
        let conn = in_memory();
        let p = sample_project();
        insert(&conn, &p).unwrap();

        let found = find_by_id(&conn, &p.id).unwrap();
        assert_eq!(found.id, p.id);
        assert_eq!(found.name, p.name);
        assert_eq!(found.stack.as_str(), p.stack.as_str());
        assert_eq!(found.status, ProjectStatus::Active);
    }

    #[test]
    fn find_nonexistent_returns_not_found() {
        let conn = in_memory();
        let id = ProjectId::new();
        let err = find_by_id(&conn, &id).unwrap_err();
        // rusqlite::Error::QueryReturnedNoRows é mapeado para ProjectError::Database
        assert!(matches!(err, ProjectError::Database(_)));
    }

    #[test]
    fn list_all_returns_all_projects() {
        let conn = in_memory();
        insert(&conn, &sample_project()).unwrap();
        insert(&conn, &sample_project()).unwrap();

        let projects = list_all(&conn).unwrap();
        assert_eq!(projects.len(), 2);
    }

    #[test]
    fn update_status_changes_status() {
        let conn = in_memory();
        let p = sample_project();
        insert(&conn, &p).unwrap();

        update_status(&conn, &p.id, &ProjectStatus::Paused).unwrap();

        let found = find_by_id(&conn, &p.id).unwrap();
        assert_eq!(found.status, ProjectStatus::Paused);
    }

    #[test]
    fn update_status_nonexistent_returns_not_found() {
        let conn = in_memory();
        let id = ProjectId::new();
        let err = update_status(&conn, &id, &ProjectStatus::Paused).unwrap_err();
        assert!(matches!(err, ProjectError::NotFound(_)));
    }

    #[test]
    fn add_tokens_accumulates() {
        let conn = in_memory();
        let p = sample_project();
        insert(&conn, &p).unwrap();

        add_tokens(&conn, &p.id, 100).unwrap();
        add_tokens(&conn, &p.id, 250).unwrap();

        let found = find_by_id(&conn, &p.id).unwrap();
        assert_eq!(found.tokens_consumed, 350);
    }

    #[test]
    fn list_all_empty_db() {
        let conn = in_memory();
        let projects = list_all(&conn).unwrap();
        assert!(projects.is_empty());
    }
}
