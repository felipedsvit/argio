use crate::DomainError;
use std::fmt;
use std::sync::Arc;

fn is_token(text: &str, max: usize, extra: &[u8]) -> bool {
    (1..=max).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || extra.contains(&b))
}

macro_rules! text_type {
    ($(#[$doc:meta])* $name:ident, $error:ident, $valid:expr) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Arc<str>);

        impl $name {
            /// O texto original.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<&str> for $name {
            type Error = DomainError;

            fn try_from(text: &str) -> Result<Self, DomainError> {
                let valid: fn(&str) -> bool = $valid;
                if valid(text) { Ok(Self(text.into())) } else { Err(DomainError::$error) }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

text_type!(
    /// Identidade estável de um componente.
    ComponentId,
    InvalidId,
    |t| is_token(t, 64, b"_-")
);
text_type!(
    /// Identidade estável de uma junção.
    JunctionId,
    InvalidId,
    |t| is_token(t, 64, b"_-")
);
text_type!(
    /// Identidade estável de um fio.
    WireId,
    InvalidId,
    |t| is_token(t, 64, b"_-")
);
text_type!(
    /// Nome de um terminal dentro de um tipo de componente, como `A1`.
    TerminalKey,
    InvalidTerminal,
    |t| is_token(t, 16, b"+_.-")
);
text_type!(
    /// Escolha de um componente ou de um fio, como a cor de uma lâmpada ou o tipo de condutor.
    ///
    /// O domínio aceita qualquer texto assim. O catálogo decide quais existem.
    Choice,
    InvalidChoice,
    |t| is_token(t, 32, b"_-")
);
text_type!(
    /// Texto visível de um componente, como `K1`.
    ///
    /// Tem de 1 a 64 caracteres, sem caracteres de controle e sem espaços nas pontas.
    Label,
    InvalidLabel,
    |t| {
        (1..=64).contains(&t.chars().count())
            && !t.chars().any(char::is_control)
            && t.trim().len() == t.len()
    }
);

text_type!(
    /// Número de exibição de um terminal, como `13` ou `A1`: o texto mostrado ao lado dele.
    ///
    /// Tem de 1 a 8 caracteres, sem caracteres de controle e sem espaços nas pontas. Não identifica
    /// o terminal: quem faz isso é o [`TerminalKey`] do catálogo.
    Designation,
    InvalidDesignation,
    |t| {
        (1..=8).contains(&t.chars().count())
            && !t.chars().any(char::is_control)
            && t.trim().len() == t.len()
    }
);

/// Chave do tipo de um componente, como `coil.relay`.
///
/// O domínio aceita qualquer texto. O catálogo decide se o tipo existe.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeKey(Arc<str>);

impl TypeKey {
    /// O texto original.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for TypeKey {
    fn from(text: &str) -> Self {
        Self(text.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_should_accept_only_the_file_format_pattern() {
        for ok in ["k1", "K1-selo_2", &"a".repeat(64)] {
            assert!(ComponentId::try_from(ok).is_ok(), "{ok}");
        }
        for bad in ["", "k 1", "k.1", "ação", &"a".repeat(65)] {
            assert_eq!(ComponentId::try_from(bad), Err(DomainError::InvalidId), "{bad}");
        }
    }

    #[test]
    fn label_should_count_characters_and_refuse_invisible_differences() {
        for ok in ["K1", "Partida do motor", &"ã".repeat(64)] {
            assert!(Label::try_from(ok).is_ok(), "{ok}");
        }
        for bad in ["", " ", "K1 ", "\u{a0}K1", "K\n1", &"ã".repeat(65)] {
            assert_eq!(Label::try_from(bad), Err(DomainError::InvalidLabel), "{bad:?}");
        }
    }

    #[test]
    fn designation_should_be_short_and_visible() {
        for ok in ["1", "13", "A1", "U1-2", &"ã".repeat(8)] {
            assert!(Designation::try_from(ok).is_ok(), "{ok}");
        }
        for bad in ["", " ", "1 ", "\u{a0}1", "1\n", &"ã".repeat(9)] {
            assert_eq!(Designation::try_from(bad), Err(DomainError::InvalidDesignation), "{bad:?}");
        }
    }

    #[test]
    fn terminal_should_accept_poles() {
        for ok in ["+", "-", "A1", "X2"] {
            assert!(TerminalKey::try_from(ok).is_ok(), "{ok}");
        }
        assert_eq!(TerminalKey::try_from("A 1"), Err(DomainError::InvalidTerminal));
    }
}
