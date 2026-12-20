//! A linha de comando: um texto curto que vira as operações de `argio edit` (ADR-029).
//!
//! O texto passa por [`argio_tools::edit`], como qualquer edição, em uma única etapa do histórico.
//! As palavras de cada comando vêm do catálogo de textos, nos três idiomas, e as dos três valem em
//! qualquer um deles.

use crate::i18n::Texts;
use argio_tools::Operation;

/// O que a linha de comando sabe fazer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Insert,
    Connect,
    Move,
    Rotate,
    Remove,
    Rename,
    Retype,
    Number,
    Disconnect,
    Color,
    Link,
    Arrange,
}

impl Verb {
    /// Todos os comandos, na ordem da ajuda.
    pub const ALL: [Self; 12] = [
        Self::Insert,
        Self::Connect,
        Self::Move,
        Self::Rotate,
        Self::Remove,
        Self::Rename,
        Self::Retype,
        Self::Number,
        Self::Disconnect,
        Self::Color,
        Self::Link,
        Self::Arrange,
    ];

    /// O nome nas chaves do catálogo de textos, como `insert`.
    pub fn key(self) -> String {
        format!("{self:?}").to_lowercase()
    }
}

/// Por que um texto não virou operações.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mistake {
    /// Não havia nada escrito.
    Empty,
    /// Pediu a lista dos comandos.
    Help,
    /// A primeira palavra não é um comando.
    Unknown(String),
    /// Faltam argumentos, ou sobram. O texto de uso diz como escrever.
    Usage(Verb),
    /// Um argumento deveria ser um número inteiro.
    Number(String),
}

/// Interpreta uma linha. Cada comando vira uma operação de `argio edit`.
///
/// # Errors
///
/// [`Mistake`] se a linha estiver vazia, começar por uma palavra desconhecida ou não tiver os
/// argumentos do comando.
pub fn parse(text: &str, texts: Texts) -> Result<Vec<Operation>, Mistake> {
    if text.trim() == "?" {
        return Err(Mistake::Help);
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let Some((first, args)) = words.split_first() else { return Err(Mistake::Empty) };
    let wanted = first.to_lowercase();
    let verb = Verb::ALL.into_iter().find(|verb| texts.command_words(*verb).contains(&wanted));
    let Some(verb) = verb else { return Err(Mistake::Unknown((*first).to_owned())) };
    let text = |at: usize| args.get(at).map(|word| (*word).to_owned());
    let need = |at: usize| text(at).ok_or(Mistake::Usage(verb));
    let exactly =
        |count: usize| if args.len() == count { Ok(()) } else { Err(Mistake::Usage(verb)) };
    // `-` desfaz a escolha, como `null` nas ferramentas.
    let optional = |word: String| (word != "-").then_some(word);
    let number = |word: &str| word.parse::<i32>().map_err(|_| Mistake::Number(word.to_owned()));
    let operation = match verb {
        Verb::Insert => {
            let kind = need(0)?;
            let rest = &args[1..];
            let (label, at) = match rest {
                [.., x, y]
                    if rest.len() <= 3 && x.parse::<i32>().is_ok() && y.parse::<i32>().is_ok() =>
                {
                    (rest.first().filter(|_| rest.len() > 2), Some([number(x)?, number(y)?]))
                }
                [label] => (Some(label), None),
                [] => (None, None),
                [..] => return Err(Mistake::Usage(verb)),
            };
            let label = label.map(|label| (*label).to_owned());
            Operation::Insert { kind, label, coil: None, color: None, at, rotation: None }
        }
        Verb::Connect => {
            let conductor = text(2);
            if args.len() > 3 {
                return Err(Mistake::Usage(verb));
            }
            Operation::Connect { from: need(0)?, to: need(1)?, conductor }
        }
        Verb::Move => {
            exactly(3)?;
            Operation::Move { component: need(0)?, at: [number(&need(1)?)?, number(&need(2)?)?] }
        }
        Verb::Rotate => {
            exactly(1)?;
            Operation::Rotate { component: need(0)? }
        }
        Verb::Remove => {
            exactly(1)?;
            Operation::Remove { component: need(0)? }
        }
        Verb::Rename => {
            exactly(2)?;
            Operation::Rename { component: need(0)?, label: need(1)? }
        }
        Verb::Retype => {
            exactly(2)?;
            Operation::Retype { component: need(0)?, to: need(1)? }
        }
        Verb::Number => {
            exactly(2)?;
            Operation::Number { terminal: need(0)?, number: optional(need(1)?) }
        }
        Verb::Disconnect => {
            exactly(1)?;
            Operation::Disconnect { terminal: need(0)? }
        }
        Verb::Color => {
            exactly(2)?;
            Operation::Color { component: need(0)?, color: optional(need(1)?) }
        }
        Verb::Link => {
            exactly(2)?;
            Operation::Link { contact: need(0)?, coil: optional(need(1)?) }
        }
        Verb::Arrange => {
            exactly(0)?;
            Operation::Arrange { components: None }
        }
    };
    Ok(vec![operation])
}

#[cfg(test)]
mod tests;
