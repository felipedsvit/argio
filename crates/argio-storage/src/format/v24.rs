//! Estruturas do arquivo na versão 24, que acrescentou o carimbo da folha. As entidades são as da
//! versão 21.

use super::v21::{self, FileComponent, FileJunction, FileWire};
use super::{CURRENT, ReadError};
use argio_domain::{Document, DomainError, TitleBlock, TitleField};
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File<'a> {
    #[serde(rename = "format")]
    _format: String,
    #[serde(rename = "version")]
    _version: u64,
    /// Ausente quando nenhum campo está preenchido.
    #[serde(default)]
    title_block: BTreeMap<String, String>,
    #[serde(borrow)]
    components: Vec<FileComponent<'a>>,
    #[serde(borrow)]
    junctions: Vec<FileJunction<'a>>,
    #[serde(borrow)]
    wires: Vec<FileWire<'a>>,
}

pub(super) fn read(bytes: &[u8]) -> Result<Document, ReadError> {
    let file: File<'_> = serde_json::from_slice(bytes)?;
    let components =
        file.components.iter().map(v21::component).collect::<Result<Vec<_>, DomainError>>()?;
    let junctions =
        file.junctions.iter().map(v21::junction).collect::<Result<Vec<_>, DomainError>>()?;
    let wires = file.wires.iter().map(v21::wire).collect::<Result<Vec<_>, DomainError>>()?;
    let mut title = TitleBlock::default();
    for (key, value) in &file.title_block {
        let field = TitleField::from_key(key).ok_or(DomainError::InvalidTitle)?;
        title.set(field, value)?;
    }
    Ok(Document::new(components, junctions, wires)?.with_title_block(title))
}

pub(super) fn write(document: &Document) -> serde_json::Result<Vec<u8>> {
    let mut out = format!(r#"{{"format":"aio","version":{CURRENT}"#).into_bytes();
    let title: BTreeMap<&str, Cow<'_, str>> =
        document.title_block().iter().map(|(field, text)| (field.key(), text.into())).collect();
    if !title.is_empty() {
        out.extend_from_slice(b",\n\"title_block\":");
        serde_json::to_writer(&mut out, &title)?;
    }
    v21::write_entities(document, out)
}
