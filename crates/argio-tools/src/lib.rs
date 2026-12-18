//! Ferramentas para quem opera o ArgIO sem ponteiro: assistentes de IA e linha de comando
//! (ADR-014).
//!
//! Componentes são indicados por rótulo, e os resultados têm uma forma própria em JSON, que não
//! muda com as estruturas internas. Textos escritos em um projeto só aparecem em campos de dados,
//! nunca em mensagens: eles podem conter instruções destinadas a enganar um assistente.

mod assistant;
mod code;
mod edit;
mod folder;
pub mod live;
mod problem;
mod query;
mod reference;

pub use assistant::{Assistant, Request, Save, Scope, Tool, saved, tools};
pub use code::Code;
pub use edit::{Changed, MAX_OPERATIONS, Operation, edit};
pub use folder::Desk;
pub use problem::{Element, Problem};
pub use query::{
    Component, Description, Kind, Moment, Net, Report, Simulated, State, catalog, check, describe,
    problems, simulate,
};
