//! Ferramentas para quem opera o ArgIO sem ponteiro: assistentes de IA e linha de comando
//! (ADR-014).
//!
//! Componentes são indicados por rótulo, e os resultados têm uma forma própria em JSON, que não
//! muda com as estruturas internas. Textos escritos em um projeto só aparecem em campos de dados,
//! nunca em mensagens: eles podem conter instruções destinadas a enganar um assistente.

mod assistant;
mod edit;
mod folder;
mod problem;
mod query;
mod reference;

pub use assistant::{Assistant, Request, Scope, Tool, tools};
pub use edit::{Changed, MAX_OPERATIONS, Operation, edit};
pub use folder::Desk;
pub use problem::{Element, Problem};
pub use query::{
    Component, Description, Kind, Net, Report, Simulated, State, catalog, check, describe,
    problems, simulate,
};
