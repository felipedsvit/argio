//! Textos da interface que dependem de um código ou tipo. As traduções da ADR-007 entram aqui.

use argio_app::files::{OpenError, SaveError};
use argio_tools::{Element, Problem};

pub const UNLINKED: &str = "sem bobina";
pub const ON: &str = "ligada";
pub const LIT: &str = "acesa";
pub const LOCKED: &str = "travado";

/// Nome de um tipo de componente.
pub fn kind(key: &str) -> &str {
    match key {
        "source.dc2" => "Fonte CC",
        "contact.aux.no" => "Contato NA",
        "contact.aux.nc" => "Contato NF",
        "button.momentary.no" => "Botão NA",
        "button.momentary.nc" => "Botão NF",
        "coil.relay" => "Bobina de relé",
        "lamp.pilot" => "Lâmpada piloto",
        other => other,
    }
}

/// Explicação de um problema, pelo código. Um código sem tradução usa o texto em inglês.
pub fn problem(problem: &Problem) -> &'static str {
    match problem.code.as_str() {
        "missing_source" => "O esquema não tem fonte.",
        "multiple_sources" => "O esquema só pode ter uma fonte.",
        "duplicate_label" => "Componentes com o mesmo rótulo.",
        "loose_terminal" => "Terminal sem ligação.",
        "unlinked_contact" => "Contato sem bobina. Escolha uma nas propriedades.",
        "loose_junction" => "Ponta de fio solta.",
        "short_circuit" => "Curto entre os polos da fonte.",
        "loads_in_series" => {
            "Cargas em série, fora do modelo. Ligue cada bobina ou lâmpada diretamente aos dois \
             polos."
        }
        "oscillation" => {
            "Sem estado estável: as bobinas não param de alternar. Em um circuito real, uma \
             corrida entre os relés poderia resolver."
        }
        "limit_reached" => "A estabilidade não foi confirmada no limite de passos.",
        "label_in_use" => "Outro componente já tem este rótulo.",
        "invalid_label" => "O rótulo precisa ter de 1 a 64 caracteres, sem espaços nas pontas.",
        "same_end" => "Um fio precisa de duas pontas diferentes.",
        "on_terminal" => "Há um terminal neste ponto. Ligue o fio ao próprio terminal.",
        "occupied" => "Já há um componente neste lugar.",
        "no_route" => {
            "Não há caminho livre para o fio, que só pode ser horizontal e vertical e não passa \
             sobre componentes. Afaste os componentes."
        }
        "nothing_to_join" => "Nenhum fio passa por este ponto.",
        "refused" => "A mudança não é válida neste desenho.",
        "out_of_range" => "A posição passa dos limites do desenho.",
        "limit_exceeded" => "O projeto passaria do tamanho máximo.",
        "not_a_contact" => "Só contatos auxiliares são associados a uma bobina.",
        "not_a_coil" => "O contato precisa ser associado a uma bobina.",
        "simulation_running" => "Pare a simulação para mudar o desenho.",
        "invalid_project" => "O arquivo usa componentes, terminais ou vínculos inválidos.",
        "too_large" => "O arquivo é grande demais.",
        "not_a_project" => "O arquivo não é um projeto do ArgIO.",
        "newer_version" => "O arquivo foi salvo por uma versão mais nova do ArgIO.",
        "damaged_file" => "O arquivo está danificado ou não é um projeto do ArgIO.",
        "unreadable_file" => "O arquivo não pôde ser lido.",
        "unwritable_file" => "O arquivo não pôde ser gravado e continua como estava.",
        "changed_outside" => "Outro programa alterou o arquivo depois de ele ser aberto.",
        "file_missing" => "O arquivo não existe mais.",
        "file_exists" => "Já existe um arquivo com este nome.",
        _ => problem.message,
    }
}

/// Os elementos de um problema, como `K1.A1, K2.A1`.
pub fn elements(elements: &[Element]) -> String {
    let name = |element: &Element| {
        let name = element.label.as_deref()?;
        Some(match &element.terminal {
            Some(terminal) => format!("{name}.{terminal}"),
            None => name.to_owned(),
        })
    };
    let mut names: Vec<_> = elements.iter().filter_map(name).collect();
    // A ordem recebida segue os identificadores, que são aleatórios.
    names.sort_unstable();
    names.join(", ")
}

pub fn open_error(error: &OpenError) -> &'static str {
    problem(&Problem::open(error))
}

pub fn save_error(error: &SaveError) -> &'static str {
    problem(&Problem::save(error))
}
