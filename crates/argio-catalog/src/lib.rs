//! Tipos de componente da primeira versão, seus papéis elétricos e a validação do documento.

mod checked;
mod definitions;

pub use checked::{CatalogError, ChangeError, CheckedDocument, check};
pub use definitions::{
    BATTERY, ContactState, Definition, ElectricalRole, SIREN, definitions, find, terminals,
};
