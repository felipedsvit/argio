//! Os dados do carimbo da folha impressa. São texto livre e não mudam o desenho nem a simulação.

use crate::DomainError;
use std::collections::BTreeMap;

/// Maior texto de um campo do carimbo, em caracteres.
pub const MAX_TITLE_CHARS: usize = 96;

/// Um campo do carimbo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TitleField {
    /// Título do desenho.
    Title,
    /// Cliente ou empresa.
    Client,
    /// Número do desenho.
    Number,
    /// Quem desenhou o projeto.
    Designer,
    /// Responsável técnico.
    Responsible,
    /// Quem aprovou.
    Approver,
    /// Data, como a pessoa a escrever. O programa não conhece o fuso horário dela.
    Date,
    /// Revisão.
    Revision,
}

impl TitleField {
    /// Campos na ordem de apresentação.
    pub const ALL: [Self; 8] = [
        Self::Title,
        Self::Client,
        Self::Number,
        Self::Designer,
        Self::Responsible,
        Self::Approver,
        Self::Date,
        Self::Revision,
    ];

    /// Chave estável do campo para o arquivo.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Client => "client",
            Self::Number => "number",
            Self::Designer => "designer",
            Self::Responsible => "responsible",
            Self::Approver => "approver",
            Self::Date => "date",
            Self::Revision => "revision",
        }
    }

    /// Encontra um campo pela sua chave.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|field| field.key() == key)
    }
}

/// O carimbo de um projeto. Campo sem texto não existe.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TitleBlock(BTreeMap<TitleField, String>);

impl TitleBlock {
    /// O texto de um campo.
    #[must_use]
    pub fn get(&self, field: TitleField) -> Option<&str> {
        self.0.get(&field).map(String::as_str)
    }

    /// Campos preenchidos, em ordem.
    pub fn iter(&self) -> impl Iterator<Item = (TitleField, &str)> {
        self.0.iter().map(|(field, value)| (*field, value.as_str()))
    }

    /// Se nenhum campo está preenchido.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Altera um campo. Os espaços das pontas saem, e um texto vazio apaga o campo.
    ///
    /// # Errors
    ///
    /// Texto com caracteres de controle ou com mais de [`MAX_TITLE_CHARS`] caracteres.
    pub fn set(&mut self, field: TitleField, value: &str) -> Result<(), DomainError> {
        let value = value.trim();
        if value.chars().count() > MAX_TITLE_CHARS || value.chars().any(char::is_control) {
            return Err(DomainError::InvalidTitle);
        }
        if value.is_empty() {
            self.0.remove(&field);
        } else {
            self.0.insert(field, value.to_owned());
        }
        Ok(())
    }
}
