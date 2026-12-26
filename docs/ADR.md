# ArgIO — Registro de decisões de arquitetura

**Estado** — Proposto · 16 de dezembro de 2026

**Referências** — [Requisitos do produto](PRD.md) · [Modelo de domínio](DDD.md) · [Análise inicial](ANALISE_ARGIO.md) · [Catálogo](componentes.md)

## Contexto

O ArgIO deve editar e simular esquemas de comando em Windows, Linux e macOS. O catálogo prevê 19 categorias com necessidades distintas de desenho e simulação. A primeira versão precisa executar circuitos com relés, inclusive um circuito de selo, e preservar o esquema ao trocar de plataforma.

Os registros abaixo propõem uma arquitetura para essa primeira versão. O repositório já contém o núcleo sem interface (domínio, catálogo, motor, formato, gravação atômica, cópias de recuperação, edição com histórico, controle da simulação e salvamento em outra thread), a linha de comando com o servidor MCP e uma janela que edita, simula, abre, salva, consulta e prepara atualizações e atende um assistente de IA. A janela está em português do Brasil, espanhol e inglês. Ela pode ser usada só com o teclado e descreve o desenho a leitores de tela. Os pacotes de Linux são gerados e testados no computador de quem desenvolve. Os de Windows e macOS ainda não existem.

