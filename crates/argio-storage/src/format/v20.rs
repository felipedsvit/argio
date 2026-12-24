//! Estruturas do arquivo na versão 20, separadas dos tipos do domínio. Acrescentou os valores de
//! exibição de cada componente. Só leitura: `v21.rs` lê e grava a versão atual.

use super::{ReadError, detectors};
use argio_domain::{
    Choice, Component, ComponentId, Delays, Designation, DisplayField, DisplayValues, Document,
    DomainError, Endpoint, Junction, JunctionId, Point, Rotation, TerminalKey, Wire, WireId,
};
use serde::{Deserialize, Deserializer};
use std::borrow::Cow;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File<'a> {
    #[serde(rename = "format")]
    _format: String,
    #[serde(rename = "version")]
    _version: u64,
    #[serde(borrow)]
    components: Vec<FileComponent<'a>>,
    #[serde(borrow)]
    junctions: Vec<FileJunction<'a>>,
    #[serde(borrow)]
    wires: Vec<FileWire<'a>>,
}

/// Os parâmetros de um componente, só nos tipos que os aceitam. Ausente é o padrão, e um `null`
/// explícito é erro. Os atrasos são em milissegundos.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params<'a> {
    #[serde(default, borrow, deserialize_with = "present")]
    color: Option<Cow<'a, str>>,
    #[serde(default, deserialize_with = "present_number")]
    on_ms: Option<u32>,
    #[serde(default, deserialize_with = "present_number")]
    off_ms: Option<u32>,
    #[serde(default)]
    display: BTreeMap<Cow<'a, str>, Cow<'a, str>>,
    /// O número de exibição de cada terminal renomeado, por nome do catálogo.
    #[serde(default)]
    terminals: BTreeMap<Cow<'a, str>, Cow<'a, str>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileComponent<'a> {
    #[serde(borrow)]
    id: Cow<'a, str>,
    #[serde(borrow, rename = "type")]
    kind: Cow<'a, str>,
    #[serde(borrow)]
    label: Cow<'a, str>,
    x: i32,
    y: i32,
    rotation: u16,
    params: Params<'a>,
    #[serde(default, deserialize_with = "present")]
    coil: Option<Cow<'a, str>>,
}

/// Ausente é `None`. Um `null` explícito é erro, como exige o esquema.
fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Cow<'de, str>>, D::Error> {
    String::deserialize(deserializer).map(|text| Some(text.into()))
}

fn present_number<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u32>, D::Error> {
    u32::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileJunction<'a> {
    #[serde(borrow)]
    id: Cow<'a, str>,
    x: i32,
    y: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FilePoint {
    x: i32,
    y: i32,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum FileEnd<'a> {
    Terminal { component: Cow<'a, str>, terminal: Cow<'a, str> },
    Junction { junction: Cow<'a, str> },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileWire<'a> {
    #[serde(borrow)]
    id: Cow<'a, str>,
    from: FileEnd<'a>,
    to: FileEnd<'a>,
    points: Vec<FilePoint>,
    #[serde(default, deserialize_with = "present")]
    conductor: Option<Cow<'a, str>>,
}

pub(super) fn read(bytes: &[u8]) -> Result<Document, ReadError> {
    let file: File<'_> = serde_json::from_slice(bytes)?;
    let components =
        file.components.iter().map(component).collect::<Result<Vec<_>, DomainError>>()?;
    let junctions = file.junctions.iter().map(junction).collect::<Result<Vec<_>, DomainError>>()?;
    let mut wires = file.wires.iter().map(wire).collect::<Result<Vec<_>, DomainError>>()?;
    detectors::reconnect(&components, &junctions, &mut wires);
    Ok(Document::new(components, junctions, wires)?)
}

fn component(file: &FileComponent<'_>) -> Result<(ComponentId, Component), DomainError> {
    let mut display = DisplayValues::default();
    for (field, value) in &file.params.display {
        let field = DisplayField::from_key(field).ok_or(DomainError::InvalidDisplayValue)?;
        display.set(field, Some(value))?;
    }
    let component = Component {
        kind: (&*file.kind).into(),
        label: (&*file.label).try_into()?,
        at: Point::new(file.x, file.y)?,
        rotation: Rotation::try_from(file.rotation)?,
        coil: file.coil.as_deref().map(ComponentId::try_from).transpose()?,
        color: file.params.color.as_deref().map(Choice::try_from).transpose()?,
        delays: delays(&file.params)?,
        display,
        numbers: numbers(&file.params)?,
    };
    Ok(((&*file.id).try_into()?, component))
}

fn numbers(params: &Params<'_>) -> Result<BTreeMap<TerminalKey, Designation>, DomainError> {
    let terminals = params.terminals.iter();
    terminals.map(|(key, number)| Ok(((&**key).try_into()?, (&**number).try_into()?))).collect()
}

/// Ausentes valem zero. Sem nenhum dos dois, o componente não tem atrasos.
fn delays(params: &Params<'_>) -> Result<Option<Delays>, DomainError> {
    match (params.on_ms, params.off_ms) {
        (None, None) => Ok(None),
        (on, off) => Delays::new(on.unwrap_or(0), off.unwrap_or(0)).map(Some),
    }
}

fn junction(file: &FileJunction<'_>) -> Result<(JunctionId, Junction), DomainError> {
    Ok(((&*file.id).try_into()?, Junction { at: Point::new(file.x, file.y)? }))
}

fn wire(file: &FileWire<'_>) -> Result<(WireId, Wire), DomainError> {
    let points = file.points.iter().map(|p| Point::new(p.x, p.y)).collect::<Result<_, _>>()?;
    let conductor = file.conductor.as_deref().map(Choice::try_from).transpose()?;
    let (from, to) = (end(&file.from)?, end(&file.to)?);
    Ok(((&*file.id).try_into()?, Wire { from, to, points, conductor }))
}

fn end(file: &FileEnd<'_>) -> Result<Endpoint, DomainError> {
    Ok(match file {
        FileEnd::Terminal { component, terminal } => {
            Endpoint::Terminal((&**component).try_into()?, (&**terminal).try_into()?)
        }
        FileEnd::Junction { junction } => Endpoint::Junction((&**junction).try_into()?),
    })
}
