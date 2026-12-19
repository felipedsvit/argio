# ArgIO — Modelo de domínio (DDD)

**Estado** — Proposta revisada para a primeira versão em Rust 1.100.1

[Requisitos](PRD.md) · [Decisões de arquitetura](ADR.md) · [Formato de projeto](formato/aio-v18.schema.json) · [Circuito de selo](exemplos/selo.aio)

O ArgIO permite editar um esquema incompleto e executar um circuito quando suas condições de partida forem satisfeitas. **Um documento editável pode ainda ter pendências de simulação.** Por exemplo, depois de excluir a bobina K1, o usuário pode salvar os contatos K1.1 e K1.2 sem associação, reabrir o arquivo e vinculá-los a outra bobina.

## Contextos e responsabilidades

| Contexto | Vocabulário e regras | Relação com os demais |
| --- | --- | --- |
| Projeto elétrico | O documento reúne componentes, fios, junções e associações. Uma operação mantém a integridade dessas referências. | `argio-domain` define o agregado. O módulo `editor` de `argio-app` coordena comandos, histórico e validação pelo catálogo. |
| Catálogo | Uma definição de componente especifica terminais, parâmetros, papel elétrico (`ElectricalRole`, [ADR-001](ADR.md#adr-001--aplicativo-desktop-modular-em-rust)) e suporte à simulação. | `argio-catalog` interpreta as chaves do documento e fornece as mesmas definições ao editor e ao motor. |
| Simulação | O circuito compilado descreve redes e modelos. Uma sessão guarda as entradas e o último estado estável. | `argio-simulation` recebe o documento e o catálogo por referência durante a preparação. Devolve resultados associados aos IDs originais. |

Os três contextos compartilham uma camada de aplicação. A [ADR-001](ADR.md#adr-001--aplicativo-desktop-modular-em-rust) distribui as responsabilidades em nove crates. O arquivo `.aio` é a representação externa do projeto. `argio-storage` converte essa representação para o modelo interno. A apresentação em `argio-desktop` traduz mensagens e gestos. A troca entre português, espanhol e inglês preserva o significado do circuito, inclusive quando a sigla visível de um contato muda de NF para NC.

### Fluxo de uma ação

1. **Interpretar a entrada** — O desktop identifica o contexto do gesto. Com o foco no desenho, `J` envia à aplicação uma ação para inserir uma junção no cursor. Com o foco no rótulo, a mesma tecla digita a letra.
2. **Executar o caso de uso** — `argio-app` define `Action` e verifica se o modo atual permite a operação. O módulo `editor` coordena a mudança com `Document` e o catálogo. A aplicação registra a edição confirmada e a revisão correspondente.
3. **Apresentar o resultado** — O desktop consulta o estado e os diagnósticos da aplicação para desenhar o esquema. O mesmo caso de uso pode ser exercitado diretamente por um teste que envia a ação sem abrir uma janela.

### Termos que precisam de significados distintos

| Termo | Significado no ArgIO |
| --- | --- |
| Tipo, instância e rótulo | Em `selo.aio`, `coil.relay` é o tipo, `k1` identifica a instância e `K1` é o texto que o usuário pode editar. |
| Terminal e extremidade | O terminal pertence à definição de um tipo. A extremidade de um fio aponta para um terminal de uma instância ou para uma junção. |
| Fio, junção e rede | Fios e junções são entidades persistidas. O motor deriva as redes dos vínculos explícitos e recalcula a condução pelos contatos fechados. Cruzamentos e pontos de desenho, por si sós, não unem redes. |
| Associação e condução | Quando K1 energiza, o contato NA K1.2 fecha e une seus próprios terminais. A associação com K1 não acrescenta uma ligação elétrica entre o contato e a bobina. |
| Estado de repouso e estado estável | A partida começa com botões soltos e bobinas desligadas. O motor avalia as consequências até estabilizar. Um circuito com contato NF pode terminar essa avaliação com uma lâmpada acesa. |

## Agregado do projeto em Rust

`Document` é a raiz do agregado. Possui os componentes, fios e junções em coleções ordenadas por ID (`BTreeMap`) e oferece consultas por empréstimo. Com a ordem definida pelo ID, desfazer uma remoção devolve um documento idêntico, e o resultado não depende da ordem do arquivo. A única alteração possível é aplicar um `Change`. Manter as coleções privadas impede que um chamador remova um componente deixando fios órfãos. Uma sessão de simulação possui seu próprio estado e não guarda uma referência mutável ao documento.

`argio-app` mantém o documento ativo, o modo de operação, a seleção e o histórico de até 200 operações. Ao salvar, compartilha o documento por `Arc`, com a revisão correspondente. Se o usuário editar enquanto a gravação estiver em curso, a confirmação da revisão anterior mantém as edições mais recentes pendentes, conforme a [ADR-008](ADR.md#adr-008--concorrência-e-estado-salvo).

| Conceito | Representação proposta | Garantia |
| --- | --- | --- |
| Identidade | Tipos distintos `ComponentId`, `JunctionId` e `WireId`, com `Arc<str>` privado para que cópias não dupliquem o texto | Um ID de fio não pode ocupar o lugar de uma junção. A construção verifica o padrão do formato e o documento verifica duplicatas dentro de cada tipo. |
| Extremidade | `enum Endpoint` com variantes `Terminal(ComponentId, TerminalKey)` e `Junction(JunctionId)` | Exatamente uma das formas previstas em `$defs/end`. O catálogo confirma se a chave existe no tipo indicado. |
| Documento verificado | `CheckedDocument`, com campo privado, construído apenas por `argio-catalog` | O projeto ativo e a entrada do motor já passaram pelo catálogo. |
| Vínculo | `Option<ComponentId>` no documento, resolvido para um índice de bobina no contato compilado | A ausência é possível na edição. Todo contato executável tem uma bobina conhecida. |
| Cor e condutor | `Choice`: texto de 1 a 32 caracteres, em `Component::color` e `Wire::conductor`, ambos `Option` | O domínio guarda qualquer texto assim. O catálogo diz as cores de cada tipo e os cinco condutores, e recusa o resto com `UnknownColor` e `UnknownConductor`. |
| Geometria | Ponto com coordenadas inteiras validadas e rotação com quatro variantes | Uma transformação fora dos limites falha antes de mover qualquer parte da seleção. |
| Rótulo | `Label` com construção falível por `TryFrom` | Conferir de 1 a 64 caracteres Unicode com `.chars().count()`. Recusar caracteres de controle e espaços nas pontas, para que `K1` e `K1 ` não pareçam iguais. A unicidade compara o texto exato, com diferença entre maiúsculas e minúsculas. |

O modo de operação pertence a `argio-app`. O `enum EditorMode` tem as variantes `Editing` e `Running(Session)`. A sessão existe somente no modo de execução. Enquanto estiver ativa, a aplicação recusa edições do documento, inclusive desfazer e refazer.

### Validação como tipo

`argio-domain` trata os tipos elétricos como texto opaco e, sozinho, aceitaria `coil` apontando para uma lâmpada. Em vez de depender de alguém lembrar de chamar o catálogo, a verificação é registrada em um tipo. Os contratos abaixo foram compilados e exercitados no protótipo.

```rust
// argio-catalog
pub struct CheckedDocument(Document); // campo privado

pub fn check(doc: Document) -> Result<CheckedDocument, CatalogError>;

impl CheckedDocument {
    pub fn document(&self) -> &Document;
    /// Tudo ou nada: em caso de erro, o documento permanece como estava.
    pub fn apply(&mut self, change: &Change) -> Result<(), ChangeError>;
}

// argio-simulation
pub fn compile(doc: &CheckedDocument) -> Result<Circuit, Vec<Blocker>>;
```

`CheckedDocument` garante integridade e papéis corretos. Pendências de simulação, como um contato sem bobina, continuam permitidas e são informadas por `compile`.

### Uma única forma de mudança

```rust
// argio-domain
pub struct Replace<K, V> { pub id: K, pub before: Option<V>, pub after: Option<V> }

pub struct Change {
    pub components: Vec<Replace<ComponentId, Component>>,
    pub junctions: Vec<Replace<JunctionId, Junction>>,
    pub wires: Vec<Replace<WireId, Wire>>,
}

impl Change {
    pub fn inverse(self) -> Self; // troca `before` e `after`
}
```

Inserir é `before: None`, remover é `after: None` e editar preenche os dois. `apply` recusa a mudança se algum `before` diferir do documento atual, o que detecta histórico fora de sincronia em vez de corromper o projeto. Cada operação do editor é uma função que lê o documento e planeja um `Change`. Assim, desfazer tem uma implementação só, coberta por um teste de propriedade.

A verificação completa das referências a cada edição é suficiente: aplicar e desfazer um movimento levou 0,6 ms no projeto de referência e 15 ms no grande, sem contar o catálogo. Não criar índices incrementais sem medição que os justifique.

O modelo dispensa repositórios, eventos de domínio e event sourcing. Há um único agregado em memória, e o histórico de `Change` já cumpre o papel de registro de edição durante a sessão.

### Operações que precisam ser indivisíveis

O editor planeja a mudança, `CheckedDocument::apply` verifica o resultado com o domínio e o catálogo e só então o editor a registra no histórico. Erros recuperáveis retornam `Result` com uma causa tipada. Uma falha preserva o conteúdo, a seleção e o histórico anterior.

Antes de aplicar, o editor acerta o desenho: fios só com trechos horizontais e verticais, fora dos componentes e sem parecer ligados a outra rede (RF-15). É regra do editor, e não invariante de `Document`, porque a geometria não muda o circuito e um arquivo antigo fora da regra precisa continuar abrindo. Ver [ADR-003](ADR.md#adr-003--edição-por-comandos-e-sessão-de-simulação-isolada).

- **Remover K1** — Remover a bobina, os fios incidentes e as junções que ficaram sem fios. Limpar os vínculos de K1.1 e K1.2. A operação inversa restaura as entidades com os mesmos IDs, trajetos e associações.
- **Inserir uma junção** — Substituir dois fios por quatro em um único comando. Se já houver 19.999 fios, o resultado teria 20.001 e a operação inteira deve falhar.
- **Renomear** — Recusar um novo rótulo já usado por outro componente. Um arquivo recebido com rótulos repetidos continua editável para que a pessoa possa corrigi-los. Alterar um rótulo preserva os IDs.

Uma prévia de arraste não exige clonar o documento inteiro a cada movimento.

## Validação em cada etapa

| Etapa | Regra e responsável | Consequência da falha |
| --- | --- | --- |
| Leitura | `argio-storage` limita os bytes antes de interpretar o JSON, lê a versão e depois a forma dos dados. | Recusar a leitura, distinguindo versão futura de arquivo corrompido. Um `coil` omitido é permitido em contatos. Um `coil` com valor `null` viola o formato v1. |
| Construção | `argio-domain` detecta IDs repetidos ao indexar as entidades e resolve as referências depois de construir o índice completo. | Recusar IDs repetidos e alvos inexistentes. Uma referência pode preceder seu alvo no arquivo. |
| Resolução | `argio-catalog` verifica os tipos, parâmetros, terminais e papéis dos componentes relacionados. | Recusar, por exemplo, `coil` apontando para a lâmpada `h1`. O editor mantém o documento ativo até a conclusão de todas as verificações de abertura. |
| Preparação | `argio-simulation` exige exatamente uma fonte (de dois polos, ou polos avulsos dos dois sinais), rótulos únicos, terminais obrigatórios conectados, contatos associados e modelos disponíveis. | Devolver os impedimentos com os IDs disponíveis. Uma junção com um único fio gera aviso e permite iniciar se as demais regras forem atendidas. |
| Execução | O motor verifica curto e cargas em série a cada configuração, inclusive na partida e nos passos intermediários. | Uma falha encerra a tentativa ou sessão e devolve o trecho afetado. Oscilação comprovada e limite de iterações atingido são diagnósticos distintos. |
| Variação | Uma variação só troca o tipo por outro da mesma família e papel que o catálogo oferece, e cada terminal do tipo novo recebe no máximo um fio, do terminal correspondente do antigo (ADR-027). | Um tipo que não é variação do atual é recusado, e o fio de um terminal sem correspondente é desligado na mesma etapa. |
| Terminal | O número de exibição de um terminal só muda o texto mostrado, e nunca a identidade do terminal no catálogo (ADR-026). | Um número de 1 a 8 caracteres sem espaços nas pontas e um terminal que o tipo tem são exigidos, e o catálogo recusa o contrário (`unknown_terminal`, `invalid_designation`). |
| Motor | Um motor de passo move o rotor ao compará-lo com a direção do campo a cada estado estável, e um campo que inverte de uma vez não o move (ADR-025). Um motor de várias velocidades gira na velocidade do enrolamento alimentado, e dois enrolamentos alimentados juntos o deixam parado com defeito (ADR-024). Um motor de corrente contínua gira pela polaridade em `A1`, e um de excitação independente só gira com a armadura e o campo alimentados (ADR-023). Um motor trifásico só gira com as três redes de `U1`, `V1` e `W1` em condutores de fase distintos, e o sentido é a paridade da ordem deles. Os enrolamentos de seis terminais fecham em estrela ou em triângulo, e só nessas duas ligações. | Qualquer outra combinação deixa o motor parado com o defeito apontado (ADR-021), sem encerrar a simulação. Estrela e triângulo juntos já são curto entre fases. |

O [esquema JSON](formato/aio-v18.schema.json) permite que `coil` contenha a cadeia `h1`. Somente ao consultar o componente de destino é possível descobrir que se trata de uma lâmpada. Por isso, a leitura e a recuperação de projetos percorrem a mesma sequência de validações. Os diagnósticos preservam o código, os argumentos e os IDs para que a interface possa mudar de idioma sem repetir a simulação.

## Sessão de simulação

O motor compila uma visão imutável do documento em redes, cargas e associações resolvidas. As redes compiladas incorporam as ligações permanentes de cada via de cabo e conector. As ligações de vias diferentes dependem dos fios do projeto. A sessão possui essa representação e mantém o mapa dos índices internos para os IDs do projeto. A cada evento, aplica todas as entradas do evento, lê o estado anterior das bobinas e calcula o próximo conjunto de bobinas em separado. A ordem de iteração das coleções não pode escolher qual relé atua primeiro.

Uma configuração que se mantém é estável. Voltar a uma configuração anterior depois de ter mudado, dentro do mesmo evento, indica um ciclo. A memória de configurações visitadas é local ao evento. O último estado estável das bobinas, por sua vez, passa ao evento seguinte e permite o selo. Ver [ADR-004](ADR.md#adr-004--simulação-determinística-por-eventos-discretos).

### Perda de foco no circuito de selo

No [exemplo](exemplos/selo.aio), S1 é a partida NA, S0 é a parada NF e o contato K1.2 mantém a bobina K1 energizada após soltar S1. Manter S1 pressionado e pressionar S0 desliga K1. Se a janela perder o foco nesse instante, a sequência de liberação muda o resultado.

| Entrada que chega ao motor | Resultado após soltar os dois botões |
| --- | --- |
| Soltar S0 enquanto S1 ainda está pressionado e depois soltar S1 | K1 volta a energizar e H1 fica acesa. |
| Soltar S1 e depois S0 | K1 permanece desligada e H1 apagada. |
| Soltar ambos em um único evento de perda de foco | K1 permanece desligada e H1 apagada. |

`argio-app` registra as origens ativas de cada acionamento. Se a tecla continuar pressionada depois de soltar o ponteiro, o botão permanece ativo. Na perda de foco, a aplicação libera teclado e ponteiro juntos e preserva as travas. O motor recebe apenas o conjunto final de botões pressionados quando esse conjunto muda.

O protótipo do motor produziu os três resultados da tabela a partir de `selo.aio`. O exemplo Rust abaixo resume a lógica esperada desse circuito e não substitui o teste com o motor real. A função recebe os botões pressionados e o estado anterior de K1.

```rust
#[derive(PartialEq)]
enum Button { Start, Stop }
use Button::{Start, Stop};

fn next_k1(pressed: &[Button], was_on: bool) -> bool {
    !pressed.contains(&Stop) && (pressed.contains(&Start) || was_on)
}

let running = next_k1(&[Start], false);
assert!(running);
assert!(next_k1(&[], running)); // O selo mantém K1.
let stopped = next_k1(&[Start, Stop], running);
assert!(!stopped);

let released_together = next_k1(&[], stopped);
assert!(!released_together);

let stop_released_first = next_k1(&[Start], stopped);
assert!(next_k1(&[], stop_released_first));
let start_released_first = next_k1(&[Stop], stopped);
assert!(!next_k1(&[], start_released_first));
```

## Testes do modelo

| Nível | Casos que devem permanecer cobertos |
| --- | --- |
| Unidade | Distinguir ID repetido de rótulo repetido. Exercitar terminal inválido, vínculo omitido, destino errado e rótulos de 64 e 65 caracteres acentuados. Verificar a variante de erro e o ID afetado. |
| Propriedades | Depois de aplicar e desfazer uma operação válida, comparar o documento e os bytes gravados com o original. Permutar a ordem dos componentes, fios e junções e comparar os resultados por ID para a mesma sequência de entradas. |
| Integração sem interface | Abrir `selo.aio`, simular a partida, a parada e a perda de foco, remover K1 em modo de edição, salvar, reabrir e corrigir os contatos. Verificar [CA-02, CA-04, CA-09, CA-17 e CA-18](PRD.md#cenários-de-aceite) em testes independentes. |
| Aplicação | Enviar ações de teclado e ponteiro para o mesmo botão e verificar o estado efetivo. Atrasar a resposta de uma gravação, editar e confirmar que a nova revisão continua pendente. Cobrir [CA-20 e CA-23](PRD.md#cenários-de-aceite) sem carregar o desktop. |
| Persistência | Testar 16 MiB e 16 MiB mais um byte na leitura. Gravar e reabrir o projeto com todas as contagens e textos no máximo. Conferir que uma gravação recusada mantém a versão anterior legível. |
| Simulação e interface | Conferir curto e série surgindo após um evento, oscilação e troca de idioma com a sessão ativa. Comparar os IDs e estados independentemente dos textos exibidos. |
