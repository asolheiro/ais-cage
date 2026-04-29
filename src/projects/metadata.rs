use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

/// Identificador único e opaco de um projeto.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProjectId(Uuid);

impl ProjectId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub fn as_str(&self) -> String {
        self.0.to_string()
    }
}

impl Default for ProjectId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for ProjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for ProjectId {
    type Err = uuid::Error;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectStatus {
    Active,
    Paused,
    Archived,
}

impl fmt::Display for ProjectStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Active => write!(f, "active"),
            Self::Paused => write!(f, "paused"),
            Self::Archived => write!(f, "archived"),
        }
    }
}

impl std::str::FromStr for ProjectStatus {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "active" => Ok(Self::Active),
            "paused" => Ok(Self::Paused),
            "archived" => Ok(Self::Archived),
            other => Err(format!("status desconhecido: {other}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stack(String);

impl Stack {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Stack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Metadados persistidos de um projeto.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub goal: String,
    pub stack: Stack,
    pub status: ProjectStatus,
    pub path: std::path::PathBuf,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub tokens_consumed: u64,
}

impl Project {
    pub fn new(
        name: impl Into<String>,
        goal: impl Into<String>,
        stack: Stack,
        path: std::path::PathBuf,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: ProjectId::new(),
            name: name.into(),
            goal: goal.into(),
            stack,
            status: ProjectStatus::Active,
            path,
            created_at: now,
            updated_at: now,
            tokens_consumed: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn project_id_roundtrip() {
        let id = ProjectId::new();
        let s = id.as_str();
        let parsed = ProjectId::from_str(&s).expect("parse falhou");
        assert_eq!(id, parsed);
    }

    #[test]
    fn project_id_display_is_uuid_format() {
        let id = ProjectId::new();
        let s = id.to_string();
        // UUID v4: 8-4-4-4-12 hex chars
        assert_eq!(s.len(), 36);
        assert_eq!(s.chars().filter(|&c| c == '-').count(), 4);
    }

    #[test]
    fn project_status_roundtrip() {
        for status in [
            ProjectStatus::Active,
            ProjectStatus::Paused,
            ProjectStatus::Archived,
        ] {
            let s = status.to_string();
            let parsed = ProjectStatus::from_str(&s).expect("parse falhou");
            assert_eq!(status, parsed);
        }
    }

    #[test]
    fn project_status_unknown_returns_error() {
        assert!(ProjectStatus::from_str("unknown").is_err());
    }

    #[test]
    fn new_project_defaults() {
        let path = std::path::PathBuf::from("/tmp/test");
        let project = Project::new("meu projeto", "objetivo", Stack::new("rust"), path.clone());

        assert_eq!(project.name, "meu projeto");
        assert_eq!(project.status, ProjectStatus::Active);
        assert_eq!(project.tokens_consumed, 0);
        assert_eq!(project.path, path);
        assert_eq!(project.created_at, project.updated_at);
    }

    #[test]
    fn stack_display() {
        let stack = Stack::new("rust");
        assert_eq!(stack.to_string(), "rust");
        assert_eq!(stack.as_str(), "rust");
    }
}
