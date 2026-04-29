use serde::{Deserialize, Serialize};

use super::ProjectError;

/// Um campo do formulário de startup de novo projeto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateField {
    pub key: String,
    pub label_en: String,
    pub label_pt: String,
    pub value: String,
}

impl TemplateField {
    pub fn new(
        key: impl Into<String>,
        label_en: impl Into<String>,
        label_pt: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            label_en: label_en.into(),
            label_pt: label_pt.into(),
            value: String::new(),
        }
    }
}

/// Template que alimenta o CLAUDE.md gerado no início de cada projeto.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitTemplate {
    pub name: String,
    pub fields: Vec<TemplateField>,
}

impl InitTemplate {
    pub fn default_template() -> Self {
        Self {
            name: "default".into(),
            fields: vec![
                TemplateField::new("project_name", "Project name", "Nome do projeto"),
                TemplateField::new(
                    "goal",
                    "Main goal (1-3 sentences)",
                    "Objetivo principal (1–3 frases)",
                ),
                TemplateField::new("stack", "Stack / language", "Stack / linguagem"),
                TemplateField::new(
                    "conventions",
                    "Constraints and conventions",
                    "Restrições e convenções",
                ),
                TemplateField::new(
                    "entry_point",
                    "Starting point (zero / existing repo)",
                    "Ponto de partida (zero / repositório existente)",
                ),
                TemplateField::new(
                    "external_tools",
                    "External tools (APIs, DBs, services)",
                    "Ferramentas externas (APIs, bancos, serviços)",
                ),
            ],
        }
    }

    pub fn field_mut(&mut self, key: &str) -> Option<&mut TemplateField> {
        self.fields.iter_mut().find(|f| f.key == key)
    }

    /// Renderiza o CLAUDE.md a partir dos valores preenchidos no template.
    pub fn render_claude_md(&self) -> Result<String, ProjectError> {
        let get = |key: &str| -> &str {
            self.fields
                .iter()
                .find(|f| f.key == key)
                .map(|f| f.value.as_str())
                .unwrap_or("")
        };

        let project_name = get("project_name");
        if project_name.is_empty() {
            return Err(ProjectError::InvalidTemplate(
                "campo 'project_name' é obrigatório".into(),
            ));
        }

        let now = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let entry_point = get("entry_point");

        Ok(format!(
            "# {project_name}\n\n\
             ## Objetivo\n{goal}\n\n\
             ## Stack\n{stack}\n\n\
             ## Convenções\n{conventions}\n\n\
             ## Contexto externo\n{external_tools}\n\n\
             ## Estado atual\n\
             Projeto iniciado em {now}. Ponto de partida: {entry_point}.\n",
            project_name = project_name,
            goal = get("goal"),
            stack = get("stack"),
            conventions = get("conventions"),
            external_tools = get("external_tools"),
            entry_point = entry_point,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled_template() -> InitTemplate {
        let mut t = InitTemplate::default_template();
        t.field_mut("project_name").unwrap().value = "MeuApp".into();
        t.field_mut("goal").unwrap().value = "Fazer X de forma Y.".into();
        t.field_mut("stack").unwrap().value = "Rust + SQLite".into();
        t.field_mut("conventions").unwrap().value = "clippy --deny warnings".into();
        t.field_mut("entry_point").unwrap().value = "zero".into();
        t.field_mut("external_tools").unwrap().value = "GitHub API".into();
        t
    }

    #[test]
    fn default_template_has_six_fields() {
        let t = InitTemplate::default_template();
        assert_eq!(t.fields.len(), 6);
    }

    #[test]
    fn render_contains_project_name() {
        let t = filled_template();
        let md = t.render_claude_md().unwrap();
        assert!(
            md.contains("# MeuApp"),
            "deve conter o nome do projeto como heading"
        );
    }

    #[test]
    fn render_contains_all_sections() {
        let t = filled_template();
        let md = t.render_claude_md().unwrap();
        for section in [
            "## Objetivo",
            "## Stack",
            "## Convenções",
            "## Contexto externo",
            "## Estado atual",
        ] {
            assert!(md.contains(section), "seção ausente: {section}");
        }
    }

    #[test]
    fn render_fails_without_project_name() {
        let t = InitTemplate::default_template(); // campos vazios
        let err = t.render_claude_md().unwrap_err();
        assert!(matches!(err, ProjectError::InvalidTemplate(_)));
    }

    #[test]
    fn field_mut_returns_none_for_unknown_key() {
        let mut t = InitTemplate::default_template();
        assert!(t.field_mut("nao_existe").is_none());
    }

    #[test]
    fn field_mut_allows_setting_value() {
        let mut t = InitTemplate::default_template();
        t.field_mut("goal").unwrap().value = "novo objetivo".into();
        assert_eq!(t.field_mut("goal").unwrap().value, "novo objetivo");
    }
}