| ADR | Decisão | Estado |
| --- | --- | --- |
| [001](#adr-001--aplicativo-desktop-modular-em-rust) | Nove crates | Proposta |
| [002](#adr-002--identidade-e-conectividade-independentes-do-desenho) | Identidade e conectividade | Proposta |
| [003](#adr-003--edição-por-comandos-e-sessão-de-simulação-isolada) | Edição reversível e sessão isolada | Proposta |
| [004](#adr-004--simulação-determinística-por-eventos-discretos) | Motor de eventos discretos | Proposta |
| [005](#adr-005--projetos-locais-com-formato-versionado) | Formato e gravação | Proposta |
| [006](#adr-006--núcleo-comum-e-distribuição-por-plataforma) | Distribuição | Proposta, com pendências |
| [007](#adr-007--internacionalização-da-interface-i18n) | Internacionalização | Proposta |
| [008](#adr-008--concorrência-e-estado-salvo) | Concorrência | Proposta |
| [009](#adr-009--padrões-de-código-e-testes) | Código e testes | Proposta |
| [010](#adr-010--interface-com-egui-0381) | `egui` 0.38.1 | Aceita em 16/12/2026 |
| [011](#adr-011--auditoria-e-cadeia-de-suprimentos) | Auditoria | Proposta |
| [012](#adr-012--assinatura-e-publicação-dos-pacotes) | Assinatura dos pacotes | Proposta, com pendências |
| [013](#adr-013--egui-0380-até-22122026) | `egui` 0.38.0 até 22/12/2026 | Cumprida em 22/12/2026 |
| [014](#adr-014--linha-de-comando-e-servidor-mcp) | Linha de comando e servidor MCP | Proposta, com pendências |
| [015](#adr-015--assistente-no-projeto-aberto-na-janela) | Assistente na janela aberta | Proposta, com pendências |
| [016](#adr-016--verificação-e-instalação-de-atualizações) | Verificação e instalação de atualizações | Proposta, com pendências |
| [017](#adr-017--relé-térmico-e-vias-independentes) | Relé térmico e vias independentes | Proposta |
| [018](#adr-018--contatos-temporizados-pelo-tempo-da-bobina) | Contatos temporizados pelo tempo da bobina | Proposta |
| [019](#adr-019--contador-de-pulsos-e-bobina-biestável) | Contador de pulsos e bobina biestável | Proposta |
| [020](#adr-020--corrente-alternada-simbólica-terra-e-curtos) | Corrente alternada simbólica, terra e curtos | Proposta |
| [021](#adr-021--motores-de-corrente-alternada) | Motores de corrente alternada | Proposta |
| [022](#adr-022--transformadores-e-resistor-trifásico) | Transformadores e resistor trifásico | Proposta |
| [023](#adr-023--motores-de-corrente-contínua-e-freio) | Motores de corrente contínua e freio | Proposta |
| [024](#adr-024--motores-de-várias-velocidades-e-de-rotor-bobinado) | Motores de várias velocidades e de rotor bobinado | Proposta |
| [025](#adr-025--motores-de-passo) | Motores de passo | Proposta |
| [026](#adr-026--número-de-exibição-dos-terminais) | Número de exibição dos terminais | Proposta |
| [027](#adr-027--variações-de-um-componente) | Variações de um componente | Proposta |
| [028](#adr-028--camadas-por-condutor-e-por-cor) | Camadas por condutor e por cor | Proposta |
| [029](#adr-029--faixa-de-comandos-e-área-de-desenho) | Faixa de comandos e área de desenho | Proposta, substituída em parte pela 034 |
| [030](#adr-030--detectores-de-quatro-fios) | Detectores de quatro fios | Proposta |
| [031](#adr-031--abas-de-esquemas-na-janela) | Abas de esquemas na janela | Proposta |
| [032](#adr-032--valores-de-exibição) | Valores de exibição | Proposta |
| [033](#adr-033--desenho-dos-símbolos-e-terminais-dos-detectores) | Desenho dos símbolos e terminais dos detectores | Proposta |
| [034](#adr-034--janela-no-estilo-de-um-programa-de-cad) | Janela no estilo de um programa de CAD | Proposta |
| [035](#adr-035--conversores-partida-eletrônica-e-diodo) | Conversores, partida eletrônica e diodo | Proposta |
| [036](#adr-036--folha-em-pdf-e-impressão) | Folha em PDF e impressão | Proposta |
| [037](#adr-037--comando-sinalização-e-sensores-complementares) | Comando, sinalização e sensores complementares | Proposta |
| [038](#adr-038--animação-do-motor) | Animação do motor | Proposta |

Uma ADR aceita não muda de conteúdo: uma nova a substitui e as duas passam a se referenciar. Correções de texto são permitidas.

**Medições** — Os tempos citados vêm de um protótipo descartável sem interface, compilado com otimização em Linux x86_64 (8 CPUs, 15 GiB de RAM), com valores medianos. O projeto "de referência" tinha 501 componentes e 1.252 fios, e o "grande", 4.999 e 20.000. A máquina não é a definida no PRD. Os valores orientam decisões e não substituem o CA-13.

## ADR-001 — Aplicativo desktop modular em Rust

**Decisão proposta** — Organizar o ArgIO em nove crates de um workspace Cargo: sete bibliotecas (`argio-domain`, `argio-catalog`, `argio-simulation`, `argio-storage`, `argio-app`, `argio-tools` e `argio-update`) e dois binários: a janela e a linha de comando, que inclui o servidor MCP ([ADR-014](#adr-014--linha-de-comando-e-servidor-mcp)). A biblioteca `argio-app` coordena o ciclo de vida do projeto. O editor é um módulo dessa biblioteca, junto com o histórico, a simulação e o salvamento automático. Essa divisão permite testar o ciclo completo sem abrir uma janela. `argio-update` isola a rede, as chaves e a instalação de atualizações ([ADR-016](#adr-016--verificação-e-instalação-de-atualizações)).

O diagrama mostra as dependências entre crates. Cada seta aponta para a dependência usada.

```mermaid
flowchart TD
    Desktop["argio-desktop"] --> App["argio-app"]
    Desktop --> Update["argio-update"]
    Cli["argio-cli"] --> App
    Cli --> Tools["argio-tools"]
    Tools --> App
    App --> Storage["argio-storage"]
    App --> Sim["argio-simulation"]
    App --> Catalog["argio-catalog"]
    App --> Domain["argio-domain"]
    Sim --> Catalog
    Sim --> Domain
    Storage --> Domain
    Catalog --> Domain
```

### Responsabilidades e organização interna

Cada crate fica em `crates/<nome>`. A tabela indica como agrupar o código conforme as funcionalidades forem implementadas. As bibliotecas expõem seus contratos em `lib.rs`. O `main.rs` do desktop cuida da inicialização.

| Crate | Responsabilidade | Módulos previstos |
| --- | --- | --- |
| `argio-domain` | Define `Document`, IDs, terminais, conexões, geometria e regras de integridade. Trata chaves de catálogo e de terminal como valores opacos. | `document`, `component`, `connection`, `geometry`, `identity` |
| `argio-catalog` | Descreve tipos, terminais, parâmetros, símbolos e papéis elétricos em dados independentes da interface. Valida referências de acordo com essas definições. | `definitions`, `electrical_role`, `symbols`, `validation` |
| `argio-simulation` | Valida a execução, compila as redes, calcula estados e produz diagnósticos vinculados aos IDs do documento. | `compiler`, `network`, `engine`, `session`, `diagnostics` |
| `argio-storage` | Converte arquivos versionados, mede a saída, protege a gravação e gerencia arquivos de recuperação e preferências locais. | `format`, `project`, `recovery`, `atomic_write`, `disk`, `fingerprint`, `migration`, `preferences`, `log` |
| `argio-app` | Controla o documento ativo, recebe ações e coordena edições, histórico, sessão de simulação e pedidos de gravação. | `editor`, `actions`, `history`, `project`, `simulation`, `files`, `workspace`, `worker` |
| `argio-desktop` | Interpreta gestos e atalhos, desenha o esquema, integra janelas e diálogos, fornece acessibilidade e traduz os textos. | `window`, `canvas`, `view`, `symbol`, `i18n`, `reader`, `log` |
| `argio-tools` | Define as ferramentas para quem opera sem ponteiro: pedidos e resultados em JSON, referência por rótulo, códigos de problema, limite à pasta autorizada e conversa com a janela aberta ([ADR-015](#adr-015--assistente-no-projeto-aberto-na-janela)). | `assistant`, `edit`, `query`, `problem`, `reference`, `folder`, `live` |
| `argio-cli` | Interpreta argumentos, atende o protocolo MCP e apresenta resultados em texto ou JSON. Gera o executável `argio`. | `main`, `text`, `mcp` |
| `argio-update` | Consulta o canal TUF, aprova a entrega com `minisign`, baixa e entrega o pacote ao instalador do sistema, sem tocar no projeto. | `channel`, `install`, `service` |

### Contratos entre os crates

- **Interface** — O desktop, a linha de comando e o servidor MCP enviam ações e consultam o estado por meio de `argio-app`. A aplicação expõe consultas por empréstimo e reexporta apenas os tipos necessários à interface. Ela mantém o acesso mutável ao documento, ao histórico e à sessão sob seu controle. A consulta e a instalação de atualizações são a exceção: `argio-desktop` usa `argio-update` diretamente, porque não alteram o projeto ([ADR-016](#adr-016--verificação-e-instalação-de-atualizações)).
- **Abertura e recuperação** — `argio-storage` lê o formato e constrói o documento usando as regras estruturais de `argio-domain`. Antes de substituir o projeto ativo, `argio-app` passa o `Document` a `argio-catalog`, que devolve um `CheckedDocument`. Só esse tipo pode ser o projeto ativo ou chegar ao motor, de modo que esquecer a validação não compila ([DDD](DDD.md#validação-como-tipo)). Assim, o leitor pode resolver o ID `h1` e o catálogo ainda pode recusar seu uso como bobina no [CA-18](PRD.md#cenários-de-aceite).
- **Simulação** — `argio-app` fornece `&CheckedDocument` durante a preparação. A sessão possui o circuito compilado. O módulo `simulation` da aplicação inicia, alimenta e encerra essa sessão. O cálculo elétrico pertence a `argio-simulation`.
- **Gravação** — `argio-app` decide quando salvar e qual revisão enviar. `argio-storage` executa a gravação. O aviso para redesenhar a janela segue a [ADR-008](#adr-008--concorrência-e-estado-salvo).

Manter campos e módulos privados por padrão. Usar `pub(crate)` quando outros módulos do mesmo crate precisarem de acesso. Reservar `pub` para os contratos consumidos fora do crate. Os tipos de interface gráfica ficam em `argio-desktop` e as estruturas de arquivo de cada versão ficam em `argio-storage`.

### Alternativas e consequências

| Divisão | Benefício | Custo para o ArgIO |
| --- | --- | --- |
| Quatro crates | Agrupar domínio e catálogo, além de aplicação e persistência, reduz as interfaces iniciais. | O código de edição passa a compartilhar o crate com migrações, recuperação e operações específicas do sistema de arquivos. |
| Cinco crates | Incorporar o catálogo ao domínio simplifica o uso das definições pelos demais crates. | A separação entre integridade estrutural e regras dos tipos elétricos passa a depender da organização interna do módulo. |
| Seis crates, mais as ferramentas e a linha de comando | O editor e o motor compartilham um catálogo tipado. O domínio permanece independente dele e a persistência pode ser testada sem a interface. | É preciso manter explícitos os contratos de leitura, validação, execução e gravação. |
| Nove crates, com o atualizador (escolhida) | Isolar rede, chaves e instalação do núcleo e da janela. | Um crate e dependências a mais; o código de rede e instalação não é compartilhado com a linha de comando. |
| Dez ou mais crates | Separar tradução e renderização permitiria reutilizá-las em outros aplicativos. | Na primeira versão, apenas o desktop consome essas funcionalidades. A separação exigiria interfaces adicionais para um único consumidor. |

Um processo separado para simulação exigiria protocolo e sincronização entre processos. A primeira versão mantém um único processo por instância.

**Quando rever** — Ao fim do primeiro ciclo de abertura, edição, simulação e gravação, verificar se algum crate apenas repassa chamadas. Considerar extrair a renderização quando houver outro renderizador ou exportação independente, e a tradução quando houver outro aplicativo consumidor. Avaliar Ladder, GRAFCET e pneumática quando cada família tiver regras e exemplos executáveis próprios. Adiar uma API de plugins até existir um caso concreto de extensão externa. Manter tipos compartilhados no crate responsável pelas regras que os definem.

### Contrato do catálogo

Cada definição declara um papel elétrico tipado. O motor decide o comportamento por esse papel e nunca compara chaves de tipo. Os `match` sobre `ElectricalRole` não usam `_`: acrescentar um papel deve quebrar a compilação em cada ponto que precisa tratá-lo.

```rust
pub enum ElectricalRole {
    Source { positive: &'static str, negative: &'static str },
    Pole { terminal: &'static str, polarity: Polarity },
    Contact { poles: [&'static str; 2], rest: ContactState },
    Button { poles: [&'static str; 2], rest: ContactState, actuator: Actuator },
    Coil { poles: [&'static str; 2] },
    Sounder { poles: [&'static str; 2] },
    Lamp { poles: [&'static str; 2] },
    Resistor { poles: [&'static str; 2] },
    Emitter { poles: [&'static str; 2] },
}
```

## ADR-002 — Identidade e conectividade independentes do desenho

**Decisão proposta** — O documento representa cada componente por um identificador estável, uma chave de catálogo, parâmetros e geometria. Um fio possui duas extremidades e um traçado visual. Cada extremidade referencia uma junção ou um terminal identificado pelo componente e pela chave do terminal. Apenas essas referências formam a rede elétrica.

Um contato auxiliar guarda o identificador da bobina que o comanda. O nome visível, como K1, pode mudar. O catálogo informa separadamente se um item admite desenho, conexão e simulação. Anotações gráficas não participam da rede. Um elemento elétrico sem modelo gera diagnóstico antes da execução.

A ausência de `coil` representa uma associação pendente e impede apenas a simulação. Quando o campo está presente, o domínio verifica se o componente de destino existe e o catálogo verifica se a origem é um contato auxiliar e o destino é uma bobina. O editor aplica essas verificações antes de aceitar o documento ou confirmar a edição. Ao remover uma bobina, os contatos perdem o campo `coil`. O [CA-18](PRD.md#cenários-de-aceite) cobre essa distinção.

**Identificadores** — São únicos por tipo de entidade: um componente e um fio podem ter o mesmo texto, pois `ComponentId` e `WireId` são tipos distintos. Itens novos recebem um UUID v4 em texto, sem reutilizar o de itens removidos. O gerador é injetado, para que os testes usem sequências fixas. Arquivos com outros identificadores que respeitem o esquema continuam válidos.

**Geometria** — Coordenadas são inteiros em unidades de grade, com `y` crescendo para baixo. O catálogo define o deslocamento de cada terminal em relação à origem do componente, e a rotação é horária em torno dela. Nos tipos de dois terminais, o primeiro terminal (`+`, `1`, `A1`, `X1`, `BN`) fica em `(0, −2)` e o segundo (`−`, `2`, `A2`, `X2`, `BU`) em `(0, 2)`. Os polos avulsos `source.dc.plus` e `source.dc.minus` têm um terminal só, em `(0, 2)`. Um dispositivo de vários polos põe cada polo em uma coluna, a 2 unidades da vizinha, com os terminais de cima em `y = −2` e os de baixo em `y = 2`, numerados em sequência (`1` e `2` no primeiro polo, `3` e `4` no segundo) e com o neutro em `N1` e `N2`. Um contato comutado tem o comum `11` embaixo, em `(0, 2)`, e `12` e `14` em cima, em `(−1, −2)` e `(1, −2)`. O detector de três fios tem `BN` em `(0, −2)`, `BU` em `(0, 2)` e a saída `BK` à direita, em `(2, 0)`, seja qual for o polo que ela comuta. O de quatro fios tem as saídas `BK` em `(2, −1)` e `WH` em `(2, 1)`. Até a versão 20 do formato, `BN` e `BU` ficavam em `x = −1` e a saída mudava de altura com o polo ([ADR-033](#adr-033--desenho-dos-símbolos-e-terminais-dos-detectores)). O corpo do símbolo cobre a largura dos terminais de cima e de baixo, e um terminal ao lado fica fora dele. `points` guarda apenas os vértices intermediários do fio. Um fio editado só tem trechos horizontais e verticais e não passa sobre componentes ([ADR-003](#adr-003--edição-por-comandos-e-sessão-de-simulação-isolada)). O formato não exige isso: um arquivo com fios inclinados abre e não muda até ser editado. Coordenadas são `i32`. Produtos de coordenadas, usados em cruzamentos e distâncias, são calculados em `i64`, pois podem exceder `i32` dentro dos limites do formato.

**Alternativas e consequências** — Inferir vínculos pelo nome ou pela coincidência de coordenadas simplificaria a inserção inicial. Também permitiria que uma renomeação ou um arraste alterasse o circuito. Com referências explícitas, o editor precisa criar junções intencionalmente e restaurar os mesmos identificadores ao desfazer uma exclusão.

**Verificação** — Renomear K1, mover seus contatos e executar [CA-03 e CA-04](PRD.md#cenários-de-aceite). A geometria pode mudar sem alterar a conectividade.

## ADR-003 — Edição por comandos e sessão de simulação isolada

**Decisão proposta** — O módulo `editor` de `argio-app` coordena as alterações do documento. Cada edição confirmada produz uma operação reversível. O arraste atualiza uma prévia e só entra no histórico quando o usuário termina o gesto. Remover um componente também remove seus fios incidentes. Remover uma bobina desfaz ainda os vínculos dos contatos afetados. A operação inversa recupera o conjunto.

Inserir uma junção em um cruzamento substitui os dois fios por quatro, ligados à nova junção, preservando o traçado. Desfazer restaura os fios originais com os mesmos identificadores. Uma junção que fique sem fios é removida na mesma operação. Junções com um ou dois fios permanecem.

Shift+clique trava um botão. Quando a janela perde o foco ou o ponteiro é solto fora dela, o editor libera em conjunto todos os botões não travados. Se houve mudança, envia ao motor o conjunto final de botões pressionados em um único evento. Cliques ou teclas independentes continuam sendo eventos distintos.

**Entradas** — `argio-app` define o `enum Action` em termos de operações como inserir uma junção, desfazer e acionar um botão. `argio-desktop` converte gestos e teclas nessas ações conforme o foco no desenho, campo de texto, simulação ou diálogo. Atalhos de um único caractere só valem com o foco na área de desenho. O desktop ignora a repetição automática de tecla nos acionamentos.

**Teclado** — O teclado escolhe um lugar do desenho e usa nele as mesmas ferramentas do ponteiro, com as mesmas regras e recusas. O lugar é o terminal em foco ou o cursor de grade.

- `Tab` segue a ordem dos rótulos, e não a posição. Depois de cada componente vêm os terminais dele. O cursor, se estiver ligado, acompanha. Na simulação, só os componentes contam.
- O teclado só alcança o que está exatamente no ponto escolhido. A tolerância do ponteiro faria o cursor pegar o vizinho.
- O foco sempre está em algum lugar. Sem outro dono, é da área de desenho. Um diálogo o recebe na resposta que não perde trabalho e o devolve ao fechar. O pedido de um assistente aparece sem tirar o foco de onde a pessoa está.
- Uma altura de painel que só o mouse ajusta não teria caminho pelo teclado. O painel de pendências tem altura fixa, proporcional à janela, e rola.
- As cores padrão do `egui` não alcançam o contraste do [PRD](PRD.md#teclado-e-acessibilidade) no texto secundário nem, no tema claro, no foco e nos avisos. `argio-desktop/src/theme.rs` corrige essas, e um teste mede o que foi pintado nas telas principais, nos dois temas.

**Leitor de tela** — O `egui` descreve os próprios controles, mas só conhece o desenho como uma área. O aplicativo cria um nó para cada parada do `Tab`, na mesma ordem.

- O nome é o rótulo e o tipo, ou o terminal, como `K1.A1`. A descrição traz o estado, a bobina de um contato e os terminais ligados. Depois de oito nomes, só conta os que faltam. O estado fica na descrição porque os leitores não recebem o campo próprio do AccessKit nesta versão.
- O foco continua na área de desenho, que aponta o nó ativo. O cursor de grade usa dois nós alternados: se o anterior sumisse, o leitor repetiria o nome da área a cada passo.
- Focar pelo leitor equivale a `Tab`. Acionar equivale a `Enter` com uma ferramenta na mão e, na simulação, a apertar e soltar um botão, em dois eventos. Com um diálogo aberto, o desenho não responde.
- O que aparece sozinho é falado uma vez: mudanças da simulação, com as cargas primeiro, recusas, o andamento na barra de estado, a dica da ferramenta em uso pelo teclado e o pedido de um assistente.
- Sem um leitor em uso, nada disso é calculado. Com ele, e 500 componentes, um quadro passou de 1,3 ms para 3,5 ms no computador de desenvolvimento.

A aplicação mantém, para cada botão, o conjunto de origens ativas (ponteiro, teclado e trava). O botão está pressionado enquanto o conjunto não for vazio, e o motor só recebe evento quando esse resultado muda. As ações de simulação e de preferência de idioma ficam fora do histórico de edição.

`Project` reúne o editor e a simulação. `Project::perform`, que recebe uma `Action`, e `Project::batch`, para edições em lote, são os únicos caminhos para alterar o projeto aberto, de modo que o bloqueio da edição durante a simulação fica em um só lugar.

- **Trava** — Um clique ou tecla comum em um botão travado desfaz a trava. Ele continua pressionado enquanto alguma origem o mantiver.
- **Fim por diagnóstico** — Um curto, uma série ou uma oscilação encerra a simulação e libera a edição na própria ação. Soltar um botão depois disso não tem efeito nem gera erro. Pressioná-lo sem simulação é recusado.
- **Conjunto de botões** — `Action::Hold` define, em um único evento, todos os botões acionados e todas as proteções disparadas. Serve à linha de comando e ao MCP, que não têm ponteiro nem teclado. Uma proteção em ambas as listas vale como disparada, e um botão que não admite disparo é recusado com `ActionError::CannotTrip`, sem mudar nada.

**Edições** — O módulo `editor` expõe `enum Edit`, com uma variante por operação, e `Editor`, que reúne o documento e o histórico. Cada `Edit` é planejado em um rascunho, que guarda só as diferenças e gera um único `Change`.

- **Junção em um ponto** — Une todos os fios que passam pelo ponto e as junções que já estejam nele. Com um único fio, cria uma derivação. Sem fio, é recusada. Sobre um terminal, também: o fio deve ser ligado ao próprio terminal, para que o desenho não pareça unir o que está separado.
- **Fio novo** — As pontas podem ser um terminal, uma junção ou um ponto. Em um ponto, vale a regra acima, e um lugar vazio recebe uma junção. Fios apenas cruzados no caminho continuam separados. Os vértices escolhidos por quem desenha são mantidos se o traçado respeitar a regra do desenho. Sem vértices, o caminho é automático. Tudo ocupa uma etapa do histórico.
- **Regra do desenho** — Um fio só tem trechos horizontais e verticais e não passa sobre componentes. Também não corre junto de um fio de outra rede nem dobra sobre ele, o que pareceria uma ligação. Cruzar em ângulo reto é permitido. Toda edição, ou lote, termina com um acerto (`editor/settle.rs`) que retraça os fios fora da regra entre as mesmas pontas. Só entram no acerto os fios alterados, os que um componente cobriu e os de uma rede dividida.
- **Sem lugar** — Colocar um componente sobre outro é recusado com `Occupied`. Se uma junção ficar sob um componente ou sobre outra rede, a rede é refeita sem ela. Se não houver caminho para um fio, a edição é recusada com `NoRoute`. Um desenho que já chegou fora da regra pode continuar assim, para que corrigi-lo aos poucos seja possível. A edição não pode piorá-lo: um fio sem caminho só fica como está se não ganhar nenhuma irregularidade nova, como outro componente no meio dele.
- **Mover e girar** — O fio com as duas pontas deslocadas por igual mantém a forma. Nos demais, o vértice vizinho acompanha a ponta, e um fio reto ganha vértices no meio. O resultado vale se respeitar a regra acima. Cada componente gira em torno da própria origem, inclusive em uma seleção múltipla.
- **Desenho automático** — `Edit::Arrange` posiciona os componentes escolhidos e refaz os fios deles. Um circuito novo sai na forma usual de comando: positivo em cima, negativo embaixo, um ramo por coluna, paralelos lado a lado e cargas na última linha. Os polos avulsos `+` ficam acima do primeiro ramo, e os `−`, abaixo das cargas. Um componente acrescentado vai para o lugar livre mais próximo dos terminais a que se liga. Cada rede é religada como uma árvore, pelo caminho mais curto com poucas dobras e cruzamentos, com junções nas derivações. O fio cruza outra rede apenas em ângulo reto. Empates são resolvidos pelo rótulo, e não pelo identificador, que é aleatório: o mesmo pedido gera o mesmo desenho. Se não houver caminho livre, vale a recusa da regra do desenho.
- **Desligar um terminal** — `Edit::Disconnect` solta um terminal e religa os demais entre si. Remover um componente, por outro lado, leva os fios ligados a ele.
- **Lote** — `Editor::batch` aplica várias edições em uma única etapa. Cada uma enxerga o resultado das anteriores. O acerto do desenho ocorre só no fim, então um estado intermediário pode ter componentes sobrepostos. Se uma edição ou o acerto falhar, nenhuma vale.
- **Rótulos sugeridos** — `G` (fontes e polos), `S` (comandos), `F` (fusível), `Q` (seccionadoras e disjuntores), `B` (detectores e emissor), `K`, `H` e `R` (resistor), seguidos do primeiro número livre. Um contato inserido recebe `C`, pois ainda não tem bobina.

**Histórico** — Guarda até 200 operações. Toda edição é representada por um único tipo, `Change`, com o valor anterior e o posterior de cada entidade afetada ([DDD](DDD.md#uma-única-forma-de-mudança)). O inverso é a troca dos dois. Uma nova operação do editor só precisa planejar seu `Change`, sem escrever código próprio para desfazer.

| Estado | Responsável | Duração |
| --- | --- | --- |
| Documento | Editor e domínio | Persiste no arquivo, inclusive quando o esquema está incompleto. |
| Seleção, zoom, prévia e histórico | Editor | Duram enquanto o projeto estiver aberto. |
| Botões pressionados, bobinas, contatos e indicadores | Motor | Duram até o fim da sessão de simulação. |
| Travas e disparos indicados pela pessoa | `argio-app` | Também duram até o fim da sessão. Um disparo abre a proteção sem gerar estado novo no motor. |

Ao iniciar, o editor fornece ao motor uma visão imutável do esquema. O motor cria seu próprio circuito executável ou devolve diagnósticos vinculados aos elementos do documento. Durante a execução, o editor encaminha os acionamentos ao motor e bloqueia comandos de edição, inclusive desfazer e refazer. A interface desenha os estados recebidos sobre os símbolos. Parar descarta a sessão.

**Alternativas e consequências** — Gravar estados transitórios no próprio componente facilitaria a leitura pela interface, mas poderia alterar arquivos e histórico a cada clique em um botão. Separar os estados permite repetir o experimento desde o repouso. A primeira versão exige parar a simulação para modificar o esquema.

**Verificação** — Executar [CA-01, CA-02, CA-09, CA-17, CA-19, CA-23 e CA-40](PRD.md#cenários-de-aceite). Em Linux, a janela real foi conferida por AT-SPI e pelo texto que o Orca enviaria à voz. Falta o uso por uma pessoa com leitor de tela, e o Narrador, o NVDA e o VoiceOver não foram executados. Exercitar as ações diretamente em `argio-app` e testar a interpretação do foco e dos atalhos em `argio-desktop`. O [exemplo de selo](DDD.md#perda-de-foco-no-circuito-de-selo) demonstra a importância de liberar os botões em conjunto.

## ADR-004 — Simulação determinística por eventos discretos

**Decisão proposta** — Usar um modelo lógico com uma fonte ideal de dois polos, fios, junções, contatos, botões e cargas binárias. A fonte pode ser desenhada como polos avulsos: todos os `+` são um polo, e todos os `−`, o outro. O motor avança ao iniciar a sessão e a cada acionamento ou liberação de botão. A frequência de atualização da tela não participa do cálculo.

1. **Compilar o esquema.** Validar terminais, referências, fonte e modelos. Agrupar os terminais unidos por fios e junções em redes, e numa só rede os polos avulsos de mesmo sinal. Manter contatos e botões como ligações que podem abrir e fechar. Um componente tem um ou mais caminhos entre pares de terminais, como os polos de um disjuntor ou os dois pares de um contato NA+NF, e todos mudam juntos com o mesmo acionamento. Um terminal que não está em nenhum caminho, como a alimentação de um detector de três fios, não liga a nada. Os terminais de um borne são uma só rede. Cabos e conectores unem cada par de uma via durante a compilação, de modo que as vias só se liguem quando houver um fio entre elas. Preservar os identificadores originais para os diagnósticos.
2. **Aplicar a entrada.** Na partida, usar botões em repouso e bobinas desenergizadas. Nos eventos seguintes, partir do último estado estável e aplicar todas as mudanças do evento antes de avaliar os caminhos. Isso preserva a memória do circuito de selo.
3. **Avaliar os caminhos.** Unir temporariamente as redes ligadas por contatos fechados. As cargas não unem redes. Montar um grafo em que cada rede é um vértice e cada carga é uma aresta, e então:
   - Se os dois polos estiverem na mesma rede, há curto.
   - Uma carga fica ativa quando seus terminais estão nas redes dos dois polos.
   - Acrescentar uma aresta virtual entre os polos. Uma carga que não esteja ativa, mas pertença à mesma componente biconexa dessa aresta, está em um caminho simples entre os polos que passa por outras cargas: ligação em série, fora do modelo.
   - As demais cargas ficam desligadas, inclusive as que têm os dois terminais na mesma rede.
4. **Atualizar em conjunto.** Calcular todas as bobinas a partir da mesma configuração de contatos e aplicar as mudanças simultaneamente. Reavaliar os contatos associados até que o estado se mantenha. Publicar o resultado estável de bobinas, contatos e lâmpadas. Repetir a verificação de curto e série do passo 3 em cada configuração avaliada, inclusive nas intermediárias.
5. **Limitar o cálculo.** Se uma configuração anterior reaparecer no mesmo evento após uma mudança, interromper com diagnóstico de oscilação. Aplicar também um limite por evento igual ao maior valor entre 64 e o dobro do número de bobinas. Se ele for atingido, informar que a estabilização não foi confirmada. Em ambos os casos, devolver o controle ao editor sem apresentar o último estado parcial como válido.

A busca distingue arestas, não vértices vizinhos, pois cargas em paralelo ligam o mesmo par de redes. No protótipo, o critério do passo 3 coincidiu com a enumeração de todos os caminhos simples em 200 mil grafos aleatórios de até sete redes e dez cargas. Esse teste deve ser mantido no projeto.

A busca de componentes biconexas é iterativa, para que circuitos grandes não estourem a pilha. Diagnósticos e listas de IDs saem ordenados por ID, sem depender da iteração de `HashMap`.

Antes de iniciar, validar a estrutura e avaliar o estado de repouso. Não enumerar as combinações de botões. Um curto ou uma série que surja durante a execução encerra a sessão, descarta os estados e devolve o diagnóstico com os elementos do trecho.

O circuito de selo ilustra por que a ordem importa. Quando S1 é solto, K1.2 já está fechado e mantém K1 energizada. Recomeçar cada evento com todas as bobinas desligadas apagaria essa memória. Já um contato NF comandando a própria bobina alterna indefinidamente entre dois estados.

**Alternativas e consequências** — Atualizar componentes na ordem do desenho tornaria o resultado dependente da disposição interna do documento. A atualização simultânea não representa corridas entre relés: casos que um circuito real resolveria pela diferença de tempo de atuação são diagnosticados como oscilação, e a mensagem deve citar essa possibilidade. Um solucionador elétrico numérico permitiria calcular grandezas físicas, mas exigiria parâmetros e critérios de validação que ainda faltam no catálogo. O motor discreto atende ao recorte do PRD. Cálculos físicos e temporização exigirão decisões próprias.

**Verificação** — Repetir [CA-01, CA-02, CA-05, CA-07, CA-08 e CA-10](PRD.md#cenários-de-aceite) com a ordem dos componentes invertida no documento. Comparar resultados e diagnósticos por identificador.

## ADR-005 — Projetos locais com formato versionado

**Decisão proposta** — Usar a extensão `.aio` com conteúdo JSON em UTF-8 e formato versionado de forma independente do aplicativo, hoje na versão `10`. A estrutura está no [esquema JSON](formato/aio-v10.schema.json), com um [circuito de selo de exemplo](exemplos/selo.aio). Gravar os dados do documento definidos em ADR-002. Excluir o histórico, o estado da janela, as redes compiladas e os estados da simulação.

- **Abertura** — Ler em memória temporária, verificar a versão e validar a estrutura antes de substituir o documento ativo. Arquivos corrompidos, versões futuras e tipos desconhecidos produzem mensagens específicas e preservam o projeto atual. Um esquema conhecido com terminais ainda livres pode ser aberto e editado.
- **Limites** — Recusar, antes de interpretar o JSON, arquivos com mais de 16 MiB. O formato limita a 5.000 componentes, 10.000 junções, 20.000 fios, 256 pontos por fio e 100.000 pontos no total. O total de pontos não é expresso no esquema JSON e é conferido na leitura. O editor aplica os mesmos limites. Identificadores repetidos e referências inexistentes, que o esquema JSON não verifica, também invalidam o arquivo.
- **Tamanho de saída** — Um projeto dentro das contagens sempre cabe no limite de bytes. O pior caso calculado na forma canônica é de 11,9 MiB. Por isso o editor só confere contagens e não serializa o projeto a cada edição. Um teste grava o pior caso e o reabre. Sem o total de pontos, os limites anteriores permitiam 136 MiB.
- **Forma canônica** — Gravar uma entidade por linha, em ordem de ID dentro de cada coleção, com campos em ordem fixa. O mesmo documento produz sempre os mesmos bytes, o que permite comparar versões linha a linha. A leitura aceita qualquer ordem e espaçamento.
- **Leitura estrita** — Ler primeiro apenas `version`, para que uma versão futura não seja relatada como arquivo corrompido. Depois, ler a estrutura da versão com `deny_unknown_fields`. Um `Option` comum do `serde` aceita `null`: o campo `coil` precisa de desserialização própria para recusá-lo.
- **Versões** — A versão 2 acrescentou `source.battery`, `signal.siren` e `signal.buzzer`. A versão 3 acrescentou `switch.maintained.no`, `switch.maintained.nc`, `button.mushroom.no` e `button.mushroom.nc`. A estrutura é a da [versão 1](formato/aio-v1.schema.json), e as três compartilham o mesmo DTO. A versão 4 acrescentou `protection.fuse.i`, `switch.disconnector.i`, `protection.fuse_disconnector.i`, `protection.mcb.i` e `protection.motor_breaker.i`. A versão 5 acrescentou `switch.manual.i`, `switch.limit.no`, `switch.limit.nc` e os detectores de dois fios `detector.thermostat.*`, `detector.vacuum.*`, `detector.pressure.*`, `detector.magnetic.2w.*`, `detector.capacitive.2w.*`, `detector.inductive.2w.*` e `detector.photo.2w.*`, cada um NA e NF. A versão 6 acrescentou os polos avulsos `source.dc.plus` e `source.dc.minus`, de um terminal cada, `power.resistor.i` e `detector.photo.emitter`. A versão 7 acrescentou os dispositivos de vários polos (`protection.fuse.*`, `switch.disconnector.*`, `protection.fuse_disconnector.*`, `protection.mcb.*`, `protection.motor_breaker.*`, em `ii`, `iii`, `in` e `iiin`; `protection.rcd.in` e `protection.rcd.iiin`; `switch.manual.ii`, `.iii` e `.iiii`), os polos de contator `contactor.i` a `contactor.iiii`, os contatos NA+NF e comutados (`*.no_nc` e `*.co` de `contact.aux`, `button.momentary`, `button.mushroom`, `switch.maintained` e `switch.limit`), os detectores de três fios `detector.{magnetic,capacitive,inductive,photo}.{npn,pnp}.{no,nc}` e os bornes `terminal_block.*`. A versão 8 não acrescentou tipos: acrescentou a cor de um componente, em `params.color`, e o tipo de condutor de um fio, no campo `conductor`. A versão 9 acrescentou o relé térmico e as quatro famílias de cabos e conectores com vias independentes, de 2 a 5 vias. O DTO da versão 8 também lê a versão 9, pois os campos são os mesmos. Um projeto de versão anterior abre e, ao ser salvo, passa à 9, que versões anteriores do aplicativo recusam. A versão 10 acrescentou `on_ms` e `off_ms` em `params` da bobina temporizadora ([ADR-018](#adr-018--contatos-temporizados-pelo-tempo-da-bobina)). Um projeto de versão 1 a 9 abre e, ao ser salvo, passa à 10. A versão 11 acrescentou `coil.latching` e `signal.pulse_counter` ([ADR-019](#adr-019--contador-de-pulsos-e-bobina-biestável)). Um projeto de versão 1 a 10 abre e, ao ser salvo, passa à 11. A versão 12 acrescentou as alimentações `source.ac.*`, a tomada `supply.socket` e os limitadores `protection.spd.in` e `protection.spd.iiin` ([ADR-020](#adr-020--corrente-alternada-simbólica-terra-e-curtos)). Um projeto de versão 1 a 11 abre e, ao ser salvo, passa à 12. A versão 13 acrescentou os motores `motor.ac.1ph`, `motor.ac.3ph` e `motor.ac.3ph.star_delta` ([ADR-021](#adr-021--motores-de-corrente-alternada)). Um projeto de versão 1 a 12 abre e, ao ser salvo, passa à 13. A versão 14 acrescentou `supply.transformer`, `power.autotransformer.iii` e `power.resistor.iii` ([ADR-022](#adr-022--transformadores-e-resistor-trifásico)). Um projeto de versão 1 a 13 abre e, ao ser salvo, passa à 14. A versão 15 acrescentou `motor.dc.pm`, `motor.dc.separate` e `motor.brake` ([ADR-023](#adr-023--motores-de-corrente-contínua-e-freio)). Um projeto de versão 1 a 14 abre e, ao ser salvo, passa à 15. A versão 16 acrescentou `motor.ac.two_speed`, `motor.ac.dahlander`, `motor.ac.wound_rotor` e `motor.ac.3ph.as_1ph` ([ADR-024](#adr-024--motores-de-várias-velocidades-e-de-rotor-bobinado)). Um projeto de versão 1 a 15 abre e, ao ser salvo, passa à 16. A versão 17 acrescentou `motor.stepper.bipolar` e `motor.stepper.unipolar` ([ADR-025](#adr-025--motores-de-passo)). Um projeto de versão 1 a 16 abre e, ao ser salvo, passa à 17. A versão 18 acrescentou `params.terminals`, o número de exibição de cada terminal renomeado ([ADR-026](#adr-026--número-de-exibição-dos-terminais)). Um projeto de versão 1 a 17 abre e, ao ser salvo, passa à 18. A versão 19 acrescentou os detectores NPN e PNP de quatro fios ([ADR-030](#adr-030--detectores-de-quatro-fios)). Um projeto de versão 1 a 18 abre e, ao ser salvo, passa à 19. A versão 24 acrescentou `title_block`, o carimbo da folha ([ADR-036](#adr-036--folha-em-pdf-e-impressão)).
- **Parâmetros** — `params` só admite `color`, de 1 a 32 caracteres `[A-Za-z0-9_-]`, e o catálogo só aceita as cores que o tipo lista: hoje, `red`, `green` e `amber` em `lamp.pilot`. Sem `color`, vale a cor padrão do tipo. O fio tem o campo `conductor`, com a mesma forma, e o catálogo aceita `phase`, `neutral`, `earth`, `plus` e `minus`. Sem ele, o fio é comum. Um `null` explícito nos dois é erro de arquivo, como o de `coil`. Cor e condutor só marcam o desenho: o motor não os usa, e as três cores de sinalizador acendem do mesmo jeito. Um fio retirado e religado por uma organização automática passa o tipo ao fio que sai do mesmo terminal.
- **Gravação** — Seguir a sequência de gravação atômica abaixo. Se a operação falhar, preservar o arquivo anterior e manter a indicação de alterações pendentes.
- **Evolução** — Qualquer mudança no que o arquivo aceita, inclusive um novo tipo de componente, incrementa `version`. O aplicativo lê a versão atual e as anteriores e grava a atual. Uma versão antiga do aplicativo recusa arquivos de versão nova.
- **Tipos de arquivo** — `argio-storage` usa estruturas próprias para cada versão (DTO), separadas dos tipos do domínio, e converte uma versão na seguinte antes de construir o `Document`. Manter exemplos de cada versão para testar leitura e migração.
- **Alteração externa** — Guardar o SHA-256 do conteúdo lido ou gravado. O hash padrão da biblioteca do Rust não serve, pois pode mudar entre versões e o valor é persistido na recuperação. Antes de salvar, comparar com o destino. Se diferir ou o arquivo tiver sumido, perguntar antes de sobrescrever. A verificação não elimina uma alteração feita entre a comparação e a substituição.
- **Cópia anterior** — Antes de substituir um destino válido, preservar seu conteúdo em `<nome>.aio.bak`, também por gravação atômica. Se isso falhar, não substituir o destino. Um destino corrompido não é copiado, para não apagar a última versão boa. Se o destino for um link, a cópia fica ao lado do arquivo apontado. Um link no lugar da cópia é substituído, e não seguido: ele poderia levar a gravação para fora da pasta do projeto. A cópia recebe as permissões do projeto, para que um projeto privado não tenha uma versão anterior legível por outros usuários.

**Recuperação** — Cada janela grava um arquivo próprio, `<id-da-sessão>.aio-recovery`, no diretório de dados do aplicativo. O envelope tem `format: "aio-recovery"`, versão, ID da sessão, caminho e hash do arquivo de origem (ausentes se nunca salvo), data e o documento `.aio`. O limite é o do documento mais 64 KiB. Cada sessão mantém um arquivo de trava, `<id-da-sessão>.lock`, com `File::try_lock`. Só são oferecidas, ou apagadas, cópias cuja trava possa ser obtida.

- O ID nunca se repete: iniciar uma sessão com um ID que já tenha trava falha.
- Ao encerrar, apagar primeiro a cópia e depois a trava. Uma trava sem cópia é inofensiva e pode sobrar após um encerramento à força.
- Depois de recuperar, apagar a cópia antiga somente quando a nova sessão já tiver gravado a sua.
- Omitir o caminho de origem se ele não for texto Unicode ou passar de 8 KiB. O documento é recuperado como nunca salvo.

**Gravação atômica**

1. Se o destino for um link simbólico, resolver o caminho e gravar sobre o alvo. Se o destino for somente leitura, recusar a gravação: `rename` substituiria o arquivo mesmo assim.
2. Criar um arquivo temporário de nome único, sem sobrescrever outro, no mesmo diretório do destino. Copiar as permissões do destino, se ele existir.
3. Escrever o conteúdo e chamar `File::sync_all` (`fsync` no Linux, `F_FULLFSYNC` no macOS, `FlushFileBuffers` no Windows). Tratar o erro como falha. Fechar o arquivo.
4. Substituir o destino:
   - **Todos** — `std::fs::rename`, sem apagar o destino antes.
   - **Arquivo que não pode existir** — `std::fs::hard_link`, que falha se o nome já estiver em uso, e depois apagar o temporário. `rename` substituiria um arquivo criado por outro programa durante a gravação. Onde não há links físicos, como em FAT, conferir de novo logo antes do `rename`, o que deixa um intervalo mínimo.
   - **Linux e macOS** — Em seguida, `sync_all` no diretório.
   - **Windows** — Em violação de compartilhamento ou acesso negado (antivírus, indexador), tentar de novo por até 2 segundos.
5. Em falha antes da substituição, apagar o temporário. Se a falha for o `sync_all` do diretório, o conteúdo novo já está no destino: avisar que a durabilidade não foi confirmada e manter a pendência.

No Rust 1.100.1, `std::fs::rename` chama `MoveFileExW` com `MOVEFILE_REPLACE_EXISTING` no Windows. Uma chamada própria só acrescentaria `MOVEFILE_WRITE_THROUGH`, cuja garantia a [documentação](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexw) descreve em termos de cópia e exclusão. Esse ganho incerto não justifica manter código `unsafe` no projeto. A resistência a queda de energia na substituição no mesmo volume não deve ser presumida. Em pastas de rede ou sincronizadas, não há garantia de atomicidade.

A troca de nome cria um arquivo novo no lugar do antigo. As permissões são copiadas, mas dono, ACLs, atributos estendidos e links físicos não são preservados. Um encerramento à força pode deixar um temporário `.argio-*.tmp` na pasta, sem afetar o destino.

**Alternativas e consequências** — `ReplaceFileW` preserva mais atributos do arquivo original, mas tem estados de falha parcial que exigiriam recuperação própria. Um formato binário compacto reduziria o tamanho de alguns arquivos. JSON facilita inspecionar vínculos e comparar projetos de teste. Se projetos futuros incorporarem recursos grandes, reavaliar o formato usando medições de tamanho e tempo de abertura.

**Verificação** — Executar [CA-06](PRD.md#cenários-de-aceite), testar uma versão futura, um arquivo acima do limite e uma falha de gravação em cada etapa da sequência, em Windows, Linux e macOS. Verificar que o último arquivo válido permanece legível.

Os testes fazem falhar cada operação da sequência e encerram processos à força durante a gravação. Sempre restou um arquivo completo em Windows, Linux e macOS, na integração contínua. Queda de energia não foi testada.

## ADR-006 — Núcleo comum e distribuição por plataforma

**Decisão proposta** — Adotar Rust 1.100.1 como versão de referência. O compilador local confirmou essa versão em Linux x86_64. A compatibilidade das dependências e dos demais destinos ainda precisa ser demonstrada por compilação e testes.

Usar o mesmo núcleo e os mesmos arquivos de referência em todos os sistemas. Automatizar formatação, análise estática, testes e compilação antes de gerar os [pacotes do PRD](PRD.md#qualidade-e-distribuição). Executar o exercício de referência a partir de cada pacote em seu sistema de destino e verificar ambas as arquiteturas da edição Universal.

Todos os pacotes incluem as mesmas traduções. O protótipo com `egui` (ADR-010) deve demonstrar a troca de idioma com um projeto aberto, a leitura de textos acentuados e a adaptação de menus e diálogos a traduções mais longas com escala de 200%.

**Alternativas e consequências** — Manter implementações distintas por sistema permitiria adaptações locais mais amplas, com maior risco de divergência na leitura de arquivos e na simulação. Com o núcleo comum, as adaptações ficam concentradas na interface e no empacotamento. Cada entrega ainda requer validação própria.

**Primeiro marco: protótipo gráfico** — Antes de implementar `argio-desktop`, validar a biblioteca escolhida na [ADR-010](#adr-010--interface-com-egui-0381) em um protótipo descartável. O núcleo sem interface pode ser desenvolvido em paralelo.

A janela foi escrita direto em `argio-desktop`, sem o protótipo separado, e só foi executada em Linux. Os itens da verificação da ADR-010 continuam pendentes em Windows e macOS. Os diálogos de abrir e salvar usam `rfd`, criado na thread da janela, como o macOS exige, e esperado em outra com `pollster`. Os testes da janela usam `egui_kittest`, na mesma versão do `egui`, e rodam sem tela.

**Distribuição proposta**

- **macOS** — Entregar `.app` dentro de `.dmg`, um para Apple Silicon e um Universal.
- **Integração contínua** — GitHub Actions com execução em Windows, Linux e macOS, e versão do Rust fixada em `rust-toolchain.toml`.
- **Assinatura** — Conforme a [ADR-012](#adr-012--assinatura-e-publicação-dos-pacotes). Sem conta Apple Developer ou certificado para Windows, os pacotes desses sistemas são apenas de teste e identificados como não assinados pelo sistema.
- **Windows e macOS** — `cargo-packager` é a ferramenta candidata para `.msi`, `.app` e `.dmg`. Ainda não foi testada neste projeto.

**Pacotes de Linux** — `packaging/linux/build.sh` gera `.deb`, `.rpm` e `.AppImage` para x86_64, e `packaging/linux/test.sh` os usa em sistemas limpos. Tudo ocorre em contêineres, e nenhuma ferramenta é instalada no computador.

- **Uma árvore de arquivos para os três** — Os dois executáveis, o ícone, a entrada no menu, a associação com `.aio`, a licença, os avisos do ArgIO e os avisos de licença de terceiros. Os textos ficam em `/usr/share/licenses/argio`, e não em `/usr/share/doc`, que instalações enxutas do Ubuntu descartam.
- **Ferramentas** — `dpkg-deb` e `rpmbuild`, as oficiais de cada formato. O `cargo-packager` 0.11.8 foi descartado para Linux porque, para gerar o AppImage, baixa e executa três programas sem conferir o hash. O `cargo-generate-rpm` 0.21.1 foi descartado porque não consegue declarar uma pasta, e a remoção do pacote deixava uma vazia.
- **AppImage** — A árvore compactada com `mksquashfs`, depois do [programa que a abre](https://github.com/AppImage/type2-runtime), publicado pelo projeto AppImage e fixado por hash. Ele contém a `libfuse`, com licença LGPL-2.1, e os avisos dele acompanham o pacote. Por um link chamado `argio`, o mesmo arquivo executa a linha de comando.
- **Fontes da `libfuse`** — A biblioteca está dentro do programa que abre o AppImage, sob a LGPL-2.1.
  O código dela e o desse programa são baixados com hash fixo e acompanham a entrega.
- **Compatibilidade** — A compilação ocorre em Debian 12, e o executável pede glibc 2.35 ou mais nova. O teste instala o `.deb` em Debian 13 e Ubuntu 24.04, o `.rpm` em Fedora 44, e abre o AppImage em Ubuntu 24.04 e Fedora 44. Usa X11, e repete o `.deb` em Debian 13 sobre o compositor Wayland `weston`. Em cada caso, a janela também abre em espanhol e em inglês.
- **Bibliotecas do sistema** — As de janela, teclado, fontes e vídeo são abertas pelo nome durante a execução. As ferramentas não as percebem, e por isso estão escritas em `packaging/linux/control` e `packaging/linux/argio.spec`. O AppImage supõe que o sistema já as tem. A do Vulkan é só recomendada: sem ela, a janela usa OpenGL.

**Decisões pendentes** — Licença do projeto (a definir antes de publicar código ou pacotes e antes de escolher dependências com restrições de licença), contratação dos certificados, sistemas e arquiteturas mínimos, ícone definitivo e ferramentas de empacotamento de Windows e macOS.

## ADR-007 — Internacionalização da interface (i18n)

**Decisão proposta** — Concentrar a localização em um módulo de `argio-desktop`. Incluir no executável um catálogo de mensagens em UTF-8 por idioma, com chaves estáveis. O aplicativo deve conseguir apresentar a tela de recuperação e os erros de abertura no idioma escolhido antes de carregar qualquer projeto.

**Mecanismo** — Usar um leitor próprio, no módulo `i18n` de `argio-desktop`. Cada catálogo é um arquivo de texto com uma linha `chave = texto` por mensagem, e `{nome}` marca um valor. Cada mensagem é um método de `Texts`, com um parâmetro para cada valor. A comparação foi feita em 17/12/2026 com `fluent-bundle` 0.16.0:

| Critério | Solução própria | `fluent-bundle` |
| --- | --- | --- |
| Argumentos nomeados | Parâmetros do método. Esquecer um não compila. | Conferidos só ao formatar a mensagem. |
| Plural | Uma forma por linha (`[one]`, `[other]`), pelas regras do Unicode CLDR para números inteiros nos três idiomas | Completo, para qualquer idioma |
| Texto ausente | Chave inexistente não compila. Os testes comparam os três catálogos com a lista de mensagens. | Precisaria de um teste equivalente |
| Troca sem reiniciar | Sim | Sim |
| Texto do usuário | Entra em uma única passagem e nunca é interpretado | Não é interpretado. Por padrão, recebe marcas invisíveis de direção. |
| Dependências novas | Nenhuma | Sete crates |

O leitor próprio tem poucas linhas porque há quatro mensagens com plural e três idiomas com regras simples. Reavaliar `fluent` se entrar um idioma com outras formas de plural, com gênero variável ou escrito da direita para a esquerda.

O idioma do sistema vem de `sys-locale` 0.3 (MIT ou Apache-2.0), que o `eframe` já trazia. Ela lê as variáveis de ambiente em Linux e chama o sistema em Windows e macOS. O `deny.toml` impede outros crates do ArgIO de usá-la.

**Seleção de idioma** — Resolver a preferência da [primeira versão](PRD.md#internacionalização-i18n) na inicialização e sempre que o usuário mudar a opção.

1. Usar a escolha manual se ela corresponder a um catálogo disponível (`pt-BR`, `es` ou `en`). Uma preferência inválida equivale a seguir o sistema.
2. No modo automático, considerar só o primeiro idioma informado pelo sistema, em qualquer variante. Mapear `pt` para `pt-BR`, `es` para `es` e `en` para `en`. Se não houver correspondência, usar inglês.
3. Usar `en` como catálogo de referência. Quando faltar uma tradução, buscar apenas aquela mensagem em inglês. Se a chave também faltar em inglês, exibir uma mensagem genérica de recurso indisponível, sem a chave. Os testes impedem a publicação nesse caso.

**Preferência do usuário** — O desktop solicita a `argio-app` a leitura e a gravação da preferência local por meio de `argio-storage`. Ela fica em `preferencias.json`, na pasta de dados do usuário, com até 4 KiB, leitura estrita e gravação atômica. Um arquivo ausente ou inválido equivale a seguir o sistema. Se a gravação falhar, a escolha vale só naquela sessão, e a barra de estado avisa. O módulo `i18n` do desktop resolve o idioma e seleciona as traduções. Ao trocar de idioma, atualizar os textos visíveis, inclusive diagnósticos já apresentados e nomes acessíveis, sem recriar o editor ou reiniciar a simulação. A troca não gera comando de edição, alteração pendente ou cópia de recuperação.

**Mensagens e dados** — O núcleo fornece códigos de diagnóstico, argumentos nomeados e referências aos elementos afetados. A interface escolhe a mensagem e formata o texto completo, com plurais e números adequados ao idioma. Assim, um erro de vínculo continua apontando para o mesmo contato mesmo quando a frase muda. Os rótulos do usuário entram como valores literais.

O catálogo de componentes fornece chaves de tipo independentes do idioma. No [circuito de selo](exemplos/selo.aio), o botão de parada mantém o tipo `button.momentary.nc` e o rótulo `S0` em qualquer idioma. A descrição e a sigla apresentadas pela interface acompanham a tradução.

| Português (Brasil) | Español | English |
| --- | --- | --- |
| Botão normalmente fechado (NF) | Pulsador normalmente cerrado (NC) | Normally closed push button (NC) |

O [formato `.aio`](formato/aio-v18.schema.json) e as cópias de recuperação preservam as chaves, os valores numéricos e os textos do autor. A preferência de idioma fica fora desses arquivos.

**Alternativas e consequências** — Traduzir mensagens dentro do motor exigiria consultar o idioma durante a simulação e refazer diagnósticos na troca de idioma. Centralizar a apresentação permite testar o núcleo pelos códigos e identificadores. As traduções incorporadas funcionam sem rede, e sua atualização exige distribuir uma nova versão do aplicativo.

**Verificação** — A integração contínua deve verificar se todas as chaves usadas pelo aplicativo existem em inglês e comparar as chaves e os argumentos nomeados dos três catálogos. Traduções ausentes, vazias ou com argumentos incompatíveis impedem a publicação. Simular a ausência de uma mensagem em um catálogo de teste. Procurar no código da janela textos visíveis que não passem pelo catálogo. Nas telas principais, conferir em cada idioma que nenhum texto sai cortado ou por cima de outro, no tamanho normal e no mínimo da janela. Executar os [cenários CA-14 a CA-16](PRD.md#cenários-de-aceite) com os pacotes de cada plataforma.

## ADR-008 — Concorrência e estado salvo

**Contexto** — `sync_all` e as novas tentativas no Windows podem levar segundos. O salvamento automático não pode interromper a edição, e uma alteração feita durante uma gravação não pode ser dada como salva.

**Decisão proposta**

- `argio-app` altera o documento ativo apenas na thread da interface.
- O projeto ativo é um `Arc<CheckedDocument>`. Enviar uma cópia à gravação é um `Arc::clone`. A edição usa `Arc::make_mut`, que só copia o documento se uma gravação ainda o estiver usando. Essa cópia levou 0,2 ms no projeto de referência e 8 ms no grande.
- `argio-app` coordena uma thread de E/S que recebe pedidos por canal, em fila, com esse `Arc` e sua revisão. Abertura, recuperação e cálculo de hash também ocorrem nela, para que um disco lento não congele a janela. A thread chama `argio-storage` e devolve o resultado por outro canal. Não usar runtime assíncrono, exceto em `argio-cli` para o servidor MCP ([ADR-014](#adr-014--linha-de-comando-e-servidor-mcp)).
- Ao iniciar a aplicação, `argio-desktop` fornece uma função de notificação que a thread de E/S pode chamar. Primeiro a thread enfileira o resultado, inclusive em caso de erro. Depois chama a função para acordar a interface. O aviso não contém dados do projeto. No próximo quadro, a aplicação processa os resultados disponíveis na thread da interface.
- Os pedidos de um assistente conectado à janela chegam por threads próprias e usam o mesmo aviso. Só a thread da interface os aplica ao projeto ([ADR-015](#adr-015--assistente-no-projeto-aberto-na-janela)).
- Cada estado do histórico tem um número de revisão. Desfazer e refazer restauram o número correspondente, e uma edição nova cria um número nunca usado. Há alterações pendentes quando a revisão atual difere da última revisão gravada.
- Ao terminar um salvamento, registrar como gravada a revisão da cópia, não a atual. Se o sistema não confirmar a gravação, nenhuma revisão conta como gravada, nem a anterior, porque o arquivo já não a contém.
- Se um salvamento falhar depois de outro projeto se tornar o ativo, só informar a falha. Oferecer a substituição gravaria o projeto errado no arquivo.
- Havendo gravação em andamento, ou se a revisão atual já estiver na recuperação, pular o ciclo do salvamento automático.
- Um salvamento pedido durante outro espera o primeiro terminar, pois o conteúdo esperado no arquivo depende dele. Só o último pedido em espera é mantido.
- Se o projeto mudar enquanto outro arquivo é aberto, cancelar a abertura, para não descartar a mudança. De dois arquivos pedidos em seguida, abrir só o último.
- Se desfazer levar o projeto de volta ao que está no arquivo, apagar a cópia de recuperação.
- Ao fechar, a janela continua respondendo enquanto a fila termina e oferece fechar sem esperar. Uma pasta de rede indisponível não pode prender o aplicativo.
- Se a thread de E/S entrar em pânico, o canal se desconecta. A aplicação trata isso como falha de gravação, mantém as alterações pendentes e inicia outra thread. Manter `panic = "unwind"`.
- A simulação roda na thread da interface. No protótipo, uma cadeia de 250 relés estabilizou em 3 ms, e uma de 2.499, em 228 ms. O primeiro valor atende com folga à meta de 100 ms. Se o [CA-13](PRD.md#cenários-de-aceite) não for atendido, movê-la para outra thread em nova ADR.

**Alternativas e consequências** — Um `Mutex` em torno do documento faria a gravação disputar acesso com a edição. Copiar o documento a cada salvamento seria mais simples, mas faria a thread da interface pagar a cópia mesmo sem edição simultânea. Uma cópia custa memória, limitada pelo tamanho máximo do projeto. A meta de resposta vale para o projeto de referência, não para o tamanho máximo aceito.

**Verificação** — Executar [CA-20 a CA-22 e CA-27](PRD.md#cenários-de-aceite). Os testes de `crates/argio-app/tests/workspace.rs` substituem a função de notificação por um sinal e só consultam o resultado depois do aviso, no sucesso e na falha. Os de `crates/argio-desktop` usam a janela com um disco parado, que ela não espera, e com a thread derrubada.

## ADR-009 — Padrões de código e testes

**Contexto** — O projeto começa sem código. Fixar as regras antes evita correções em massa depois.

**Decisão proposta**

- Operações falíveis retornam `Result`. Crates de biblioteca definem erros tipados com `thiserror`; `anyhow` fica restrito ao binário `argio-desktop`. Diagnósticos de circuito são dados, não erros.
- Nenhum crate do projeto contém `unsafe`. Precisar dele exige uma nova ADR.
- Os lints abaixo valem para todo o workspace. Cada crate declara `[lints] workspace = true`. Exceções usam `#[expect(..., reason = "...")]` no menor escopo possível.

```toml
[workspace.lints.rust]
unsafe_code = "forbid"

[workspace.lints.clippy]
all = { level = "warn", priority = -1 }
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
wildcard_enum_match_arm = "deny"
match_wildcard_for_single_variants = "deny"

[profile.release]
lto = "thin"
codegen-units = 1
overflow-checks = true
debug = "line-tables-only"
```

- As entregas são compiladas com `--remap-path-prefix` para a pasta do projeto, `~/.cargo` e a instalação do Rust, e o empacotamento de Linux recusa um executável que ainda tenha um desses caminhos. Sem isso, o executável contém caminhos da máquina que o gerou. A opção `trim-paths` do Cargo faria o mesmo, mas ainda não é estável na versão 1.100.1. Em um programa mínimo com o perfil acima, em Linux, os textos com a pasta pessoal caíram de 88 para zero, e duas pastas da mesma máquina geraram executáveis idênticos.
- Em `clippy.toml`, `allow-unwrap-in-tests`, `allow-expect-in-tests` e `allow-panic-in-tests` ficam ativos.
- `overflow-checks` fica ligado também na versão publicada: um erro aritmético deve parar a operação, não corromper coordenadas em silêncio.
- Itens `pub` dos contratos entre crates têm documentação, com a seção `# Errors` quando retornam `Result`.
- Relógio, gerador de IDs e disco são recebidos como dependência. `argio-domain`, `argio-catalog` e `argio-simulation` não acessam nenhum deles.
- Preferir generics a `Box<dyn Trait>` quando o tipo for conhecido na compilação. Otimizações que dificultem a leitura exigem medição antes e depois.
- `argio-storage` acessa o disco por uma trait, com implementação real e outra de testes que falha em cada etapa da gravação.
- Integração contínua, somente em tags de versão por causa do custo, e no computador de quem desenvolve a cada mudança: `cargo fmt --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --locked` e `cargo deny check`, configurado conforme a [ADR-011](#adr-011--auditoria-e-cadeia-de-suprimentos).

**Testes**

| Tipo | Cobre |
| --- | --- |
| Propriedade (`proptest`) | Aplicar e desfazer devolve o documento original e os mesmos bytes gravados. Permutar as coleções não muda resultados. Gravar e ler preserva o documento. Uma mudança recusada não altera nada. O critério de série coincide com a força bruta em grafos pequenos. |
| Conformidade | Um mesmo conjunto de arquivos válidos e inválidos é verificado contra o esquema JSON e o leitor, com as diferenças esperadas declaradas. |
| Fuzzing (`cargo-fuzz`) | Os leitores de `.aio`, de recuperação e de preferências não entram em pânico, e um projeto aceito volta igual depois de gravado. Tarefa semanal em Linux, no crate `fuzz/`, fora do workspace, porque a `libfuzzer-sys` compila C++ e a documentação do `cargo-fuzz` exclui o Windows. Cada falha encontrada vira um teste comum. |
| Falhas | Cada etapa da gravação preserva o último arquivo válido. |
| Desempenho (`criterion`) | Abertura, gravação e evento de simulação no projeto de referência, gerado por código com semente fixa. Um teste comum confere que ele tem o tamanho do PRD, segue as regras do desenho e simula. |

Medir cobertura com `cargo llvm-cov` e publicar o relatório, sem meta obrigatória na primeira versão. Comparar resultados do `criterion` somente entre execuções na mesma máquina. Eles não bloqueiam a integração contínua, cujas máquinas variam.

**Diagnóstico sob demanda** — Quando um limite do PRD falhar, usar `cargo flamegraph` ou `perf` em Linux, Instruments em macOS e `heaptrack` ou `dhat` para memória. Se o executável crescer sem explicação, usar `cargo-bloat` e `cargo-llvm-lines`. São ferramentas da máquina de quem investiga, sem etapa na integração contínua. O [guia de ferramentas](FERRAMENTAS.md#somente-quando-houver-problema) indica qual usar em cada sintoma.

**Fora da primeira versão** — Miri e os sanitizers procuram erros em código `unsafe` e em ligações com C, que os crates do projeto não têm. Por isso, o `cargo-fuzz` roda com `-s none`, o que também dispensa o Rust nightly. Uma ADR que permita `unsafe` deve incluir o Miri. `hyperfine` mede programas que terminam sozinhos e não serve para a inicialização de uma janela.

**Alternativas e consequências** — Uma meta fixa de cobertura daria um número simples, mas não garantiria os casos de falha listados. Negar `unwrap` exige mais tratamento explícito.

## ADR-010 — Interface com egui 0.38.1

**Ver também** — Até 22/12/2026, a versão em uso é a da [ADR-013](#adr-013--egui-0380-até-22122026).

**Contexto** — O editor precisa de área de desenho própria, teclado completo, acessibilidade e o mesmo comportamento em Windows, Linux e macOS.

**Decisão** — Usar `egui` e `eframe` na versão `=0.38.1`, somente em `argio-desktop`, com as features padrão do `eframe` (que incluem `accesskit` e o renderizador `wgpu`). Não ativar a feature `persistence`: projetos, recuperação e preferências seguem a gravação de `argio-storage`. Versionar o `Cargo.lock`.

A versão foi publicada em 15 de dezembro de 2026, sob MIT ou Apache-2.0, e declara Rust mínimo 1.95. Um aplicativo de teste com as chamadas abaixo compilou com Rust 1.100.1 em Linux x86_64. Ele não foi executado, e Windows e macOS não foram verificados.

**Como a interface imediata afeta o desenho**

- O `egui` redesenha a interface a partir do estado consultado em `argio-app`. A aplicação mantém o documento ativo, o histórico e a sessão. Os widgets usam essas consultas para desenhar o quadro.
- O desktop implementa a função de notificação da [ADR-008](#adr-008--concorrência-e-estado-salvo) com `request_repaint` e usa `request_repaint_after` para agendar a próxima verificação de salvamento automático. Assim, os tipos do `egui` ficam restritos ao desktop.
- Teclado vem de `Event::Key`, ignorando `repeat`. `Event::WindowFocused(false)` e `Event::PointerGone` alimentam a liberação dos botões. `PointerGone` indica que o ponteiro saiu, não que o botão foi solto: a liberação fora da janela precisa ser testada em cada sistema.
- Consumir os atalhos mais específicos primeiro (`Ctrl+Shift+Z` antes de `Ctrl+Z`), pois `consume_key` ignora um `Shift` extra.
- A área de desenho usa `set_focus_lock_filter` para receber `Tab`, setas e `Esc`. Deve haver saída do foco por `F6`.
- Com um campo de texto em foco, `Ctrl+Z` desfaz o texto, não o documento.
- Ao pedir o fechamento com alterações pendentes, enviar `ViewportCommand::CancelClose` e apresentar a confirmação.
- Símbolos desenhados pelo aplicativo não aparecem sozinhos para leitores de tela. Criar os nós com `accesskit_node_builder` para componentes e terminais.

**Alternativas e consequências** — A comparação entre bibliotecas prevista antes foi dispensada por escolha do projeto. O `egui` tem aparência própria, sem controles nativos, e atualizações entre versões podem exigir ajustes. Diálogos de abrir e salvar precisam de outra dependência; `rfd` é a candidata, ainda não verificada. Máquinas sem suporte adequado ao `wgpu` podem exigir o renderizador `glow`.

**Verificação** — O protótipo deve aprovar, nos três sistemas: grade, zoom, arraste, encaixe, troca de estados, alta densidade, escala de 200%, Shift+clique, soltar fora da janela, perda de foco, navegação por teclado, leitor de tela em um componente desenhado, inicialização em máquina virtual, pacote inicial e os [limites de desempenho](PRD.md#desempenho). Uma reprovação sem contorno reabre esta decisão.

## ADR-011 — Auditoria e cadeia de suprimentos

**Contexto** — Uma pessoa de fora deve conseguir responder, sem depender de quem escreveu o código: qual requisito cada teste cobre, por que cada decisão foi tomada, o que entrou no executável e o que o aplicativo faz com arquivos não confiáveis.

**Decisão proposta**

| Pergunta | Evidência mantida no repositório ou na entrega |
| --- | --- |
| O requisito foi testado? | [Matriz de rastreabilidade](PRD.md#rastreabilidade) e testes com o ID no nome, como `ca_17_focus_loss_releases_together`. Um teste de `argio-tools` lê o PRD e falha se um CA não tiver teste automatizado nem motivo registrado na lista de exceções, se um requisito não tiver cenário ou se um cenário faltar na matriz. Os cenários da lista precisam de verificação manual na versão. |
| O que cada diagnóstico significa? | Códigos estáveis, nunca reutilizados, em um único `enum` de `argio-tools`, com uma [tabela](CODIGOS.md) gerada a partir dele. Um teste falha se ela estiver desatualizada. |
| O que entrou no executável? | `Cargo.lock`, lista de componentes (SBOM) em CycloneDX, avisos de licença de terceiros e hash SHA-256 de cada pacote. A lista de dependências também vai dentro do executável, com `cargo-auditable`. |
| As dependências são aceitáveis? | `cargo deny check` para vulnerabilidades, licenças, origens e crates proibidos, com as regras abaixo. `egui` e `eframe` só podem ser usados por `argio-desktop`. Dependência nova exige justificativa na revisão. |
| Uma versão já publicada ficou vulnerável? | Tarefa semanal com `cargo audit bin` sobre os executáveis das versões mantidas. |
| Quem gerou e quem aprovou o pacote? | Pacotes gerados apenas pela integração contínua a partir de uma tag assinada e aprovados conforme a [ADR-012](#adr-012--assinatura-e-publicação-dos-pacotes). Ações de terceiros fixadas por hash de commit e permissões mínimas no fluxo. |

**Regras de dependências** — Comandos e configuração no [guia de ferramentas](FERRAMENTAS.md).

- **Avisos** — `unmaintained = "all"`, `unsound = "all"` e `yanked = "deny"`. O padrão do `cargo-deny` só reprova avisos de crates sem manutenção ou com falhas de segurança de memória quando são dependências diretas, e apenas alerta sobre versões retiradas. Cada exceção registra o ID, o motivo e uma data de validade.
- **Origem** — `unknown-registry = "deny"` e `unknown-git = "deny"`.
- **Fuzzing** — A `libfuzzer-sys` 0.4.13 inclui código sob a licença NCSA, permissiva e ausente da lista de `deny.toml`. Ela só é usada por `fuzz/`, que tem o próprio `Cargo.lock` e nunca entra em um pacote. A lista do aplicativo não muda.
- **Espera de 7 dias** — `.cargo/config.toml` define `global-min-publish-age = "7 days"` em `[registry]`, recurso estável desde o Cargo 1.100. Versões recém-publicadas, onde um pacote comprometido costuma ser descoberto, ficam fora da resolução. Versões já presentes no `Cargo.lock` continuam aceitas. Uma correção de segurança urgente pode usar `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow` somente naquela atualização, com registro na revisão.

Situação em 16/12/2026, com o `Cargo.lock` de um aplicativo mínimo com `eframe` 0.38.1 (422 pacotes externos, somando todos os sistemas):

- Nenhuma vulnerabilidade conhecida na base RustSec. Há quatro avisos de crates sem manutenção: `ttf-parser`, `zvariant`, `zvariant_derive` e `zbus_names`. Chegam por `winit` e AccessKit em Linux e precisarão de exceção até que o `eframe` os substitua.
- A espera de 7 dias recusa o `eframe` 0.38.1 até 22/12/2026. Enquanto isso, vale a versão 0.38.0, conforme a [ADR-013](#adr-013--egui-0380-até-22122026). Ela traz 425 pacotes externos, os mesmos quatro avisos e nenhum pacote com menos de 7 dias.

**Adiados** — `cargo-vet` exige que uma pessoa revise ou isente cada versão. As auditorias públicas cobrem por volta de 39 dos 422 pacotes na versão exata, e isentar o restante não traria garantia. Reavaliar quando houver um segundo revisor. `cargo-geiger` conta usos de `unsafe` nas dependências, mas não diz se são incorretos: serve para comparar candidatas, não para reprovar uma entrega.

**Fronteiras de confiança** — São entradas não confiáveis: arquivos `.aio`, `.bak` e de recuperação, preferências, caminhos recebidos pelo sistema, texto colado, argumentos da linha de comando e pedidos MCP. Todas têm limite de tamanho, leitura estrita e erro tipado. O aplicativo não abre conexões de rede nem executa conteúdo de projetos.

**Registro local** — Usar `tracing` com arquivo rotativo de até 5 MiB no diretório de dados do aplicativo. Registrar versão, códigos de diagnóstico, duração de operações e pânicos. Não registrar rótulos, conteúdo de projetos nem caminhos completos. O arquivo só sai do computador se o usuário o enviar, como afirmam os [avisos](../LICENSES/AVISOS.md).

- **Lugar e tamanho** — `registro.log`, na pasta de dados da janela. Com 2,5 MiB, ele passa a se chamar `registro.anterior.log` e substitui o anterior. Assim, os dois juntos não passam de 5 MiB. O `tracing-appender` troca de arquivo por tempo, e não por tamanho, e por isso a troca é do `argio-storage`.
- **Conteúdo** — Só números e textos fixos do programa. De um pânico, entram o nome do arquivo de código e a linha, sem a mensagem, que pode citar o projeto. Os eventos de outras bibliotecas são descartados, porque podem conter caminhos. Um teste usa a janela com rótulos e nomes de arquivo conhecidos e confere cada valor registrado.
- **Falhas** — A gravação ocorre em uma thread própria. Se ela falhar, o aplicativo continua sem o registro e sem aviso.
- **Alcance** — Só a janela registra. A linha de comando já devolve o código e o motivo a quem a chamou.
- **Dependências** — `tracing` 0.1.44, que já chegava pelo `eframe`, e `tracing-subscriber` 0.3.23, com licença MIT.

**Alternativas e consequências** — Processos formais de certificação foram descartados: os [avisos](../LICENSES/AVISOS.md) excluem o uso em funções de segurança. O custo é manter a matriz, os avisos de licença e as versões fixadas a cada entrega. O aplicativo mínimo com `eframe` 0.38.1 já traz 275 pacotes em Linux, o maior item a auditar. Suas licenças declaradas são permissivas ou oferecem opção permissiva, e as fontes incluídas pedem também os avisos OFL-1.1 e Ubuntu Font.

**Verificação** — Antes da primeira entrega, percorrer um CA do requisito ao teste, ao commit e ao pacote usando apenas o repositório. A espera de 7 dias foi testada com o Cargo 1.100.1. O `cargo deny` 0.22.2 aprovou as dependências na integração contínua, com as quatro exceções registradas em [`deny.toml`](../deny.toml). Os pacotes de Linux são gerados com `cargo-auditable` 0.7.8, `cargo-cyclonedx` 0.5.10 e `cargo-about` 0.9.3. As três são ferramentas de entrega, instaladas só no contêiner, e não mudam as dependências do aplicativo. O `cargo audit bin` 0.23.0 leu a lista embutida dos executáveis já empacotados e encontrou só os quatro avisos acima.

## ADR-012 — Assinatura e publicação dos pacotes

**Contexto** — Quem baixa o ArgIO precisa saber que o pacote foi aprovado pelo projeto e não mudou no caminho. Um hash publicado ao lado do pacote não basta: quem trocar um troca o outro.

**Decisão proposta** — Usar duas camadas obrigatórias e uma opcional. Uma não substitui a outra.

| Camada | Responde | Onde |
| --- | --- | --- |
| Assinatura do sistema | O sistema operacional reconhece quem publicou? | Authenticode em Windows; Developer ID e notarização em macOS |
| `minisign` | O projeto aprovou exatamente estes arquivos, nesta versão? | Todos os pacotes, inclusive Linux e ZIP |
| Atestado do GitHub (opcional) | Qual commit e qual fluxo geraram o arquivo? | Repositório público, ou privado com GitHub Enterprise Cloud |

O `minisign` não evita os alertas do SmartScreen nem do Gatekeeper, que desconhecem essa assinatura.

**O que é assinado** — Um único `SHA256SUMS`, com os pacotes, o SBOM e os avisos de licença. O comentário confiável da assinatura contém o nome e a versão, como `argio 0.2.0`. Assinar cada pacote em separado foi descartado: no teste, um pacote antigo renomeado para a versão nova passou na verificação. Com a lista e a conferência da versão, foi recusado.

**Chave**

- Criada com senha (`minisign -G`) e usada somente no computador de quem aprova a entrega. Nunca entra na integração contínua. Assim, invadir o GitHub não basta para publicar um pacote com assinatura válida.
- Duas cópias de segurança fora da rede, em locais diferentes. A senha fica separada delas.
- A chave pública fica no repositório e em pelo menos um canal fora do GitHub.
- O `minisign` não tem validade nem revogação. Em troca planejada, a chave antiga assina a nova. Em vazamento, anunciar em todos os canais, retirar os pacotes afetados e assinar novamente com outra chave.

**Sequência de publicação**

1. Criar a tag assinada. A integração contínua testa e compila com `--locked`.
2. Aplicar a assinatura do sistema. Em macOS, notarizar e anexar o comprovante. Esta etapa altera os arquivos e, por isso, vem antes dos hashes.
3. Gerar SBOM, avisos e `SHA256SUMS`. Mostrar os hashes no registro da execução e anexar tudo a um rascunho de publicação.
4. Quem aprova baixa o rascunho, compara os hashes com o registro da execução, confere o commit da tag e executa o exercício de referência.
5. Assinar no próprio computador: `minisign -S -s argio.key -m SHA256SUMS -t 'argio 0.2.0'`.
6. Executar a verificação abaixo em outro computador. No GitHub, criar um rascunho, anexar todos os arquivos, incluindo `SHA256SUMS.minisig`, e só então publicar. Com as publicações imutáveis do GitHub habilitadas no repositório, os arquivos e a tag não podem ser trocados depois.

**Onde publicar** — Em 25/12/2026, com o código público, ficou decidido que as entregas saem do próprio repositório do código, [`felipedsvit/argio`](https://github.com/felipedsvit/argio). Nele ficam as tags, as entregas, as instruções de verificação e a wiki. O repositório separado de entregas, criado quando o código era privado, deixou de ser usado.

- A compilação parte da tag `v*` do mesmo repositório.
- O rascunho da etapa 3 só é publicado por quem aprova, a partir do próprio computador.
- Criar o rascunho exige permissão de escrita no repositório. No `ci.yml`, só um job separado a recebe, sem ações de terceiros e em um ambiente que exige aprovação. A credencial de renovação do canal não pode alcançar `main`, `dev` nem as tags `v*`.
- Baixar não exige conta. O GitHub aceita arquivos de até 2 GiB, [sem limite de tráfego](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases#storage-and-bandwidth-quotas).
- A confiança vem da assinatura, não do lugar. Outro canal pode ser acrescentado sem mudar a verificação.

**Verificação por quem baixa** — Em Linux, com `CHAVE` obtida fora da página de download:

```sh
[ "$(minisign -V -Q -P "$CHAVE" -m SHA256SUMS)" = "argio $versao" ] &&
  sha256sum -c --strict --ignore-missing SHA256SUMS
```

Em macOS e Windows, a conferência do hash usa `shasum -a 256` e `Get-FileHash`. As instruções para os três sistemas estão em [`CONFERIR.md`](../packaging/CONFERIR.md) e acompanham cada entrega. O CA-29 executa o bloco de Linux desse arquivo com uma chave descartável. Os de macOS e Windows foram executados à mão em Linux, com o `shasum` e o PowerShell 7.4, e faltam nos próprios sistemas.

**Alternativas e consequências**

- **GPG** — Exige mais gestão de chaves para o mesmo resultado. Passa a ser necessário se houver repositório próprio de `.rpm` ou `.deb`.
- **Sigstore/cosign sem chave** — Dispensa guardar chave, mas vincula a confiança à conta do GitHub e, por padrão, registra a assinatura em um log público. Cobre a mesma pergunta que o atestado.
- **Chave `minisign` na integração contínua** — Automatiza a entrega, mas quem controlar o fluxo também assina.
- **Cloudflare R2 como canal** — Não cobra pelo tráfego, mas o endereço `r2.dev` é limitado e [destinado a desenvolvimento](https://developers.cloudflare.com/r2/buckets/public-buckets/). Para uso real, exige domínio próprio, e a página de versões teria de ser feita à parte. Serve como espelho futuro.

O custo é uma etapa manual por entrega. A assinatura prova aprovação, não que a compilação esteja limpa. Comparar com uma compilação independente do mesmo commit reduz esse risco. Em Linux isso já é possível: três gerações em contêineres diferentes, no mesmo computador, deram pacotes idênticos. Falta repetir em outro computador.

A consulta e a instalação de atualizações seguem a [ADR-016](#adr-016--verificação-e-instalação-de-atualizações): dependem de consentimento, de uma assinatura `minisign` sobre a lista de hashes e de um canal TUF com proteção contra versões antigas. Atualização automática sem consentimento continua fora do escopo.

**Pendências**

- **Windows** — Serviço ou certificado a definir. Preços, restrições e perguntas em aberto estão na [questão sobre o certificado](issues/certificado-windows.md), discutida na [issue nº 1](https://github.com/felipedsvit/argio/issues/1). Um certificado em token USB mudaria a etapa 2, pois não pode ser usado nas máquinas do GitHub Actions.
- **macOS** — Conta Apple Developer.
- **Integração contínua** — O `ci.yml` só testa. Falta gerar nele os pacotes e o rascunho das etapas 1 a 3.
- **Atestado de procedência** — Disponível com o código público. Falta gerá-lo no `ci.yml`, junto com os pacotes.

**Verificação** — Executar [CA-29](PRD.md#cenários-de-aceite) em cada entrega. Em Linux, com `minisign` 0.12 e chave descartável, os comandos acima aceitaram o pacote íntegro e recusaram pacote alterado, lista alterada, versão antiga renomeada e assinatura ausente. Windows, macOS, as assinaturas do sistema e o fluxo no GitHub não foram testados.

## ADR-013 — egui 0.38.0 até 22/12/2026

**Contexto** — A [ADR-010](#adr-010--interface-com-egui-0381) escolheu o `egui` 0.38.1, publicado em 15/12/2026. A espera de 7 dias da [ADR-011](#adr-011--auditoria-e-cadeia-de-suprimentos) recusa essa versão até 22/12/2026.

**Decisão** — Começar com `eframe = "=0.38.0"` e trocar para `=0.38.1` em 22/12/2026, a partir das 14:22 UTC, quando o último pacote da família completa 7 dias. O restante da ADR-010 continua valendo. Não usar a exceção da espera, pois a troca não corrige falha de segurança.

**Como atualizar**

1. Trocar `=0.38.0` por `=0.38.1` em `argio-desktop`.
2. Executar `cargo update -p eframe`. Se o Cargo responder `too new`, o prazo ainda não venceu.
3. Conferir que o `Cargo.lock` mudou somente os dez pacotes da família: `ecolor`, `eframe`, `egui`, `egui-wgpu`, `egui-winit`, `egui_glow`, `egui_system_font_provider`, `emath`, `epaint` e `epaint_default_fonts`.
4. Executar as verificações de toda mudança do [guia de ferramentas](FERRAMENTAS.md#em-toda-mudança) e abrir a janela nos sistemas disponíveis.
5. Marcar a ADR-013 como cumprida na tabela de estado, com a data.

Se aparecer um aviso de segurança ou a versão for retirada antes da data, permanecer na 0.38.0 e reavaliar.

**Alternativas e consequências** — Usar a exceção permitiria a 0.38.1 hoje, mas abriria mão da espera no primeiro uso. Deixar a versão livre (`0.38`) também funcionaria, porém a troca ocorreria em qualquer `cargo update`, sem conferência. O código-fonte das duas versões difere pouco: documentação, captura de tela mais rápida e uma opção exclusiva de Windows, desligada por padrão.

**Verificação** — Com o Cargo 1.100.1 em Linux, a 0.38.0 foi resolvida sob a regra e passou em `cargo check`. A troca foi recusada com a espera de 7 dias. Com a espera reduzida a 1 dia para simular o prazo vencido, só os dez pacotes mudaram e a 0.38.1 passou em `cargo check`. A 0.38.0 também abriu uma janela em Linux. Windows e macOS não foram testados.

## ADR-014 — Linha de comando e servidor MCP

**Contexto** — O [PRD](PRD.md#linha-de-comando-e-assistentes-de-ia) define como características principais o uso por assistentes de IA e pela linha de comando. O MCP (Model Context Protocol) é o protocolo com que um assistente descobre e chama ferramentas de um programa. O núcleo favorece as duas: não depende da janela, devolve sempre o mesmo resultado e trata problemas do circuito como dados com identificadores.

**Decisão proposta** — Criar `argio-cli`, com um único executável de console chamado `argio`. O servidor MCP é um dos comandos. O executável da janela continua separado, porque um programa gráfico em Windows não tem saída de console. Os dois acompanham todos os pacotes.

| Comando | O que faz |
| --- | --- |
| `argio catalog` | Lista tipos, terminais e papéis. |
| `argio describe <arquivo>` | Descreve componentes, vínculos e o que está ligado a quê, sem coordenadas. |
| `argio check <arquivo>` | Informa os impedimentos e os avisos. |
| `argio simulate <arquivo> <evento>...` | Aplica os eventos e mostra o estado estável após cada um. Um evento lista os botões pressionados: `S1`, `S0,S1` ou `-` para nenhum. `:tripped` depois do rótulo dispara uma proteção, como em `Q1:tripped`; no evento seguinte sem ela, a proteção volta ao repouso da sua definição. Um rótulo que termina em `:tripped` não pode ser escrito aqui. Em `closed`, um componente com um caminho só aparece pelo rótulo, e um com vários, por caminho, como `Q1.1-2` e `Q1.3-4`. Um evento que começa com `+N` deixa passar N milissegundos antes de aplicar os botões, como em `+1500 S1`; `+N` sozinho só espera, com os botões como estavam. `state` traz `at_ms` quando o tempo não é zero. |
| `argio edit <arquivo> --ops <arquivo>` | Aplica um lote de operações em JSON e salva. `-` lê da entrada padrão, e `--create` começa um projeto novo. |
| `argio mcp [--folder <pasta>] [--write]` | Inicia o servidor MCP sobre os arquivos da pasta. Sem `--folder`, sobre o projeto aberto na janela ([ADR-015](#adr-015--assistente-no-projeto-aberto-na-janela)). |

- **Saída** — Texto por padrão e JSON com `--json`. Códigos de saída: 0 para sucesso, 1 para problema no circuito e 2 para falha de uso, leitura ou gravação. O JSON usa tipos próprios de `argio-tools`, para que uma mudança interna não altere o contrato. Com `--json`, uma falha também sai em JSON, no campo `error`. Um erro de digitação do comando sai sempre em texto.
- **Diagnósticos** — Cada variante de `Blocker`, `Warning`, `Halt` e dos erros de edição tem um código fixo em texto, como `unlinked_contact`, acompanhado dos identificadores e rótulos. O código não é traduzido.
- **Ferramentas MCP** — Com `--folder`, são `catalog`, `list`, `new`, `open`, `describe`, `edit`, `undo`, `redo`, `check`, `simulate` e `save`: as mesmas funções dos comandos, sobre um projeto ativo mantido em memória. `simulate` aceita, além de `events`, a lista opcional `tripped`, com uma lista de rótulos por evento, como `events`. Os campos novos só acrescentam: pedidos antigos continuam valendo. Elas ficam em `argio-tools`, sem depender do protocolo, e o esquema de cada uma é gerado a partir dos tipos.
- **Edição** — Um pedido leva uma lista de até 1.000 operações (`insert`, `connect`, `disconnect`, `remove`, `rename`, `link`, `color`, `conductor`, `move`, `rotate` e `arrange`), aplicadas como uma única etapa do histórico ou recusadas em conjunto, com a posição da operação inválida. Um terminal é escrito como `K1.A1`. Sem posição informada, o componente é colocado e os fios são traçados automaticamente no fim do lote. Uma posição pedida depois, no mesmo lote, vale mais que a automática. Remover um componente mantém ligado entre si o que passava pelos terminais dele. `insert` aceita `color`, e `connect`, `conductor`. `color` troca a cor de um componente, e `conductor`, o tipo de todos os fios que saem de um terminal; `null` volta ao padrão e ao fio comum. Um valor que o catálogo não tem é recusado com `unknown_color` ou `unknown_conductor`. A linha de comando lista as cores de cada tipo no `catalog` e, no `describe`, a cor de cada componente e os terminais dos fios de cada condutor.
- **Vias internas** — `catalog` e cada componente em `describe` informam `internal_connections` quando há vias independentes, com um par de nomes de terminal por via. `nets` continua representando as conexões feitas por fios e junções.
- **Versão** — `describe` e cada mudança devolvem a versão do desenho. `edit`, `undo` e `redo` precisam recebê-la de volta e são recusados com `stale_version` se o desenho já mudou. Um projeto aberto de novo tem outra versão, mesmo com o conteúdo igual.
- **Desistência** — Uma chamada cancelada pelo assistente antes de começar não é executada. A que já começou vai até o fim.
- **Transporte** — Somente entrada e saída padrão. O programa do assistente inicia o processo, e nenhuma porta é aberta.
- **SDK** — `rmcp`, o SDK oficial em Rust, só em `argio-cli` e com `tokio` em uma única thread. `deny.toml` impede o `rmcp` nos demais crates. As macros dele não são usadas.

**Limites de acesso**

- Com `--folder`, o servidor só abre e grava arquivos `.aio` dentro da pasta indicada. O caminho é conferido depois de resolver `..` e links simbólicos.
- Um nome que termina em `.aio` e é um link para um arquivo de outro tipo também é recusado.
- Abrir ou criar um projeto com alterações não salvas é recusado, a menos que o pedido as descarte explicitamente. Substituir um arquivo existente também exige confirmação no pedido.
- Sem `--write`, a ferramenta `save` não é oferecida. Com ela, valem a gravação atômica, o `.bak` e a conferência de alteração externa da [ADR-005](#adr-005--projetos-locais-com-formato-versionado).
- Não há ferramenta que execute comandos, acesse a rede ou liste arquivos de outro tipo.
- Rótulos e demais textos do projeto podem conter instruções escritas por terceiros para enganar o assistente. Eles saem somente em campos de dados, nunca nas descrições das ferramentas nem misturados às mensagens. Isso reduz o risco, mas não o elimina: a permissão de gravação é a proteção do usuário.
- O assistente pode enviar o conteúdo do projeto ao provedor dele. Os [avisos](../LICENSES/AVISOS.md) tratam disso nos itens 3.4 a 3.6.

**Alternativas e consequências** — Implementar o protocolo à mão evitaria dependências, mas exigiria acompanhar cada revisão dele. O `rmcp` 3.13.0 traz 70 pacotes em Linux, dos quais 26 ainda não estavam no projeto, e ganha versões quase toda semana. A espera de 7 dias da [ADR-011](#adr-011--auditoria-e-cadeia-de-suprimentos) vale para elas. Servir por HTTP permitiria acesso remoto, mas abriria uma porta e exigiria autenticação. Um servidor em outra linguagem duplicaria as regras do núcleo.

**Pendências**

- **Mesmo arquivo na janela** — Com `--folder`, o assistente trabalha no arquivo. Se ele também estiver aberto na janela, a conferência de alteração externa evita a perda, mas o desenho não se atualiza sozinho.
- **Idioma do texto** — O texto da linha de comando deve usar as traduções da [ADR-007](#adr-007--internacionalização-da-interface-i18n), previstas hoje dentro do desktop. Enquanto não forem extraídas, sai em inglês.

**Leitor de argumentos** — `clap`, sem cores nem sugestões. Traz 10 pacotes, mas gera a ajuda e as mensagens de uso. `lexopt` traria 1 e exigiria escrevê-las.

**Verificação** — Os cenários [CA-30 a CA-33](PRD.md#cenários-de-aceite) são executados com o executável real em `crates/argio-cli/tests`, inclusive o servidor, por entrada e saída padrão. Os caminhos proibidos são testados em `crates/argio-tools/tests`. A abertura na janela do arquivo do CA-32 é testada em `crates/argio-desktop`. A contagem de pacotes vem de `cargo tree` em um projeto descartável, com a espera de 7 dias ativa.

## ADR-015 — Assistente no projeto aberto na janela

**Contexto** — Pela [ADR-014](#adr-014--linha-de-comando-e-servidor-mcp), o assistente trabalha em arquivos e a pessoa só vê o resultado ao reabri-los. O [RF-16](PRD.md#requisitos-funcionais) pede que ele altere o desenho que está na tela, com cada mudança visível na hora e no mesmo histórico. O programa do assistente inicia o `argio mcp` em um processo próprio, então os dois processos precisam conversar.

**Decisão proposta**

- **Conversa** — Um socket local em Linux e macOS e um pipe nomeado em Windows, pelo crate `interprocess`, só em `argio-tools` (módulo `live`). Cada mensagem é um JSON em uma linha, de até 64 MiB. Enquanto um pedido espera, o assistente pode desistir dele, e a janela continua lendo para perceber isso e a saída dele. A primeira traz a versão da conversa, e versões diferentes são recusadas com `incompatible_window`. Nenhuma porta de rede é aberta.
- **Somente o mesmo usuário** — Em Linux e macOS, o socket fica em uma pasta com permissão 0700. Em Windows, o pipe tem uma regra de acesso que só admite o dono.
- **Endereço** — Cada janela sorteia o seu. Um arquivo na pasta de dados do usuário guarda o da última janela usada, e é nela que o assistente entra. Em Windows, qualquer programa pode criar antes um pipe de nome conhecido, e por isso o nome não é fixo.
- **Permissão** — A janela começa a pedir no primeiro pedido do assistente e a cada conexão nova. O pedido é uma faixa abaixo dos menus, que não interrompe a pessoa, com o nome do assistente, o que ele poderá fazer e o aviso de que o desenho pode sair do computador. Os botões só funcionam depois de 0,8 s, porque a faixa aparece sem aviso e poderia receber um clique destinado a outro lugar. Antes da permissão, nenhum pedido chega ao projeto.
- **Recusar ou desconectar** — Encerra a conexão e impede novos pedidos até a pessoa marcar de novo *Aceitar assistentes*, no menu *Assistente*. Assim, o assistente não insiste. O menu também permite desligar a conexão antes de qualquer pedido.
- **Um por vez** — Enquanto um está conectado, outro é recusado. A janela mostra o nome dele e o botão *Desconectar*.
- **Execução** — As threads da conversa só entregam o pedido e acordam a interface. Ela o executa no quadro seguinte, inclusive com a janela minimizada, por `Project::perform` ou `Project::batch`, como um gesto da pessoa.
- **Ferramentas** — `catalog`, `describe`, `edit`, `undo`, `redo`, `check`, `press` e `stop`, e `save` com `--write`. Criar e abrir projetos continua sendo da pessoa. `press` aceita, além de `buttons`, a lista opcional `tripped` com as proteções que ficam disparadas. Uma janela de versão anterior recusa esse campo com `invalid_arguments`.

**Para não atrapalhar a pessoa**

| Situação | Resposta |
| --- | --- |
| O desenho mudou depois da última leitura do assistente | `stale_version`, sem mudar nada |
| Há um gesto, um fio começado, um texto sendo digitado, um diálogo, inclusive o do sistema para escolher um arquivo, ou uma abertura em andamento | `user_busy`, só para pedidos que mudam algo |
| A última alteração ou a simulação em andamento é da pessoa | O assistente não a desfaz nem a encerra |
| A última alteração desfeita foi desfeita pela pessoa | O assistente não a refaz |
| O assistente desiste ou sai antes de a janela começar a atendê-lo | O pedido é retirado e não será executado depois |
| A janela não atende em 10 s | `window_not_responding`. O pedido é retirado e não será executado depois. |
| A pessoa não responde à permissão em 30 s | `waiting_for_permission`. O pedido continua na tela, e o assistente pode tentar de novo. |

- **Salvar** — Só no arquivo em que o projeto já está. Um projeto nunca salvo é recusado com `no_path`, e outro caminho, com `path_not_allowed`. Escolher o lugar continua sendo da pessoa. A gravação segue a [ADR-005](#adr-005--projetos-locais-com-formato-versionado), e a resposta sai depois que ela termina. Se o arquivo não for o esperado, a pergunta sobre substituí-lo aparece para a pessoa, e o assistente não pode respondê-la no pedido.
- **Vista** — Se o desenho inteiro estava visível, ele continua inteiro depois de uma mudança do assistente. Se a pessoa olhava um detalhe, a vista não se move.

**Limites**

- O nome é informado pelo programa que se conecta. A janela o mostra sem caracteres invisíveis nem de inversão de texto e em até 40 caracteres, mas não confirma que é verdadeiro.
- Um programa do mesmo usuário já pode ler e alterar os arquivos dele. A regra de acesso protege contra outros usuários do computador, e a permissão, contra um uso que a pessoa não percebeu. Nenhuma das duas protege contra um programa malicioso na mesma conta.

**Alternativas e consequências** — Uma porta em `localhost` funcionaria igual nos três sistemas, mas ficaria ao alcance de outros usuários e de páginas abertas no navegador, e exigiria uma senha. Observar o arquivo e recarregar a janela dispensaria a conversa, mas só mostraria mudanças salvas e perderia o histórico. Colocar o servidor MCP dentro da janela impediria o assistente de iniciá-lo, como a maioria faz. `interprocess` acrescenta uma dependência com código próprio para cada sistema, e a biblioteca padrão não oferece pipes nomeados em Windows. Dois pacotes que vêm com ele usam a licença 0BSD, acrescentada à lista de `deny.toml`: ela permite qualquer uso e não exige aviso.

**Verificação** — Os cenários [CA-36 a CA-39](PRD.md#cenários-de-aceite) são testados com a janela inteira sem tela em `crates/argio-desktop/src/tests/assistant.rs`, e com o executável `argio` em `crates/argio-cli/tests/live.rs`. Os testes de `argio-tools` usam o socket real. Em Linux, o conjunto foi usado com a janela real: uma edição levou 18 ms, e com a janela minimizada, 0,1 s em X11 e 0,25 s em Wayland.

**Pendências**

- **Windows e macOS** — O código passa pela análise para os dois, mas nunca foi executado neles. Em Windows, falta confirmar que outro usuário não consegue abrir o pipe e que a janela minimizada responde.

## ADR-016 — Verificação e instalação de atualizações

**Contexto** — O [RF-18](PRD.md#requisitos-funcionais) pede consultar versões estáveis manualmente ou, com consentimento, a cada sete dias. O [RF-19](PRD.md#requisitos-funcionais) pede instalar uma versão aprovada depois de conferir origem, compatibilidade e integridade, com confirmação da pessoa e sem perder alterações pendentes. A [ADR-012](#adr-012--assinatura-e-publicação-dos-pacotes) já produz um `SHA256SUMS` assinado com `minisign`, mas nada no aplicativo o consultava. Um servidor, uma conexão ou um arquivo local podem oferecer uma versão antiga ou um catálogo diferente para cada pedido.

**Decisão proposta**

- **Crate próprio** — `argio-update` concentra a rede, as chaves e a entrega ao instalador. `argio-desktop` é o único consumidor; o atualizador não recebe nem altera o projeto `.aio`, e por isso não passa por `argio-app`. O núcleo, o domínio, o catálogo e a simulação continuam sem rede e sem relógio. A [ADR-001](#adr-001--aplicativo-desktop-modular-em-rust) passa a ter nove crates.
- **Canal TUF** — A consulta usa o protocolo TUF, pelo crate `tough`, com a raiz pública embutida em `ARGIO_TUF_ROOT`. A raiz de produção tem três chaves offline e quórum de dois, validade de um ano e instantâneos consistentes. `targets`, `snapshot` e `timestamp` usam chaves diferentes, e só a de `timestamp` fica no serviço de renovação. As chaves privadas ficam fora do repositório. Os metadados e o alvo `stable.json` vêm de `ARGIO_TUF_BASE`; os pacotes, de `ARGIO_RELEASE_BASE`. Os padrões apontam para o repositório do código, `felipedsvit/argio`: os metadados em `pub/stable/` e os pacotes nas releases. Fora dos testes, só HTTPS é aceito.
- **Sem retorno ao passado** — O cliente sempre reconstrói a cadeia a partir da raiz embutida e guarda, em `stable/trusted.json`, as versões aceitas de raiz, `targets`, `snapshot` e `timestamp`, a versão do catálogo e o hash dos bytes de `stable.json`. Recusa versão menor de raiz, `targets` ou catálogo; para a mesma raiz, recusa `timestamp` ou `snapshot` menor; e recusa o mesmo catálogo com outros bytes. Uma raiz nova exige as assinaturas do quórum antigo e do novo. O catálogo tem no máximo 128 KiB e o alvo declarado precisa ter o tamanho lido. Metadados expirados são recusados.
- **Catálogo e oferta** — `stable.json` é um objeto schema 1 com versão SemVer estável, notas em `pt-BR`, `es` e `en`, o hash de `SHA256SUMS` e até 32 pacotes. Cada pacote declara sistema, arquitetura, formato, versão mínima do sistema, nome, tamanho e SHA-256. O parser recusa versão prévia, nome fora do padrão `argio-X.Y.Z-…`, caminho, hash inválido e pacote repetido. Um catálogo com versão inferior à instalada é recusado. A oferta só aparece para uma versão superior com pacote compatível em sistema, arquitetura, formato identificado e versão mínima; no macOS, `universal` vale para as duas arquiteturas. Uma compilação sem formato identificado só consulta.
- **Aprovação Minisign** — A chave pública vem de `ARGIO_MINISIGN_PUBLIC`. Ao baixar, `SHA256SUMS` e `SHA256SUMS.minisig` são buscados em `ARGIO_RELEASE_BASE/vX.Y.Z/`. A assinatura precisa ser válida, o comentário confiável precisa ser exatamente `argio X.Y.Z`, o hash de `SHA256SUMS` precisa ser o declarado no catálogo, cada linha precisa ter nome seguro e único e hash válido, e o pacote escolhido precisa estar na lista com o hash declarado. Arquivos adicionais da lista, como SBOM e avisos, são aceitos com as mesmas regras.
- **Download** — O pacote é baixado em fluxo para uma pasta temporária com permissão 0700 em Unix, sem sobrescrever arquivo existente. São recusados tamanho diferente do declarado, resposta truncada, bytes a mais e SHA-256 diferente. O cancelamento é consultado entre trechos e interrompe a espera em até 100 ms. Uma trava impede dois trabalhos no mesmo canal, e falhas descartam a pasta temporária. O pedido de download repete a consulta e exige a mesma oferta que a pessoa viu.
- **Confirmação antes de instalar** — A consulta nunca baixa nem executa pacote. O download só começa por botão, e a entrega ao instalador só depois de a pessoa confirmar na janela de atualizações. Pendências de alterações passam pelo diálogo de salvar: cancelar, salvar com falha ou gravação não confirmada voltam à janela sem instalar. A instalação espera a thread de entrada e saída ficar livre, confere de novo validade, formato ativo, hash e conferência nativa, e só então entrega o arquivo.
- **Linux** — O formato é identificado pelo `APPDIR`/`APPIMAGE`, pela lista do Debian ou pelo dono RPM. Para `.deb` e `.rpm`, `xdg-open` entrega o arquivo ao gerenciador de pacotes associado ao tipo MIME. Se a associação estiver ausente ou não for de um gerenciador, o ArgIO oferece salvar uma cópia verificada e continua aberto. O destino escolhido passa pela conferência de hash e é criado sem substituir um arquivo existente. O AppImage é preparado ao lado do atual com permissão 0700, `fsync` e nova conferência de hash. Se a pasta não abrir, a cópia verificada também pode ser salva manualmente.
- **Windows e macOS** — Em Windows, o marcador `argio.package` identifica MSI ou ZIP. O MSI vai para `msiexec /i`. O ZIP é plano e exige exatamente `argio.exe`, `argio-desktop.exe`, `argio.package`, `AVISOS.md` e `LICENCAS-DE-TERCEIROS.txt`, recusa links, diretórios, nomes repetidos e mais de 512 MiB descompactados, confere Authenticode dos dois executáveis contra o SHA-256 do certificado em `ARGIO_PUBLISHER`, exige o marcador `zip` e abre a pasta no Explorer. Em macOS, `ARGIO_PUBLISHER` é o identificador de dez caracteres da equipe. O DMG é avaliado pelo `spctl`, montado só para leitura, e o `ArgIO.app` precisa passar por `codesign` e pela avaliação de execução com origem `Notarized Developer ID`. O sistema recebe o arquivo e controla a instalação.
- **Agenda semanal** — O estado fica em `atualizacoes/agenda.json` na pasta de dados do usuário, em subpasta derivada do endereço quando a compilação de homologação define outro canal. A gravação é atômica, com arquivo temporário, `fsync` e troca de nome. A consulta periódica nasce desligada e só ocorre depois de a pessoa marcar a opção. Um sucesso registra a data em UTC e marca a próxima para sete dias depois; falhas transitórias de conexão ou transferência repetem em 1 h, 6 h e 24 h; as demais faltas esperam sete dias. A consulta manual continua disponível. O fechamento cancela o trabalho e espera a gravação de estado terminar.
- **Janela e textos** — O menu Ajuda reúne Ajuda, Sobre o ArgIO, Atualizações e as licenças instaladas. Sobre mostra versão instalada, sistema, arquitetura, formato, licença e avisos; Atualizações mostra a última verificação, a opção semanal, o aviso de privacidade e o estado da consulta, do download e da instalação. As mensagens de erro são textos fixos em `argio-desktop`, sem URL nem caminho, nos três idiomas. O foco de teclado e os anúncios de leitor de tela seguem a [ADR-003](#adr-003--edição-por-comandos-e-sessão-de-simulação-isolada); o leitor de tela recebe o nome e o estado do diálogo.
- **Configuração de compilação** — `ARGIO_TUF_ROOT`, `ARGIO_MINISIGN_PUBLIC`, `ARGIO_TUF_BASE`, `ARGIO_RELEASE_BASE`, `ARGIO_INSTALL_FORMATS` e `ARGIO_PUBLISHER` são lidos com `option_env!`. Sem as duas âncoras públicas, o menu continua disponível e explica que o canal não está configurado. Sem `ARGIO_INSTALL_FORMATS`, só há consulta; em Windows e macOS, instalar também exige `ARGIO_PUBLISHER`. Nenhuma opção do projeto `.aio` controla esses valores. Homologação usa compilação separada, com chaves e URLs próprias; o roteiro está em [ATUALIZACOES.md](ATUALIZACOES.md).
- **Dependências** — `tough` 0.24 para TUF; `reqwest` 0.13 com `rustls` para HTTPS; `minisign-verify` 0.3 para aprovar entregas; `minisign` 0.11 e `aws-lc-rs` 1 só em testes e no exemplo, para chaves descartáveis; `zip` 9.9 no aplicativo Windows e nos testes de extração, sem recursos padrão, com deflate. As licenças são permissivas e estão em `deny.toml`. `deny.toml` restringe `tough`, `reqwest`, `minisign`, `minisign-verify` e `zip` a `argio-update`.

**Alternativas e consequências** — Atualização automática em segundo plano, sem consentimento, contraria o RF-18 e ampliaria a superfície de rede; foi descartada. Confiar só na página de versões ou no HTTPS permitiria um servidor comprometido oferecer pacote antigo ou trocado; o TUF dá validade, rotação de raiz e proteção contra retorno, e o `minisign` prova a aprovação da lista. Usar só `minisign` não daria validade nem rotação de chaves; usar só o TUF não aproveitaria a aprovação já feita na ADR-012. Lojas de aplicativos do sistema reduziriam código, mas não cobrem o ZIP portátil, o AppImage nem a distribuição privada. O `reqwest` e o `tough` trazem `aws-lc-sys`, que compila C com `cmake` e compilador de C; os alvos cruzados passam a precisar dessas ferramentas mesmo só para análise.

**Limites** — Um programa do mesmo usuário pode alterar `agenda.json` e `trusted.json`; a proteção contra retorno vale contra o servidor e contra outro usuário, não contra a conta comprometida. A prova de origem cobre os arquivos e o catálogo, não garante que a compilação está limpa. O catálogo autenticado contém texto de terceiros, mostrado só como dados, sem interpretação.

**Verificação** — A suíte do workspace passou com 349 testes. O exemplo de publicação e renovação passou separadamente com chaves descartáveis. Os testes cobrem teclado e leitor de tela, três idiomas, cancelamento e gravação incompleta, recusa de metadados e pacotes inválidos e retomada do projeto após preparar o AppImage. O teste do ZIP no Linux confere a extração e usa um verificador simulado para os dois executáveis. O alvo `update` do `cargo fuzz` fez 1.228.648 execuções em 21 s. Formatação, Clippy, auditoria de dependências e checagem cruzada de `argio-update` para Windows GNU passaram.

Uma compilação de teste Linux 0.1.1 gerou `.deb`, `.rpm` e AppImage em um contêiner novo. O `.deb` em Debian e o `.rpm` em Fedora foram instalados sobre a 0.1.0 com o gerenciador do sistema. O AppImage em Ubuntu foi aberto ao lado da edição anterior, mantida intacta. A CLI reabriu o mesmo `selo.aio` nos três casos e produziu o mesmo resultado de simulação. Os hashes do projeto, das preferências e da cópia de recuperação permaneceram iguais. Os executáveis do `.deb` mantiveram as mesmas bibliotecas compartilhadas. A ferramenta de publicação conferiu os três pacotes pela lista assinada com Minisign e renovou os metadados TUF locais, com chaves descartáveis.

Na rodada HTTPS de laboratório, a janela da 0.1.0 baixou e verificou a 0.1.1 nos três formatos. O cancelamento manteve a janela aberta e a confirmação subsequente entregou o arquivo ao gerenciador do teste em Debian e Fedora. A atualização foi concluída com APT e DNF. Em Ubuntu, o AppImage foi preparado ao lado do anterior, cujo hash permaneceu igual. A janela nova reabriu o mesmo `selo.aio`, e a CLI reproduziu o resultado da simulação. O projeto, as preferências e a cópia de recuperação conservaram os mesmos hashes. Sem associação de instalador, o Debian salvou pela janela um `.deb` idêntico ao aprovado, com o projeto ainda aberto. Na verificação adicional em Debian, **Sobre** mostrou a 0.1.1 e uma nova consulta ao canal informou que a versão estava em dia. Os testes usaram associações de arquivo controladas nos contêineres e chaves de laboratório. A candidata pública deve repetir a verificação com o catálogo e o formato de projeto vigentes.

**Pendências**

- **Windows e macOS** — Executar o aplicativo, a conferência Authenticode, a montagem e a avaliação do DMG e a instalação em cada formato. Gerar os pacotes `.msi`, `.zip` e `.dmg`, com as assinaturas da [ADR-012](#adr-012--assinatura-e-publicação-dos-pacotes); o código `#[cfg(macos)]` ainda não foi compilado nesta máquina porque o `aws-lc-sys` exige compilador cruzado.
- **Alvos cruzados** — A análise para Windows MSVC e macOS exige um compilador de C apropriado para cada alvo e continua pendente. A análise de Windows GNU foi feita com MinGW no Linux.
- **Canal real** — O cliente lê os metadados de `pub/stable/` do repositório, então o canal só funciona depois que essa pasta existir na branch `pub` com os metadados TUF. A branch `pub` fica reservada ao canal, para a renovação diária não fazer `main` divergir de `dev`. Falta habilitar as publicações imutáveis e proteger `main`, `dev` e as tags `v*`. Ainda faltam a raiz de produção e as chaves de `targets`, `snapshot`, `timestamp` e `minisign`, a primeira entrega aprovada, a renovação diária e os alertas de expiração. Só habilitar `ARGIO_INSTALL_FORMATS` em cada sistema depois de registrar o resultado dos CA-41 a CA-49, conforme o [PRD](PRD.md#rastreabilidade).
- **Registro local** — As falhas do atualizador ainda não passam por `log::problem`; isso exige códigos próprios em `argio-tools::Code` e a atualização de `docs/CODIGOS.md`.
- **Thread da janela** — `Updater::new` lê o estado local e identifica o pacote com `rpm -qf` na thread da interface; a lista de licenças lê até 8 MiB em `notices()` ao abrir o diálogo. Medir em disco lento e, se bloquear, levar as duas leituras para a thread de entrada e saída.

## ADR-017 — Relé térmico e vias independentes

**Proposta** — Usar o acionamento de proteção existente para disparar manualmente o relé térmico. Os polos principais 1–2, 3–4 e 5–6 e o auxiliar 95–96 abrem ao disparar, e 97–98 fecha. O gesto normal rearma e restaura os quatro caminhos fechados. A simulação guarda o disparo entre gestos, pois o modelo não calcula corrente ou temperatura.

Cabos multipolares, entradas de cabo e conectores de entrada e saída têm versões fixas de 2 a 5 vias, com sufixos `.2` a `.5`, seguindo o modelo dos bornes de tamanho fixo. A via numerada liga seu terminal `A` ao terminal `B` de mesmo número. O catálogo fornece os pares ao motor e às ferramentas. A união de cada par durante a compilação mantém as vias independentes e o roteador continua trabalhando com fios e junções explícitos. A versão 9 registra os tipos novos usando a estrutura de arquivo existente.

**Verificação** — [CA-59 e CA-60](PRD.md#cenários-de-aceite) cobrem disparo, rearme, continuidade por via, isolamento, desenho e ferramentas.

## ADR-018 — Contatos temporizados pelo tempo da bobina

**Proposta** — O atraso fica na bobina, em milissegundos: `on_ms` para energizar e `off_ms` para desenergizar, ambos de 0 a 3 600 000. O contato temporizado não tem temporizador próprio. O tipo do contato escolhe qual atraso vale: `contact.timed_on.*` usa o de energizar, `contact.timed_off.*` o de desenergizar, e `contact.timed_on_off.*` os dois. Os tipos são NA, NF, NA+NF e comutado, como os contatos auxiliares, e ligam-se à bobina pelo rótulo. Um atraso em tipo que não o aceita é recusado (`delay_not_accepted`). A bobina sem atraso se comporta como antes.

O tempo passa só quando pedido: `Session::wait(ms)`, `Action::Wait`, `+N` na linha de comando, `waits` no `simulate` do assistente, e a janela com um botão e `F8`, sempre de 1 s. Cada espera anda de evento em evento, com até 10 000 mudanças, e o estado da bobina e a hora de cada mudança ficam no motor. A repetição de estados compara também os atrasos já vencidos, para que um laço temporizado que pisca não pareça oscilar. Um botão mantido entre duas esperas continua mantido; o motor não solta nada sozinho.

O formato sobe para a versão 10, com `on_ms` e `off_ms` em `params` da bobina. `null` é recusado, e a leitura ainda aceita a versão 1 a 9. A janela mostra os dois atrasos no painel da bobina, com o símbolo do contato em UNE 07-05-01 a 07-05-05.

**Verificação** — [CA-61](PRD.md#cenários-de-aceite) cobre o contato que muda só depois do atraso, o desligamento com atraso, os dois sentidos em NA e NF, o tempo que só passa com pedido, o laço que pisca, a recusa de atraso em tipo sem atraso e acima de uma hora, e a linha de comando e as ferramentas.

## ADR-019 — Contador de pulsos e bobina biestável

**Proposta** — O contador de pulsos (`signal.pulse_counter`) soma um a cada energização da entrada de contagem, `A1`-`A2`, e zera pela entrada `R1`-`R2`. A bobina biestável (`coil.latching`) liga pela entrada `A1`-`A2`, desliga pela `B1`-`B2`, e guarda o estado entre as duas. Os dois entram no formato na versão 11.

- **Contagem por borda** — Conta-se a passagem de desenergizada para energizada entre dois estados estáveis do circuito. Segurar a entrada não conta de novo, mesmo com o tempo passando. Um pulso que chega e sai dentro do mesmo estado estável não é contado, porque o circuito não o mostra estável.
- **Zerar vence** — Com as duas entradas energizadas juntas, o valor vai a zero e a contagem da mesma passagem não entra. A próxima energização de `A1`-`A2` conta um.
- **Limite** — A contagem satura em 4 294 967 295 e não dá a volta.
- **Início** — Cada simulação começa em zero. Uma entrada de contagem já energizada ao iniciar conta um, porque é uma energização que o circuito mostra.
- **Sem disparo nem contatos vinculados** — Nesta etapa, o contador não tem valor de disparo e nenhum contato é vinculado a ele. O contato ligado ao contador é recusado com `not_a_coil`, como qualquer contato sem bobina.
- **Biestável** — Com `A1`-`A2` energizado, a bobina liga e segue ligada depois de a entrada cair. Com `B1`-`B2` energizado, desliga. Se os dois pares forem energizados juntos, vence o desligamento. Os contatos vinculados seguem a bobina como seguem um relé. Ao iniciar, a bobina está desligada.
- **Terminais** — `A1`, `A2`, `R1` e `R2` no contador; `A1`, `A2`, `B1` e `B2` na biestável. Um terminal solto impede a simulação, como em qualquer tipo.
- **Formato** — A versão 11 acrescenta só os dois tipos. Os campos são os mesmos da versão 10, então o DTO é o mesmo, e a leitura da versão 1 a 10 não muda.
- **Saída** — O valor do contador aparece no desenho, no campo `counts` das ferramentas e no relatório da linha de comando, só quando há contador. O leitor de tela anuncia o valor e a retenção uma vez por mudança.

**Verificação** — [CA-62](PRD.md#cenários-de-aceite) cobre a contagem, a entrada segurada, zerar com contagem junta, e o início zerado. [CA-63](PRD.md#cenários-de-aceite) cobre a retenção depois de soltar, o desligamento, o desligamento com os dois pares juntos e o início desligado. As ferramentas e o leitor de tela são conferidos em `argio-tools/tests/desk.rs` e em `argio-desktop/src/tests/reader.rs`.

## ADR-020 — Corrente alternada simbólica, terra e curtos

**Proposta** — A corrente alternada entra como um modelo **simbólico**, sem forma de onda, fase nem frequência. Cada terminal de uma alimentação é um condutor com nome (`L`, `N`, `PE`, `L1`, `L2`, `L3`), e o motor decide só por nomes e por redes. Os tipos novos entram no formato na versão 12. Esta é a primeira parte da onda 7; os motores e o transformador ficam para as etapas seguintes.

- **Condutores** — `source.ac.*` têm de um a cinco terminais, e o nome do terminal é o do condutor. Os terminais de mesmo nome, de qualquer alimentação, são o mesmo ponto, como os polos avulsos de corrente contínua. Por isso `source.ac.l` e `source.ac.n` valem por `source.ac.ln`. Um terminal de alimentação sem fio não impede a simulação, porque a fonte oferece o condutor e ninguém precisa usá-lo.
- **Quem alimenta** — Uma carga é alimentada quando seus dois polos estão em condutores diferentes e nenhum deles é o PE. Vale entre fases (`L1`-`L2`) e entre fase e neutro (`L`-`N`). O PE sozinho não alimenta nada. Sem dois condutores vivos, o esquema é recusado com `missing_source`. O mesmo motor serve à corrente contínua, onde os condutores são o positivo e o negativo.
- **Série** — Os demais condutores têm potencial fixo e não formam caminho entre dois condutores. Cargas em paralelo em fases diferentes não são série, e cargas em série entre dois condutores continuam encerrando a simulação com `loads_in_series`. Um ponto flutuante ligado a três cargas, como uma estrela, também é recusado por série, porque o modelo não calcula potenciais intermediários. Os motores trifásicos não são cargas, e a [ADR-021](#adr-021--motores-de-corrente-alternada) os trata à parte.
- **Curtos** — Dois condutores vivos na mesma rede, por fios ou por contatos e botões fechados, encerram a simulação com `short_circuit`. Um condutor de alimentação na mesma rede do PE encerra com `earth_short`, que vale mesmo com outros condutores na rede, porque a terra é a causa mais específica. O neutro ligado ao PE também é `earth_short`. A lista de causa é a dos contatos e botões fechados no caminho, e fica vazia quando a ligação é só por fios.
- **Carga no PE** — Uma carga com um terminal na rede do PE nunca é alimentada. O aviso `earth_load` a aponta, e a simulação segue. É um aviso estático, calculado ao compilar: não enxerga a carga que só chega ao PE depois de um contato fechar.
- **Não se mistura** — Alimentação de corrente contínua e de corrente alternada no mesmo esquema são recusadas com `mixed_supplies`, que cita as fontes e os polos. Uma bateria, uma fonte de dois polos e os polos avulsos contam como corrente contínua.
- **Tomada** — `supply.socket` tem `L`, `N` e `PE` e não liga nenhum terminal a outro: cada um é o mesmo ponto que os fios que chegam a ele. A tomada repassa os condutores, e o PE da tomada é o PE da fonte.
- **Limitadores de sobretensão** — `protection.spd.in` (`1`, `N`, `PE`) e `protection.spd.iiin` (`1`, `3`, `5`, `N`, `PE`) não conduzem em condição normal. Quando a pessoa indica a sobretensão, pelo mesmo mecanismo de disparo (Shift, `:tripped` ou `tripped`), cada condutor passa a conduzir ao PE, e a simulação termina com `earth_short` apontando o limitador. O acionamento normal desfaz a indicação, mas, como a simulação já terminou, é preciso iniciá-la de novo. O modelo não calcula corrente, então não há como o limitador "absorver" a sobretensão sem encerrar.
- **Desenho automático** — Uma alimentação de corrente alternada vai com os componentes soltos, como os de mais de dois terminais, e o roteador liga os fios.
- **Formato** — A versão 12 acrescenta só tipos. Os campos são os mesmos da versão 11, então o DTO é o mesmo, e a leitura da versão 1 a 11 não muda.
- **Códigos** — `mixed_supplies` (impedimento), `earth_load` (aviso) e `earth_short` (encerramento) são novos, e nenhum código existente muda de nome. `short_circuit` e `missing_source` passam a valer também para condutores de corrente alternada.

**Verificação** — [CA-64](PRD.md#cenários-de-aceite) cobre as fontes, os condutores e as cargas em paralelo e em série, [CA-65](PRD.md#cenários-de-aceite) o PE, os curtos e a carga no PE, e [CA-66](PRD.md#cenários-de-aceite) a tomada, o limitador e a mistura com corrente contínua. As ferramentas e a janela são conferidas em `argio-tools/tests/desk.rs` e em `argio-desktop/src/tests.rs`.

## ADR-021 — Motores de corrente alternada

**Proposta** — Um motor é um componente que **gira**: parado, à direita, à esquerda, ou com defeito. O modelo continua simbólico, sem velocidade, corrente nem torque, e o sentido sai só da ordem dos condutores. Os tipos novos entram no formato na versão 13.

- **Tipos** — `motor.ac.1ph` (`U1`, `U2`, `PE`), `motor.ac.3ph` (`U1`, `V1`, `W1`, `PE`) e `motor.ac.3ph.star_delta` (`U1`, `V1`, `W1`, `U2`, `V2`, `W2`, `PE`), todos com papel `ElectricalRole::Motor` e prefixo de rótulo `M`. O catálogo não liga nenhum terminal a outro.
- **Monofásico** — É uma carga entre `U1` e `U2`, com a mesma regra de quem alimenta da [ADR-020](#adr-020--corrente-alternada-simbólica-terra-e-curtos): dois condutores vivos distintos. Gira sem sentido (`on`) e não aparece entre as cargas acesas, só entre os motores. Por ser uma carga, vale a regra de série e o aviso `earth_load`.
- **Trifásicos** — Não são cargas, e o motor decide pelo que chega a `U1`, `V1` e `W1` depois dos contatos fechados. Com alguma das três redes viva, as três precisam ter um condutor de fase, que não seja o neutro nem o PE. Duas redes no mesmo condutor são `repeated_phase`, e uma sem fase é `missing_phase`. Com as três fases distintas, a ordem dos condutores, ordenados por nome, decide: uma permutação par (`L1 L2 L3`, `L2 L3 L1`, `L3 L1 L2`) gira à direita, e uma ímpar, à esquerda. Sem nenhuma rede viva, o motor está parado e sem defeito.
- **Estrela e triângulo** — Em `motor.ac.3ph.star_delta`, os terminais `U2`, `V2` e `W2` devem estar na mesma rede, que não é de fase (estrela), ou `U1` ligado a `W2`, `V1` a `U2` e `W1` a `V2` (triângulo). Qualquer outra coisa, inclusive só a linha, deixa o motor parado com `winding`. Estrela e triângulo juntos ligam as fases entre si e encerram a simulação com `short_circuit`, por já valer a regra de curto entre condutores vivos.
- **PE** — Se a alimentação tem PE e o terminal `PE` do motor está em outra rede, o motor gira, mas com o defeito `unearthed`. Sem PE na alimentação, nada é avisado.
- **Reversão** — Duas contatoras que trocam duas fases funcionam sem regra nova, e as duas energizadas juntas dão curto entre fases por contatos fechados, já tratado na ADR-020.
- **Relatório** — O estado das ferramentas ganha `running` (rótulo, com `turning` entre `right`, `left` e `on`, e `connection` entre `star` e `delta`) e `faults` (rótulo e defeito: `missing_phase`, `repeated_phase`, `winding` ou `unearthed`), omitidos quando vazios. O aviso `motor_fault` sai uma vez por motor em `warnings`. A janela desenha o motor com o círculo preenchido e uma seta curva (em cima, direita, e embaixo, esquerda), e o leitor de tela diz `gira à direita`, `gira à esquerda`, `gira` ou `parado`, com a ligação e o defeito.
- **Formato** — A versão 13 acrescenta só tipos, com o mesmo DTO. A leitura da versão 1 a 12 não muda.
- **Códigos** — `motor_fault` (aviso) é novo, e nenhum código existente muda.
- **Fora do modelo** — Velocidade, partida, corrente, sobrecarga do motor e motores de corrente contínua, de duas velocidades, Dahlander, de rotor bobinado e de passo ficam para depois.

**Verificação** — [CA-67](PRD.md#cenários-de-aceite) cobre a partida direta, a reversão e os defeitos, e [CA-68](PRD.md#cenários-de-aceite) a estrela e o triângulo. As ferramentas e a janela são conferidas em `argio-tools/tests/desk.rs` e em `argio-desktop/src/tests/reader.rs`.

## ADR-022 — Transformadores e resistor trifásico

**Proposta** — O transformador cria um **sistema de condutores à parte**, isolado da fonte, e o resistor trifásico é um banco de três cargas. Os tipos novos entram no formato na versão 14. Esta é a primeira parte da etapa final da onda 7.

- **Transformador** — `supply.transformer` tem `A1`, `A2` (primário) e `B1`, `B2` (secundário). O primário é uma carga entre `A1` e `A2`, com as regras de alimentação, de série e de `earth_load` das demais. O secundário tem dois condutores, `B1` e `B2`, que **só existem enquanto o primário estiver alimentado**. A relação de transformação fica no rótulo e não entra na simulação.
- **Sistemas** — A fonte é o sistema zero, e cada transformador cria um sistema. Uma carga só é alimentada entre dois condutores vivos do mesmo sistema, então uma carga entre `B1` e o neutro da fonte nunca recebe corrente. A verificação de série considera cada sistema à parte.
- **Cálculo** — A simulação liga os secundários aos poucos: começa sem nenhum, avalia as cargas, liga o secundário de cada primário alimentado e repete até nada mudar. Por isso um transformador no secundário de outro funciona, e um transformador que alimentaria o próprio primário não se liga sozinho.
- **Curtos** — `B1` e `B2` na mesma rede, por fios ou contatos, são `short_circuit`, como dois condutores da fonte. Um condutor do secundário na mesma rede de um da fonte é `short_circuit`, e na do PE, `earth_short`. É uma decisão por padrão: o modelo não distingue um secundário aterrado de propósito. Um secundário desligado, porque o primário não está alimentado, não participa de nenhum curto.
- **Autotransformador** — `power.autotransformer.iii` é um componente de vias independentes, `L1`-`T1`, `L2`-`T2` e `L3`-`T3`. Não isola e não reduz: o modelo não calcula tensão. O terminal `0`, o ponto comum dos enrolamentos, é opcional e não liga a nada.
- **Terminais opcionais** — `ElectricalRole::is_optional` diz quais terminais podem ficar sem fio: os da alimentação de corrente alternada e o `0` do autotransformador.
- **Resistor trifásico** — `power.resistor.iii` tem três elementos, `U1`-`U2`, `V1`-`V2` e `W1`-`W2`, cada um uma carga. Em triângulo ou entre fase e neutro, cada elemento conduz como qualquer carga. Em **estrela**, com o ponto comum flutuando, os elementos que chegam a condutores vivos diferentes conduzem pelo ponto comum, e um elemento sozinho não. Só o resistor trifásico tem essa exceção. Três lâmpadas em estrela, ou uma lâmpada em série com um elemento da estrela, continuam encerrando com `loads_in_series`.
- **Relatório** — O transformador alimentado aparece em `energized`, e cada elemento do resistor trifásico em `conducting`, como `R1.U1-U2`. O leitor de tela diz `ligada` e `com corrente`.
- **Formato** — A versão 14 acrescenta só tipos, com o mesmo DTO. A leitura da versão 1 a 13 não muda.
- **Códigos** — Nenhum código novo. `short_circuit`, `earth_short`, `loads_in_series` e `mixed_supplies` valem também para o secundário.
- **Fora do modelo** — Relação de transformação, tensão, ligações do secundário (centro de tomada, estrela e triângulo trifásicos) e transformador trifásico.

**Verificação** — [CA-69](PRD.md#cenários-de-aceite) cobre o transformador e [CA-70](PRD.md#cenários-de-aceite), o autotransformador e o resistor trifásico. As ferramentas e a janela são conferidas em `argio-tools/tests/desk.rs` e em `argio-desktop/src/tests/reader.rs`.

## ADR-023 — Motores de corrente contínua e freio

**Proposta** — Os motores de corrente contínua giram pela polaridade, e o freio é uma carga que, alimentada, libera. Os tipos novos entram no formato na versão 15.

- **Tipos** — `motor.dc.pm` (`A1`, `A2`), `motor.dc.separate` (`A1`, `A2`, `F1`, `F2`) e `motor.brake` (`B1`, `B2`). Os dois motores têm papel `Motor` e rótulo `M`, e o freio tem papel `Brake` e rótulo `Y`.
- **Armadura e campo** — A armadura `A1`-`A2` é uma carga, com as regras de alimentação e de série das demais. No motor de excitação independente, o campo `F1`-`F2` é uma segunda carga. Nenhuma das duas acende nada: o estado de um motor só aparece em `running` e em `faults`.
- **Sentido** — Com `A1` no condutor positivo, o motor gira à direita, e no negativo, à esquerda. No de excitação independente, o campo tem o mesmo critério em `F1`, e o sentido é à direita quando armadura e campo têm a mesma polaridade. Inverter só um dos dois inverte o sentido, e inverter os dois, não.
- **Campo** — Com a armadura alimentada e o campo não, o motor fica parado com o defeito `missing_field`, e o aviso `motor_fault` o aponta. Só o campo alimentado deixa o motor parado, sem defeito.
- **Corrente alternada** — Um motor de corrente contínua não se mistura com a alimentação de corrente alternada: o esquema é recusado com `mixed_supplies`, que cita o motor.
- **Freio** — `motor.brake` é uma carga entre `B1` e `B2`, em corrente contínua ou alternada. Alimentado, está **liberado** e aparece em `energized`. O freio não é ligado ao motor por nenhum vínculo: quem os associa é o esquema, que alimenta os dois juntos.
- **Formato** — A versão 15 acrescenta só tipos, com o mesmo DTO. A leitura da versão 1 a 14 não muda.
- **Códigos** — Nenhum código novo. `motor_fault` ganha o defeito `missing_field`.
- **Fora do modelo** — Velocidade, corrente de partida, frenagem dinâmica, motores série e derivação.

**Verificação** — [CA-71](PRD.md#cenários-de-aceite) cobre os motores e [CA-72](PRD.md#cenários-de-aceite), o freio. As ferramentas e a janela são conferidas em `argio-tools/tests/desk.rs` e em `argio-desktop/src/tests/reader.rs`.

## ADR-024 — Motores de várias velocidades e de rotor bobinado

**Proposta** — Quatro motores trifásicos decidem pelo que chega aos terminais, como os da [ADR-021](#adr-021--motores-de-corrente-alternada), e o estado ganha a **velocidade**. Os tipos novos entram no formato na versão 16.

- **Tipos** — `motor.ac.two_speed` e `motor.ac.dahlander` (`1U`, `1V`, `1W`, `2U`, `2V`, `2W`, `PE`), `motor.ac.wound_rotor` (`U1`, `V1`, `W1`, `K`, `L`, `M`, `PE`) e `motor.ac.3ph.as_1ph` (`U1`, `V1`, `W1`, `PE`). Todos têm papel `Motor` e rótulo `M`.
- **Duas velocidades** — Cada enrolamento é lido como o de um trifásico: parado se nenhum terminal está vivo, `missing_phase` ou `repeated_phase` se faltam ou repetem fases, e o sentido pela ordem das fases. O enrolamento `1` é a velocidade baixa (`low`), e o `2`, a alta (`high`). Os dois alimentados juntos deixam o motor parado com `both_windings`, o que não é curto: são terminais diferentes do mesmo motor.
- **Dahlander** — Como o de duas velocidades, e na alta o outro enrolamento precisa estar com os três terminais ligados entre si e sem fase, o que fecha a dupla estrela. Sem isso, `winding`. A baixa deixa os terminais do outro enrolamento sem alimentação, ligados ou não.
- **Rotor bobinado** — O estator é lido como um trifásico. O rotor (`K`, `L`, `M`) precisa estar fechado: ligado direto entre si, o que dá a velocidade alta, ou por resistores (`power.resistor.i` e `power.resistor.iii`), o que dá a baixa. Um caminho por resistores é um caminho entre os pontos, quer os resistores estejam alimentados ou não. Sem caminho, o defeito é `rotor_open`, e um terminal do rotor em condutor vivo é `winding`.
- **Trifásico como monofásico** — O capacitor é **interno**, porque o catálogo não tem capacitor. `U1` e `V1` vão a dois condutores vivos distintos, neutro inclusive, e `W1` a um deles: no de `U1`, o motor gira à direita, e no de `V1`, à esquerda. `U1` e `V1` no mesmo condutor é `repeated_phase`, e `W1` em outro lugar, `missing_capacitor`.
- **Velocidade** — `Motion` ganha a velocidade, e o relatório ganha `speed` (`low` ou `high`) em cada motor de `running` que a tem, omitida nos demais. O desenho e o leitor de tela dizem `baixa velocidade` e `alta velocidade`.
- **Resistores** — Os resistores passam a ser um efeito próprio, o de banco, que também vale para o resistor de dois terminais. Nada muda para quem os usa como carga.
- **Formato** — A versão 16 acrescenta só tipos, com o mesmo DTO. A leitura da versão 1 a 15 não muda.
- **Códigos** — Nenhum código novo. `motor_fault` ganha `both_windings`, `rotor_open` e `missing_capacitor`.
- **Motores de passo** — Entram na [ADR-025](#adr-025--motores-de-passo), sem controlador.
- **Fora do modelo** — Velocidade em rotações, escorregamento, partida do rotor por etapas e o capacitor como componente.

**Verificação** — [CA-73](PRD.md#cenários-de-aceite) cobre as duas velocidades e o Dahlander, [CA-74](PRD.md#cenários-de-aceite), o rotor bobinado, e [CA-75](PRD.md#cenários-de-aceite), o trifásico como monofásico. As ferramentas e a janela são conferidas em `argio-tools/tests/desk.rs` e em `argio-desktop/src/tests/reader.rs`.

## ADR-025 — Motores de passo

**Proposta** — Os dois motores de passo entram **sem controlador**: quem gera a sequência de fases é o desenho do usuário, com botões, contatos e fontes. O motor lê o campo das bobinas a cada estado estável e move o rotor. Os tipos novos entram no formato na versão 17.

- **Tipos** — `motor.stepper.bipolar` (`A+`, `A-`, `B+`, `B-`) e `motor.stepper.unipolar` (`A1`, `A2`, `AC`, `B1`, `B2`, `BC`, com `AC` e `BC` as derivações centrais). Os dois têm papel `Motor`, rótulo `M` e são de corrente contínua: não se misturam com corrente alternada ([ADR-020](#adr-020--corrente-alternada-simbólica-terra-e-curtos)).
- **Bobinas** — Cada bobina, ou cada metade dela no unipolar, é uma carga como a armadura de um motor de corrente contínua: só conduz entre dois condutores vivos distintos, e duas em série com outra carga são carga em série.
- **Campo** — Cada bobina vale `0` (sem corrente), `1` ou `-1`. No bipolar, vale `1` com o positivo em `+` e `-1` com o positivo em `-`. No unipolar, as metades de `1` e de `2` valem `1` e `-1`, e as duas juntas se anulam. As duas bobinas juntas dão oito direções, em ordem: `A`, `A` com `B`, `B`, `-A` com `B`, `-A`, `-A` com `-B`, `-B` e `A` com `-B`. Sem corrente nenhuma, o campo some e o rotor fica.
- **Passo** — O rotor acompanha a direção do campo pelo caminho mais curto: de um a três oitavos de volta, para qualquer lado, é um a três **meios-passos**, e um passo inteiro vale dois. Um campo que vira meia volta de uma vez não diz para que lado, e o rotor não se move, mas continua onde estava, para o passo seguinte. O primeiro campo só alinha o rotor, sem contar passo. Só vale o estado estável: estados intermediários da estabilização não contam.
- **Estado** — `Motion` ganha `steps`, a posição em meios-passos a partir da partida, positiva no sentido de `right`. A sessão guarda a posição e a direção do rotor, como guarda a contagem. O giro (`Spin`) de um motor de passo é o sentido do último passo, e é `Stopped` no estado em que ele não andou.
- **Relatório** — As ferramentas ganham `positions`, a posição de cada motor de passo, omitido sem eles. O `running` traz o motor de passo só no estado em que ele andou, com o sentido. O relatório da linha de comando ganha as linhas `positions`. A janela e o leitor de tela dizem `Posição: N meios-passos`, e o símbolo é o do motor de corrente contínua com uma escada no lugar dos traços.
- **Formato** — A versão 17 acrescenta só tipos, com o mesmo DTO. A leitura da versão 1 a 16 não muda.
- **Códigos** — Nenhum código novo, e nenhum defeito novo de motor.
- **Fora do modelo** — Torque, velocidade, perda de passo, microspassos, passos por volta e controlador de motor de passo (categorias 6 e 11 do roadmap, `Adiado`).

**Verificação** — [CA-76](PRD.md#cenários-de-aceite) cobre o bipolar, [CA-77](PRD.md#cenários-de-aceite), o unipolar, e [CA-78](PRD.md#cenários-de-aceite), a corrente contínua e as cargas em série. As ferramentas e a janela são conferidas em `argio-tools/tests/desk.rs` e em `argio-desktop/src/tests/reader.rs`.

## ADR-026 — Número de exibição dos terminais

**Proposta** — Cada terminal pode mostrar, ao lado dele, um número escolhido pela pessoa, como `13` e `14` em um contato ou `A1` e `A2` em uma bobina. O número é **só o texto mostrado**: o terminal continua se chamando como no catálogo para fios, ferramentas, simulação e códigos. O número entra no formato na versão 18 (issue #16).

- **Modelo** — `Component::numbers` é um mapa do nome do terminal, no catálogo, para um `Designation`: de 1 a 8 caracteres, sem caracteres de controle e sem espaços nas pontas. Sem entrada, o terminal mostra o nome do catálogo. O domínio não confere os nomes, como já não confere cores: o catálogo recusa, como `unknown_terminal`, um número para um terminal que o tipo não tem.
- **Formato** — A versão 18 acrescenta `params.terminals`, um objeto de nome para número, omitido sem entradas. O DTO é o mesmo das versões 1 a 17, e a saída continua canônica, com as chaves em ordem.
- **Edição** — `Edit::Number` troca o número de um terminal, ou o devolve ao nome do catálogo com `None`, como todas as edições com desfazer. A operação `number` das ferramentas recebe o terminal pelo nome do catálogo (`S1.1`) e o número, ou `null`. O código novo é `invalid_designation`.
- **Relatório** — `describe` traz `numbers` em cada componente que tem algum, sempre como dado. As ferramentas seguem citando os terminais pelo nome do catálogo, inclusive para ligar fios.
- **Janela** — O painel de propriedades tem um campo por terminal, com o nome do catálogo de dica, em componentes com mais de um terminal. Vazio devolve o nome do catálogo. O número aparece ao lado do terminal, para fora do corpo, sempre nos terminais renomeados. A opção `Números dos terminais`, em Preferências, mostra também os nomes do catálogo nos demais. O leitor de tela diz o número que está na tela.
- **Fora do modelo** — Numerar automaticamente, aviso de números repetidos no mesmo componente e o número no rótulo de um contato (`K1.13`).

**Verificação** — [CA-79](PRD.md#cenários-de-aceite) cobre a edição, o desfazer, a recusa de um terminal que o tipo não tem e a simulação sem mudança. As ferramentas são conferidas em `argio-tools/tests/desk.rs` e a janela em `argio-desktop/src/tests.rs`.

## ADR-027 — Variações de um componente

**Proposta** — Hoje cada variação de uma peça é um tipo próprio do catálogo: o contato NA e o NF, o sensor NPN e o PNP, o disjuntor de um e de três polos. O painel de propriedades passa a trocar o tipo do componente selecionado por uma variação dele, sem apagar e refazer o desenho (issue #17). Nada muda no formato `.aio`: o tipo continua sendo a chave gravada, e as chaves de hoje seguem válidas.

- **Aspectos** — `argio_catalog::variations` deriva da chave do tipo três aspectos, e só vale o que o catálogo tem: o arranjo dos contatos (`no`, `nc`, `no_nc`, `co`), a saída de um sensor (`2w`, `npn`, `pnp`) e os polos de um dispositivo multipolar (`i`, `ii`, `iii`, `iiii`, `in`, `iiin`). Um tipo troca dentro da família e do mesmo papel: um contato continua contato, e um botão continua botão. O sensor tem dois aspectos, trocados um por vez.
- **Correspondência** — `argio_catalog::correspondence(de, para)` diz para onde vai cada terminal. Mesmo nome nos dois tipos segue o nome (sensores e polos). Os contatos de nomes diferentes casam por tipo: o par aberto com o aberto e o fechado com o fechado (`13`/`14` com `1`/`2`, `11`/`14` do comutado), e o que sobra casa na ordem. Um sensor de dois fios liga `1` a `BN` e `2` a `BK`, e o `BU` só existe nos de três fios. Cada terminal recebe no máximo um fio. Um teste percorre todas as trocas que o catálogo oferece e confere que há correspondência, que ela é injetora, que só usa terminais dos dois tipos e que a volta existe.
- **Edição** — `Edit::Retype` troca o tipo em uma etapa do histórico. Mantém posição, rotação, rótulo, vínculo com a bobina, cor admitida pelo tipo novo e os números dos terminais que seguem. Os fios dos terminais com correspondente vão para o terminal novo e são retraçados. Os dos terminais sem correspondente são desligados, como em `Disconnect`: o resto da rede continua ligado entre si. Desfazer restaura tudo. Um tipo que não é variação do atual é recusado como `not_a_variation`, sem mudar nada.
- **Decisão sobre fios que perdem o terminal** — O fio é apagado e a janela avisa, e não a troca recusada: quem escolhe 2 fios em um sensor de 3 fios já sabe que o terminal `BU` some, e desfazer devolve o fio. A operação das ferramentas não tem aviso e usa a mesma regra.
- **Ferramentas** — A operação `retype` recebe o rótulo e o tipo novo. O `catalog` traz, em `variations`, os tipos em que cada um troca, por aspecto.
- **Janela** — Um campo por aspecto no painel de propriedades, com o nome do aspecto e a opção atual, alcançável pelo teclado. O painel rola, e cada campo segue o foco. A faixa e a biblioteca mostram todos os tipos ([ADR-034](#adr-034--janela-no-estilo-de-um-programa-de-cad)), e trocar pelas propriedades evita refazer o desenho.

**Verificação** — [CA-80](PRD.md#cenários-de-aceite) cobre a troca que mantém fios e vínculo, a que desliga fios, a dos sensores, a recusa e o desfazer. As ferramentas ficam em `argio-tools/tests/desk.rs`, a regra de correspondência em `argio-catalog/src/variants.rs` e a janela em `argio-desktop/src/tests.rs`.

## ADR-028 — Camadas por condutor e por cor

**Proposta** — A janela esconde e mostra partes do desenho por camada, como em programas de CAD, mapeadas para o que o modelo já tem: uma camada por tipo de condutor (`CONDUCTORS`) e uma por cor de componente (issue #19). Nada muda no formato `.aio`, no catálogo, na simulação nem nas ferramentas.

- **Estado só da janela** — `Layers` guarda o que está escondido e vale enquanto a janela estiver aberta. Não vai ao arquivo nem às preferências: uma camada escondida que voltasse na próxima abertura faria um desenho parecer incompleto. Guardar nas preferências continua possível depois, sem mudar o projeto.
- **O que cada camada esconde** — Uma camada de condutor esconde só os fios daquele tipo, e as junções cujos fios estão todos escondidos. Uma camada de cor esconde só os componentes com aquela cor escolhida. Fios sem condutor e componentes sem cor escolhida não têm camada e aparecem sempre. Esconder uma cor não esconde os fios ligados ao componente.
- **Esconder não é apagar** — O projeto, o histórico e a simulação ficam como estão: um componente escondido continua acendendo e girando. Fica fora do desenho, do mouse, do retângulo de seleção e do cursor ao desenhar um fio.
- **Teclado e leitor de tela** — O que está escondido continua alcançável pelo teclado, e o leitor de tela o anuncia como oculto, no fim do nome. A barra de estado diz quantas camadas estão escondidas.
- **Janela** — O controle `Camadas` fica na aba Editar e nas Preferências. Tem uma caixa por condutor e por cor, e `Mostrar todas`. Os fios já têm cor e sigla pelo condutor, e nenhuma cor nova entra.
- **Fora do modelo** — Isolar uma camada (mostrar só ela) e guardar a escolha com o projeto.

**Verificação** — [CA-81](PRD.md#cenários-de-aceite) confere o desenho, o mouse, a simulação e o teclado, e `layers/tests.rs` confere o mapa das camadas com o catálogo.

## ADR-029 — Faixa de comandos e área de desenho

**Ver também** — A [ADR-034](#adr-034--janela-no-estilo-de-um-programa-de-cad) refaz a faixa, os menus, o catálogo e as cores. A linha de comando, as coordenadas e os grupos de propriedades descritos aqui continuam valendo.

**Proposta** — Organizar a janela com uma faixa de abas, desenho ao centro, propriedades à direita e linha de comando sobre a barra de estado (#20). A faixa substitui o menu principal. Arquivo, Editar, Assistente, Preferências e Ajuda mostram seus comandos ao selecionar a aba. Ver tudo e Simular/Parar executam a ação direto na faixa.

- A aba Editar abre o catálogo inteiro ou um de seus grupos. O catálogo começa recolhido e `A` ou `Insert` continua levando à inserção pelo teclado. As propriedades são separadas em Geral, Cor, Tempo e Terminais conforme o tipo selecionado.
- A linha de comando interpreta uma operação de `argio edit` por vez e a encaminha pelo mesmo histórico do projeto. Os verbos dos três idiomas funcionam em qualquer idioma da janela. `?` lista os verbos. Erros preservam a entrada para correção.
- A barra de estado mostra as coordenadas do ponteiro ou do cursor de teclado. A grade pode ser ocultada, e o encaixe permanece ativo porque o esquema usa coordenadas inteiras.
- A faixa, o catálogo, as propriedades, a linha de comando e a barra de estado participam do percurso de `F6`. As ações têm rótulos traduzidos, foco visível e avisos acessíveis. O tema azul-acinzentado usa as variantes clara e escura do aplicativo.

**Verificação** — [CA-83](PRD.md#cenários-de-aceite), percurso da interface nos três idiomas e contraste nos dois temas.

## ADR-030 — Detectores de quatro fios

**Proposta** — Modelar saídas complementares em detectores magnéticos, capacitivos, indutivos e fotoelétricos (#18). Cada família tem `detector.<família>.npn.no_nc` e `detector.<família>.pnp.no_nc`. Os terminais são `BN` (+, marrom), `BU` (−, azul), `BK` (NA, preto) e `WH` (NF, branco). Como nos de três fios, a alimentação eletrônica é simbólica. Um estado de detecção comanda os dois caminhos. Em repouso, só `WH` conduz. Na detecção, só `BK` conduz. NPN comuta o negativo e PNP, o positivo.

- A troca para quatro fios mantém `BN` e `BU`. O antigo `BK` vai para a saída de mesmo comportamento, `BK` em NA ou `WH` em NF. A troca inversa conserva a saída correspondente. Trocar NPN por PNP no modelo de quatro fios conserva os quatro terminais.
- O formato v19 acrescenta as chaves ao esquema JSON e usa a mesma estrutura. O [circuito de referência](../fuzz/seeds/aio-v19-detector.aio) liga duas lâmpadas a um detector NPN. Com `argio simulate` e os eventos `B1 -`, devem acender H2, H1 e H2, nessa ordem. No PNP, a carga retorna ao negativo.

**Verificação** — [CA-82](PRD.md#cenários-de-aceite) percorre as oito variantes, o retorno ao repouso, a saída interrompida e o curto durante a detecção.

## ADR-031 — Abas de esquemas na janela

**Proposta** — Início reúne arquivos recentes e cada aba retém seu projeto, histórico,
vista, simulação e tempo. Até 12 projetos podem ficar abertos. Cada projeto tem sua
fila de E/S e sua sessão de recuperação. Uma autorização do assistente, com o
nome do projeto na janela, fica vinculada à aba autorizada até o fechamento.
As preferências v2 guardam até dez caminhos recentes e o tema escolhido. A
janela começa no tema escuro, com opções Claro e Sistema.

## ADR-032 — Valores de exibição

**Proposta** — `params.display` no formato v20 guarda anotações opcionais.
O catálogo anuncia os campos e as unidades permitidos por tipo. A operação
`display_value` aplica um campo ao histórico e aceita `null` para removê-lo.
Por exemplo, `{"op":"display_value","component":"G1","field":"voltage","value":"24 V"}`.
As quantidades usam texto decimal canônico com unidade, como `0.75 kW`, a faixa
usa `4..6 A` e a observação admite até 512 caracteres. Os valores ficam no
painel e no leitor de tela. Mostrar valores desenha os dados técnicos perto
do rótulo. O documento continua elétrico e o motor ignora esses dados.

## ADR-033 — Desenho dos símbolos e terminais dos detectores

**Proposta** — Os tipos seguem o desenho da [biblioteca visual](simbolos.md), com
os terminais do catálogo. A caneta ganha arcos, setas e letras. As letras são nomes de
terminais e siglas da norma, ficam de pé em qualquer rotação e não passam pelo catálogo
de textos. O desenho continua a mostrar o estado durante a simulação.

O detector de três fios passa a ter o positivo em cima, o negativo embaixo e a saída à
direita, alinhada ao centro. No de quatro fios, só a alimentação muda de lugar. Isso muda
o ponto em que o fio chega, então o formato sobe para a versão 21, com a mesma estrutura
da 20. Na leitura das versões 1 a 20, cada fio ligado a um terminal que mudou ganha um
vértice no lugar antigo. O componente não se move, as ligações são as mesmas e o traçado
da pessoa é mantido. O vértice é dispensado quando o fio já segue pela mesma reta, e
também quando o arquivo está no limite de vértices: nesse caso o último trecho pode ficar
inclinado até a próxima edição.

A leitura fica em `argio-storage`, que não conhece o catálogo. Por isso os deslocamentos
antigos e novos desses detectores estão escritos em `format/detectors.rs`, e não mudam
com o catálogo. Uma nova mudança de terminais precisa de outra versão.

**Alternativa recusada** — Deslocar o componente uma unidade manteria os fios da
alimentação, mas poderia pô-lo sobre um vizinho.

**Verificação** — [CA-86](PRD.md#cenários-de-aceite) e o teste
`every_lead_should_end_on_a_terminal`, que confere cada traço com o seu terminal.

## ADR-034 — Janela no estilo de um programa de CAD

**Proposta** — A janela é refeita com a aparência do protótipo: barra de título própria, menus,
faixa de componentes em cinco abas e uma de opções, abas de projeto, painel lateral, linha de comando e barra de estado.
Substitui, da [ADR-029](#adr-029--faixa-de-comandos-e-área-de-desenho), a faixa, os menus, o catálogo
e as cores. O projeto, o formato, as ferramentas e a simulação não mudam.

- **Só o que funciona aparece** — O protótipo tem botões sem ação no ArgIO, como imprimir, usuário e
  os modos `POLAR` ou `OTRACK`. Eles ficam de fora até existirem. O encaixe na grade é mostrado como
  informação, e não como botão, porque o esquema só usa coordenadas inteiras.
- **Barra de título** — A janela abre sem a decoração do sistema. `window/title.rs` desenha a logo, o
  acesso rápido, o nome do projeto, a procura e os controles, e trata de mover e redimensionar.
- **Linha de comando e histórico** — A linha de comando flutua, centrada no pé do desenho, que vai até
  a barra de estado. Enquadrar e seguir o cursor não usam a parte coberta. As respostas, as recusas e
  as pendências ficam na aba Histórico do painel lateral, que aparece sozinha ao iniciar a simulação,
  ao responder um comando e ao recusar uma ação. As propriedades voltam ao parar a simulação e ao
  escolher algo no desenho. O histórico mostra o mais novo primeiro, para o começo dispensar rolagem.
- **Faixa gerada do catálogo** — `window/families.rs` põe cada tipo em um grupo pela chave, e um
  teste confere que todos têm lugar. Cada botão mostra o desenho real do símbolo. Abaixo de
  1000 × 640, cada grupo é só um menu.
- **Faixa no padrão clássico** — Cada grupo tem de um a três botões grandes, até duas colunas de três
  miniaturas com o nome ao lado e o menu dos demais (RF-54). Os grandes são fixos, escolhidos em
  `families.rs`, para o botão não mudar de lugar. Quando não cabem, os grupos encolhem da direita para
  a esquerda: uma coluna, depois só os ícones, depois um botão só, e por último a faixa rola. O nome
  da miniatura é o nome traduzido com as abreviações de cada idioma (`brief_names`), e não um texto
  novo por tipo.
- **Aba de opções** — `window/options.rs` reúne as ações sobre o desenho (RF-51). Cada botão chama a
  mesma função do menu, do atalho ou da barra de estado, e nada existe só na aba, a não ser as
  ferramentas de mover, de ampliar uma área e de mover a vista. Elas são variantes de `Tool`, e a de
  mover também tem o atalho `M`. A aba não aparece na biblioteca, que só lista tipos. Durante a
  simulação a faixa é desabilitada, menos esta aba, em que cada botão decide por si.
- **Biblioteca** — Fica no painel lateral, junto das propriedades. A procura ignora maiúsculas e
  acentos. `A` ou `Insert` leva a ela, e `Enter` pega o primeiro resultado. Depois da escolha, o
  painel volta ao que mostrava. Um tipo também pode ser arrastado para o desenho.
- **Área de desenho** — A bússola e os eixos ficam atrás do desenho. O centro da bússola enquadra o
  desenho, e ela some quando há algo no lugar, para não tapar nem roubar o clique.
- **Cores** — O tema escuro usa o azul-carvão do protótipo, e o claro, tons equivalentes. A linha de
  comando é clara nos dois. Onde a cor do protótipo não passa no contraste do PRD, vale o contraste.
- **Ícones** — São desenhados em código, com a cor do tema. As máscaras da Microsoft saíram, e com
  elas o aviso de licença. A logo do pacote é a mesma da janela.

**Consequências** — Sem a decoração do sistema, a janela perde o menu dela e, em alguns ambientes, o
encaixe nas bordas da tela. Os atalhos do sistema para mover e fechar continuam. Isso só foi
conferido em Linux com X11 e com o compositor Wayland `weston`. Falta conferir em outros compositores Wayland, Windows e macOS.

**Verificação** — [CA-83, CA-87, CA-92 e CA-95](PRD.md#cenários-de-aceite), o percurso da janela nos três
idiomas, em três tamanhos, e o contraste nos dois temas.

## ADR-035 — Conversores, partida eletrônica e diodo

**Proposta** — O retificador, as fontes de alimentação e os variadores criam um **sistema de
condutores à parte**, como o transformador da [ADR-022](#adr-022--transformadores-e-resistor-trifásico).
A partida eletrônica é um conjunto de contatos com o próprio comando, e o diodo leva o potencial de
corrente contínua em um só sentido. Os tipos novos entram no formato na versão 22.

- **Tipos** — `supply.rectifier` e `supply.psu.1ph` (`L`, `N`, `+`, `-`), `supply.psu.3ph` (`L1`,
  `L2`, `L3`, `+`, `-`), `power.drive.ac.ii` e `power.drive.ac.iii` (saída `U`, `V`, `W`),
  `power.drive.dc.ii` e `power.drive.dc.iii` (saída `A1`, `A2`), `power.soft_starter` (`L1` a `L3`,
  `T1` a `T3`, comando em `A1` e `A2`), `power.diode` (`A`, `K`) e `coil.solenoid` (`A1`, `A2`). Nos
  variadores, `II` tem entrada monofásica, e `III`, trifásica.
- **Entrada** — Só corrente alternada. A de dois terminais é uma carga entre dois condutores vivos
  quaisquer, e a de três precisa de três fases distintas. Faltando uma, não há saída.
- **Saída** — Existe enquanto a entrada estiver alimentada. É isolada: uma carga entre ela e a rede
  não recebe corrente, ligá-la à rede ou a outra fonte por fio é `short_circuit`, e ao PE,
  `earth_short`, com a mesma decisão por padrão da ADR-022.
- **Comando dos variadores** — `FWD` e `REV`, cada um com `COM`, são cargas comuns, e podem vir da
  rede ou de uma fonte. `REV` pode ficar sem fio. Com os dois energizados não há saída. O comando
  entra no estado que a simulação repete até estabilizar, como uma bobina, e por isso um variador
  que corta o próprio comando é `oscillation`.
- **Sentido** — No variador CA, `REV` troca a ordem das fases, e no CC, a polaridade. O motor decide
  o sentido pelas regras que já tinha.
- **Partida eletrônica** — `L1`-`T1`, `L2`-`T2` e `L3`-`T3` fecham enquanto `A1`-`A2` estiver
  energizado. Não é um sistema à parte, porque o contator de desvio, comum nela, liga cada entrada à
  própria saída e não pode ser curto.
- **Diodo** — Em corrente contínua, leva o positivo do anodo para o catodo e o negativo no sentido
  contrário. Duas fontes podem alimentar o mesmo ponto por diodos. É curto só quando junta os dois
  polos da mesma alimentação ou chega ao PE, e a lista de causa inclui o diodo. Entre duas cargas, a
  favor da corrente, continua `loads_in_series`. Em corrente alternada ele não conduz, porque a meia
  onda não é simulada, e o aviso `diode_without_direct` diz isso quando o esquema não tem corrente
  contínua.
- **Corrente e motor** — Com um retificador no esquema, motores CC e CA convivem. Um motor na
  corrente errada não gira e tem o defeito `wrong_current`. Uma bateria com corrente alternada
  continua `mixed_supplies`.
- **Relatório** — Conversores com saída, partidas comandadas e eletroválvulas aparecem em
  `energized`. Os papéis novos no catálogo são `converter`, `starter`, `diode` e `solenoid`.
- **Formato** — A versão 22 acrescenta só tipos, com o DTO da versão 21.
- **Fora do modelo** — Rampa, velocidade, tensão, ondulação, meia onda, ponte montada com diodos
  avulsos, blocos de comando separados (C06-05, C06-06, C06-11 e C06-12) e controladores de motor
  de passo.

**Verificação** — [CA-88, CA-89 e CA-90](PRD.md#cenários-de-aceite), em
`argio-app/tests/acceptance.rs`. As ferramentas são conferidas em `argio-tools/tests/desk.rs`, e o
desenho automático, em `argio-app/tests/arrange.rs`.

## ADR-036 — Folha em PDF e impressão

**Proposta** — `Arquivo > Exportar PDF…` grava o desenho em uma folha, e `Imprimir…` (`Ctrl+P`) abre
a mesma folha no leitor de PDF do sistema, de onde a pessoa imprime.

- **Um desenho só** — A folha usa as formas que a tela desenharia (`canvas/sheet.rs`), em um contexto
  do `egui` à parte, no tema claro, sem grade, seleção, marcas de edição nem estado da simulação.
  Símbolo novo já sai no PDF.
- **PDF à mão** — `pdf.rs` escreve uma página com traços, preenchimentos e texto. Não entra
  dependência nova, porque o que se usa do formato é pouco e fixo. O texto é texto: dá para procurar
  e copiar.
- **Fonte** — A Tinos, com as medidas da Times New Roman e licença OFL, vai inteira no arquivo, cerca
  de 520 KB. As fontes padrão do PDF não têm letras como `Ω`. Os textos do desenho são medidos na
  tela com outra letra, então cada linha é centrada no lugar da original.
- **Folha** — A4 deitada. Se uma unidade de grade ficar menor que 2,5 mm, A3. Um desenho maior que
  isso é reduzido para caber. A unidade não passa de 5 mm. A margem esquerda tem 20 mm, e as outras,
  10 mm.
- **Moldura e zonas** — Como no desenho técnico (ISO 5457): duas molduras, e na faixa entre elas as
  colunas `A` a `H` e as linhas `1` a `6`.
- **Carimbo** — Embaixo, em toda a largura (ISO 7200): título, cliente, número do desenho, programa,
  projetista, responsável técnico, quem aprovou, data, revisão, escala (`S/E`), formato e folha
  (`1/1`). A data é digitada, porque o programa não conhece o fuso horário da pessoa. Sem título, vale
  o nome do arquivo. Com camadas ocultas (ADR-028), uma nota acima do carimbo diz quantas são.
- **Dados do carimbo** — Fazem parte do documento: mudam por `Edit::TitleBlock`, entram no histórico e
  são gravados em `title_block`, na versão 24 do formato. O motor não os lê.
- **Gravação** — Pela thread de E/S, atômica, por `argio_storage::export`. O projeto não conta como
  salvo. Sem a confirmação do diálogo do sistema, um arquivo que existe não é substituído.
- **Impressão** — Não há API de impressão comum aos três sistemas sem dependência nova, e o leitor de
  PDF já tem escolha de impressora, cópias e prévia. O arquivo é sempre `impressao.pdf`, na pasta de
  dados da pessoa, para não acumular cópias do desenho.
- **Fora desta decisão** — Várias folhas, logotipo, imagem, DXF, o
  carimbo pelas ferramentas de assistentes e exportação pela
  linha de comando ou por assistentes: o desenho dos símbolos está em `argio-desktop`.

**Verificação** — [CA-91](PRD.md#cenários-de-aceite), em `argio-desktop/src/tests/print.rs`, e as
falhas de disco em `argio-storage/tests/export.rs`. Abrir o leitor do sistema fica em `main.rs`, sem
teste automatizado.

## ADR-037 — Comando, sinalização e sensores complementares

**Proposta** — Entram 32 tipos da biblioteca visual que o catálogo não tinha, de 177 para 209. A
maior parte reusa um papel que já existia; o formato passa à versão 23, só com os tipos novos.

- **Alimentação + −** — `source.dc.pair` tem o comportamento de `source.dc2`, desenhada com os dois
  polos embaixo, lado a lado. A fonte CC continua desenhada como pilha, e as duas existem.
- **Terra** — `source.ac.earth` é o mesmo ponto que o `PE` de qualquer fonte, e nunca alimenta.
  Como o `PE`, é de corrente alternada.
- **Transformador trifásico** — `supply.transformer.iii` tem `1`, `2`, `3` no primário e `4`, `5`,
  `6` no secundário. O secundário só existe com as três fases, e mantém a ordem delas: trocar duas
  no primário inverte o sentido de um motor no secundário.
- **Relé de impulsos** — `coil.impulse` muda os contatos vinculados a cada pulso na bobina, e os
  mantém sem alimentação. É um papel novo, `Impulse`.
- **Relé com contato** — `relay.complete` é uma bobina e um contato NA no mesmo componente (papel
  `Relay`). Não se vinculam outros contatos a ele.
- **Seletores** — O de duas posições é um interruptor NA com as marcas `0` e `I`. O de três fecha
  `13–14` em `I` e `23–24` em `II`: o clique leva a `I`, e Shift+clique, a `II`; repetir o gesto
  volta a `0`.
- **Sinalização** — Indicador e lâmpada intermitente são lâmpadas, e campainha e buzina, sinais
  sonoros. O piscar não é simulado. O indicador tem o mesmo desenho do sinalizador.
- **Blocos retificadores** — Quatro conversores sem comando: 2 ou 3 terminais na entrada e na saída.
- **Controladores CA e CC** — Só desenho, sem terminais nem comportamento, como na biblioteca visual.
- **Sensores** — Reflex e proximidade seguem os outros detectores, com 2 fios, NPN e PNP, NA e NF.
  A barreira em um componente tem o emissor (`BN`, `BU`) e o contato do receptor (`1`, `2`). O fim
  de curso de alavanca existe só em NA.
- **Terminais laterais** — O acerto dos fios passa a olhar até 3 unidades do centro de um
  componente. Antes, um fio podia ficar sobre o `PE` de um motor movido para cima dele.

**Verificação** — [CA-93](PRD.md#cenários-de-aceite), em `argio-app/tests/acceptance.rs`, e o
desenho, nas regras de `argio-desktop/src/symbol/tests.rs`.

## ADR-038 — Animação do motor

**Proposta** — Na simulação, um motor girando é desenhado com um anel de duas setas que dá meia
volta por segundo, no sentido do motor. O anel substitui a seta parada.

- **Quadros** — Só um motor girando e à vista pede o próximo quadro, a cada 50 ms. Parado, fora da
  simulação, fora da tela ou em camada oculta, a janela volta a esperar a pessoa.
- **Sem sentido** — Um motor que só se sabe que gira roda o anel no horário, sem pontas.
- **Motor de passo** — Para onde o pulso o deixou, então o anel fica parado.
- **Ligação** — `Y` ou `Δ` são traços no lugar da alimentação, para se ler sem aproximar.
- **Fora do desenho** — A folha em PDF, a lista de componentes e a edição continuam com o motor em
  repouso. O leitor de tela já dizia o sentido e a ligação, e não muda.

**Verificação** — [CA-94](PRD.md#cenários-de-aceite), em `argio-desktop/src/tests.rs`, e o sentido
do anel, em `argio-desktop/src/symbol/motors.rs`.
