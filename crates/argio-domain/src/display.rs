//! Anotações do esquema, independentes do comportamento elétrico.

use crate::DomainError;
use std::collections::BTreeMap;

/// Campo de exibição com unidade e sintaxe próprias.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DisplayField {
    /// Tensão em V.
    Voltage,
    /// Frequência em Hz.
    Frequency,
    /// Potência em W ou kW.
    Power,
    /// Corrente em A.
    Current,
    /// Número inteiro de polos.
    Poles,
    /// Curva de proteção.
    Curve,
    /// Faixa de ajuste em A.
    Adjustment,
    /// Distância de detecção em mm.
    Distance,
    /// Observação livre.
    Note,
}

impl DisplayField {
    /// Campos na ordem de apresentação.
    pub const ALL: [Self; 9] = [
        Self::Voltage,
        Self::Frequency,
        Self::Power,
        Self::Current,
        Self::Poles,
        Self::Curve,
        Self::Adjustment,
        Self::Distance,
        Self::Note,
    ];

    /// Chave estável do campo para o arquivo e as ferramentas.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Voltage => "voltage",
            Self::Frequency => "frequency",
            Self::Power => "power",
            Self::Current => "current",
            Self::Poles => "poles",
            Self::Curve => "curve",
            Self::Adjustment => "adjustment",
            Self::Distance => "distance",
            Self::Note => "note",
        }
    }

    /// Encontra um campo pela sua chave estável.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|field| field.key() == key)
    }

    /// Unidades aceitas, ou vazio para campos sem unidade.
    #[must_use]
    pub const fn units(self) -> &'static [&'static str] {
        match self {
            Self::Voltage => &["V"],
            Self::Frequency => &["Hz"],
            Self::Power => &["W", "kW"],
            Self::Current | Self::Adjustment => &["A"],
            Self::Distance => &["mm"],
            Self::Poles | Self::Curve | Self::Note => &[],
        }
    }

    fn normalize(self, value: &str) -> Option<String> {
        let value = value.trim();
        match self {
            Self::Poles => value.parse::<u16>().ok().filter(|n| *n > 0).map(|n| n.to_string()),
            Self::Curve | Self::Note => {
                let multiline = self == Self::Note;
                let limit = if multiline { 512 } else { 24 };
                (!value.is_empty()
                    && value.chars().count() <= limit
                    && value.chars().all(|c| !c.is_control() || (multiline && c == '\n')))
                .then(|| value.to_owned())
            }
            Self::Voltage
            | Self::Frequency
            | Self::Power
            | Self::Current
            | Self::Distance
            | Self::Adjustment => {
                let (amount, unit) = value.rsplit_once(' ')?;
                if !self.units().contains(&unit) {
                    return None;
                }
                if self == Self::Adjustment {
                    let (left, right) = amount.split_once("..")?;
                    let (low, high) = (decimal(left)?, decimal(right)?);
                    return (low <= high)
                        .then(|| format!("{}..{} {unit}", shown(low), shown(high)));
                }
                let amount = decimal(amount)?;
                (amount > 0 || self == Self::Distance).then(|| format!("{} {unit}", shown(amount)))
            }
        }
    }
}

fn decimal(text: &str) -> Option<u64> {
    let (whole, fraction) = text.trim().split_once(['.', ',']).unwrap_or((text.trim(), ""));
    let digits = |part: &str| part.bytes().all(|c| c.is_ascii_digit());
    if whole.is_empty() || fraction.len() > 3 || !digits(whole) || !digits(fraction) {
        return None;
    }
    let sub = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<u64>().ok()? * 10_u64.pow(u32::try_from(3 - fraction.len()).ok()?)
    };
    whole.parse::<u64>().ok()?.checked_mul(1000)?.checked_add(sub)
}

fn shown(value: u64) -> String {
    let (whole, sub) = (value / 1000, value % 1000);
    if sub == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{sub:03}").trim_end_matches('0').to_owned()
    }
}

/// Valores normalizados de um componente. O catálogo determina os campos aplicáveis.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DisplayValues(BTreeMap<DisplayField, String>);

impl DisplayValues {
    /// Lê a anotação de um campo.
    #[must_use]
    pub fn get(&self, field: DisplayField) -> Option<&str> {
        self.0.get(&field).map(String::as_str)
    }

    /// Valores presentes, em ordem de campo.
    pub fn iter(&self) -> impl Iterator<Item = (DisplayField, &str)> {
        self.0.iter().map(|(field, value)| (*field, value.as_str()))
    }

    /// Altera um campo ou o remove com `None`.
    ///
    /// # Errors
    ///
    /// A unidade, sintaxe ou faixa é inválida para o campo.
    pub fn set(&mut self, field: DisplayField, value: Option<&str>) -> Result<(), DomainError> {
        if let Some(value) = value {
            let value = field.normalize(value).ok_or(DomainError::InvalidDisplayValue)?;
            self.0.insert(field, value);
        } else {
            self.0.remove(&field);
        }
        Ok(())
    }

    /// Conserva só os campos aceitos pelo novo tipo.
    pub fn retain(&mut self, accepts: impl Fn(DisplayField) -> bool) {
        self.0.retain(|field, _| accepts(*field));
    }
}
