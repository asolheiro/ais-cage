use crate::projects::{InitTemplate, TemplateField};

/// Etapa atual do wizard de criação de projeto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WizardStep {
    /// Usuário está preenchendo o campo com o índice dado.
    FillingField(usize),
    /// Todos os campos preenchidos; pronto para criar o projeto.
    Confirmed,
    /// Usuário cancelou o wizard.
    Cancelled,
}

/// Representa um campo do wizard com o valor sendo digitado pelo usuário.
#[derive(Debug, Clone)]
pub struct WizardField {
    pub key: String,
    pub label_pt: String,
    pub label_en: String,
    pub value: String,
    pub cursor: usize,
}

impl WizardField {
    pub fn from_template_field(f: &TemplateField) -> Self {
        Self {
            key: f.key.clone(),
            label_pt: f.label_pt.clone(),
            label_en: f.label_en.clone(),
            value: f.value.clone(),
            cursor: 0,
        }
    }

    /// Insere um caractere na posição do cursor.
    pub fn insert_char(&mut self, c: char) {
        self.value.insert(self.cursor, c);
        self.cursor += c.len_utf8();
    }

    /// Remove o caractere antes do cursor (backspace).
    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        // Encontra a fronteira do char anterior
        let mut new_cursor = self.cursor - 1;
        while !self.value.is_char_boundary(new_cursor) {
            new_cursor -= 1;
        }
        self.value.remove(new_cursor);
        self.cursor = new_cursor;
    }

    /// Move o cursor um char para a esquerda.
    pub fn move_left(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let mut pos = self.cursor - 1;
        while !self.value.is_char_boundary(pos) {
            pos -= 1;
        }
        self.cursor = pos;
    }

    /// Move o cursor um char para a direita.
    pub fn move_right(&mut self) {
        if self.cursor >= self.value.len() {
            return;
        }
        let mut pos = self.cursor + 1;
        while pos <= self.value.len() && !self.value.is_char_boundary(pos) {
            pos += 1;
        }
        self.cursor = pos;
    }
}

/// Estado completo do wizard de criação de projeto.
#[derive(Debug)]
pub struct WizardState {
    pub fields: Vec<WizardField>,
    pub step: WizardStep,
}

impl WizardState {
    pub fn new() -> Self {
        let template = InitTemplate::default_template();
        let fields = template
            .fields
            .iter()
            .map(WizardField::from_template_field)
            .collect();

        Self {
            fields,
            step: WizardStep::FillingField(0),
        }
    }

    pub fn current_field_index(&self) -> Option<usize> {
        match self.step {
            WizardStep::FillingField(i) => Some(i),
            _ => None,
        }
    }

    pub fn current_field(&self) -> Option<&WizardField> {
        self.current_field_index().and_then(|i| self.fields.get(i))
    }

    pub fn current_field_mut(&mut self) -> Option<&mut WizardField> {
        match self.step {
            WizardStep::FillingField(i) => self.fields.get_mut(i),
            _ => None,
        }
    }

    /// Avança para o próximo campo; se for o último, confirma o wizard.
    pub fn advance(&mut self) {
        if let WizardStep::FillingField(i) = self.step {
            let next = i + 1;
            if next >= self.fields.len() {
                self.step = WizardStep::Confirmed;
            } else {
                self.step = WizardStep::FillingField(next);
            }
        }
    }

    /// Volta para o campo anterior; no-op no primeiro campo.
    pub fn back(&mut self) {
        if let WizardStep::FillingField(i) = self.step {
            if i > 0 {
                self.step = WizardStep::FillingField(i - 1);
            }
        }
    }

    pub fn cancel(&mut self) {
        self.step = WizardStep::Cancelled;
    }

    pub fn is_done(&self) -> bool {
        matches!(self.step, WizardStep::Confirmed | WizardStep::Cancelled)
    }

    /// Constrói um `InitTemplate` com os valores preenchidos pelo usuário.
    pub fn into_template(self) -> InitTemplate {
        let mut template = InitTemplate::default_template();
        for wf in self.fields {
            if let Some(f) = template.field_mut(&wf.key) {
                f.value = wf.value;
            }
        }
        template
    }
}

impl Default for WizardState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wizard_starts_on_first_field() {
        let w = WizardState::new();
        assert_eq!(w.step, WizardStep::FillingField(0));
        assert_eq!(w.current_field_index(), Some(0));
    }

    #[test]
    fn advance_moves_through_fields() {
        let mut w = WizardState::new();
        let field_count = w.fields.len();
        for i in 0..field_count - 1 {
            assert_eq!(w.step, WizardStep::FillingField(i));
            w.advance();
        }
        // Último avanço confirma
        w.advance();
        assert_eq!(w.step, WizardStep::Confirmed);
    }

    #[test]
    fn back_does_nothing_on_first_field() {
        let mut w = WizardState::new();
        w.back();
        assert_eq!(w.step, WizardStep::FillingField(0));
    }

    #[test]
    fn back_returns_to_previous_field() {
        let mut w = WizardState::new();
        w.advance();
        assert_eq!(w.step, WizardStep::FillingField(1));
        w.back();
        assert_eq!(w.step, WizardStep::FillingField(0));
    }

    #[test]
    fn cancel_marks_cancelled() {
        let mut w = WizardState::new();
        w.cancel();
        assert_eq!(w.step, WizardStep::Cancelled);
        assert!(w.is_done());
    }

    #[test]
    fn confirmed_is_done() {
        let mut w = WizardState::new();
        let n = w.fields.len();
        for _ in 0..=n {
            w.advance();
        }
        assert!(w.is_done());
    }

    #[test]
    fn insert_char_and_backspace() {
        let mut f = WizardField::from_template_field(&InitTemplate::default_template().fields[0]);
        f.insert_char('A');
        f.insert_char('B');
        assert_eq!(f.value, "AB");
        assert_eq!(f.cursor, 2);
        f.backspace();
        assert_eq!(f.value, "A");
        assert_eq!(f.cursor, 1);
    }

    #[test]
    fn backspace_on_empty_is_noop() {
        let mut f = WizardField::from_template_field(&InitTemplate::default_template().fields[0]);
        f.backspace(); // não deve panic
        assert_eq!(f.value, "");
        assert_eq!(f.cursor, 0);
    }

    #[test]
    fn move_left_right_cursor() {
        let mut f = WizardField::from_template_field(&InitTemplate::default_template().fields[0]);
        f.insert_char('X');
        f.insert_char('Y');
        assert_eq!(f.cursor, 2);
        f.move_left();
        assert_eq!(f.cursor, 1);
        f.move_right();
        assert_eq!(f.cursor, 2);
    }

    #[test]
    fn move_left_at_start_is_noop() {
        let mut f = WizardField::from_template_field(&InitTemplate::default_template().fields[0]);
        f.move_left();
        assert_eq!(f.cursor, 0);
    }

    #[test]
    fn into_template_preserves_values() {
        let mut w = WizardState::new();
        w.current_field_mut().unwrap().value = "MeuApp".into();
        w.advance();
        w.current_field_mut().unwrap().value = "Fazer algo útil".into();

        let template = w.into_template();
        assert_eq!(
            template
                .fields
                .iter()
                .find(|f| f.key == "project_name")
                .unwrap()
                .value,
            "MeuApp"
        );
        assert_eq!(
            template
                .fields
                .iter()
                .find(|f| f.key == "goal")
                .unwrap()
                .value,
            "Fazer algo útil"
        );
    }
}
