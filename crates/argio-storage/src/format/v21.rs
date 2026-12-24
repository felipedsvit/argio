//! Estruturas do arquivo nas versões 21 a 23, separadas dos tipos do domínio. Os campos são os da versão
//! 20. Mudou o lugar dos terminais dos detectores de três e quatro fios, que `detectors.rs` ajusta
//! na leitura das versões anteriores. As versões 22 e 23 só acrescentaram tipos.

use super::ReadError;
use argio_domain::{
    Choice, Component, ComponentId, Delays, Designation, DisplayField, DisplayValues, Document,
    DomainError, Endpoint, Junction, JunctionId, Point, Rotation, TerminalKey, Wire, WireId,
};
use serde::{Deserialize, Deserializer, Serialize};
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
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Params<'a> {
    #[serde(
        default,
        borrow,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    color: Option<Cow<'a, str>>,
    #[serde(default, deserialize_with = "present_number", skip_serializing_if = "Option::is_none")]
    on_ms: Option<u32>,
    #[serde(default, deserialize_with = "present_number", skip_serializing_if = "Option::is_none")]
    off_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    display: BTreeMap<Cow<'a, str>, Cow<'a, str>>,
    /// O número de exibição de cada terminal renomeado, por nome do catálogo.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    terminals: BTreeMap<Cow<'a, str>, Cow<'a, str>>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FileComponent<'a> {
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
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    coil: Option<Cow<'a, str>>,
}

/// Ausente é `None`. Um `null` explícito é erro, como exige o esquema.
fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Cow<'de, str>>, D::Error> {
    String::deserialize(deserializer).map(|text| Some(text.into()))
}

fn present_number<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u32>, D::Error> {
    u32::deserialize(deserializer).map(Some)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FileJunction<'a> {
    #[serde(borrow)]
    id: Cow<'a, str>,
    x: i32,
    y: i32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FilePoint {
    x: i32,
    y: i32,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum FileEnd<'a> {
    Terminal { component: Cow<'a, str>, terminal: Cow<'a, str> },
    Junction { junction: Cow<'a, str> },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FileWire<'a> {
    #[serde(borrow)]
    id: Cow<'a, str>,
    from: FileEnd<'a>,
    to: FileEnd<'a>,
    points: Vec<FilePoint>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    conductor: Option<Cow<'a, str>>,
}

pub(super) fn read(bytes: &[u8]) -> Result<Document, ReadError> {
    let file: File<'_> = serde_json::from_slice(bytes)?;
    let components =
        file.components.iter().map(component).collect::<Result<Vec<_>, DomainError>>()?;
    let junctions = file.junctions.iter().map(junction).collect::<Result<Vec<_>, DomainError>>()?;
    let wires = file.wires.iter().map(wire).collect::<Result<Vec<_>, DomainError>>()?;
    Ok(Document::new(components, junctions, wires)?)
}

pub(super) fn component(file: &FileComponent<'_>) -> Result<(ComponentId, Component), DomainError> {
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

pub(super) fn junction(file: &FileJunction<'_>) -> Result<(JunctionId, Junction), DomainError> {
    Ok(((&*file.id).try_into()?, Junction { at: Point::new(file.x, file.y)? }))
}

pub(super) fn wire(file: &FileWire<'_>) -> Result<(WireId, Wire), DomainError> {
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

/// Escreve as entidades e fecha o objeto, depois do que `out` já tem.
pub(super) fn write_entities(document: &Document, mut out: Vec<u8>) -> serde_json::Result<Vec<u8>> {
    let components = document.components().iter().map(|(id, c)| FileComponent {
        id: id.as_str().into(),
        kind: c.kind.as_str().into(),
        label: c.label.as_str().into(),
        x: c.at.x(),
        y: c.at.y(),
        rotation: c.rotation.degrees(),
        params: Params {
            color: c.color.as_ref().map(|color| color.as_str().into()),
            on_ms: c.delays.map(Delays::on_ms),
            off_ms: c.delays.map(Delays::off_ms),
            display: c
                .display
                .iter()
                .map(|(field, text)| (field.key().into(), text.into()))
                .collect(),
            terminals: c
                .numbers
                .iter()
                .map(|(key, number)| (key.as_str().into(), number.as_str().into()))
                .collect(),
        },
        coil: c.coil.as_ref().map(|coil| coil.as_str().into()),
    });
    lines(&mut out, "components", components)?;
    let junctions = document.junctions().iter().map(|(id, j)| FileJunction {
        id: id.as_str().into(),
        x: j.at.x(),
        y: j.at.y(),
    });
    lines(&mut out, "junctions", junctions)?;
    let wires = document.wires().iter().map(|(id, w)| FileWire {
        id: id.as_str().into(),
        from: file_end(&w.from),
        to: file_end(&w.to),
        points: w.points.iter().map(|p| FilePoint { x: p.x(), y: p.y() }).collect(),
        conductor: w.conductor.as_ref().map(|conductor| conductor.as_str().into()),
    });
    lines(&mut out, "wires", wires)?;
    out.extend_from_slice(b"}\n");
    Ok(out)
}

fn file_end(end: &Endpoint) -> FileEnd<'_> {
    match end {
        Endpoint::Terminal(component, terminal) => FileEnd::Terminal {
            component: component.as_str().into(),
            terminal: terminal.as_str().into(),
        },
        Endpoint::Junction(junction) => FileEnd::Junction { junction: junction.as_str().into() },
    }
}

fn lines<T: Serialize>(
    out: &mut Vec<u8>,
    name: &str,
    items: impl Iterator<Item = T>,
) -> serde_json::Result<()> {
    out.extend_from_slice(format!(",\n\"{name}\":[").as_bytes());
    for (i, item) in items.enumerate() {
        out.extend_from_slice(if i == 0 { b"\n" } else { b",\n" });
        serde_json::to_writer(&mut *out, &item)?;
    }
    out.extend_from_slice(b"\n]");
    Ok(())
}
