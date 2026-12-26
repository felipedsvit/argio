# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

ArgIO é um editor e simulador desktop de esquemas elétricos de comando, em Rust. Ser operável por IA (servidor MCP próprio) e por linha de comando são características principais do produto (ADR-014). O núcleo sem interface, a linha de comando e o servidor MCP sobre arquivos existem e estão testados. A janela (`argio-desktop`) edita, simula, abre, salva, consulta e instala atualizações (ADR-016) e atende um assistente ao vivo (ADR-015), em português, espanhol e inglês, com o mouse ou só com o teclado, descreve o desenho a leitores de tela e só foi conferida em Linux.

## Comandos

```sh
cargo fmt --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked

cargo test --locked -p argio-app --test acceptance ca_17   # um cenário de aceite
cargo test --locked -p argio-domain --lib                  # testes de unidade de um crate
cargo test --locked -p argio-update                        # atualizador
cargo test --locked -p argio-update --example channel      # release e renovação locais
cargo bench --locked -p argio-app                          # medidas no projeto de referência
cargo fuzz build -s none                                   # alvos de `fuzz/`, fora do workspace
cargo run -p argio-desktop
cargo run -p argio-cli -- simulate docs/exemplos/selo.aio S1 - S0
cargo run -p argio-cli -- mcp --folder docs/exemplos   # servidor MCP sobre arquivos
cargo run -p argio-cli -- mcp                          # sobre a janela aberta
packaging/linux/build.sh && packaging/linux/test.sh    # pacotes de Linux, em contêineres (Docker)
```

- **Atalhos no `Makefile`.** `make help` lista os alvos. Para poupar saída, usar as versões `-q`, que o assistente deve preferir: `make gates-q` (fmt, lint, suíte e clippy cruzado), `make test-q`, `make test-ca-q ID=ca_62`, `make test-crate-q CRATE=argio-simulation`, `make fuzz-q TARGET=aio SECS=60`. Sucesso sai em uma linha com a contagem. Falha sai com as linhas do erro e o caminho do log em `target/make/`; abrir o log só se essas linhas não bastarem. Os alvos sem `-q` mostram a saída inteira. `make check-tools` mostra quais ferramentas opcionais estão instaladas, e `audit`, `deny` e os demais alvos de análise avisam o comando de instalação quando falta, sem instalar nada. Se um alvo mudar, atualizar esta seção.
- **A integração contínua roda em `dev`, `main`, tags `v*` e à mão** (`.github/workflows/ci.yml`), em três sistemas. O repositório é público e os runners padrão não são cobrados. Mudança só em `.md`, `.claude/` ou `LICENSES/` não dispara.
- Erros em código `#[cfg(windows)]` ou `#[cfg(unix)]` não aparecem em Linux. Depois de mexer nele, conferir os outros alvos. O atualizador traz `aws-lc-sys`, que exige `cmake` e compilador de C mesmo para só analisar:

  ```sh
  rustup target add x86_64-pc-windows-msvc aarch64-apple-darwin
  cargo clippy --all-targets --locked --target x86_64-pc-windows-msvc -- -D warnings
  cargo clippy --locked -p argio-update --all-targets --target x86_64-pc-windows-gnu -- -D warnings
  ```

- `.cargo/config.toml` faz o Cargo ignorar versões publicadas há menos de 7 dias. `too new` é essa regra, não uma falha. Não contornar: a exceção é só para correção de segurança (ADR-011).
- `eframe` tem versão exata, e a troca segue a ADR-013. `deny.toml` impede o uso de `egui` e `eframe` fora de `argio-desktop`, de `rmcp` fora de `argio-cli`, de `interprocess` fora de `argio-tools`, de `sys-locale` e `tracing-subscriber` fora de `argio-desktop`, de `tough`, `reqwest`, `minisign`, `minisign-verify` e `zip` fora de `argio-update`, e de `criterion` fora de `argio-app`.

## Documentos que mandam no código

Ler a parte relevante antes de mudar comportamento, e atualizá-la na mesma mudança:

- `docs/PRD.md`: requisitos (`RF-xx`), cenários de aceite (`CA-xx`) e a matriz que liga os dois. Requisito novo exige um cenário. `argio-tools/tests/traceability.rs` confere a matriz e os testes, e tem a lista de cenários ainda sem teste, que só diminui.
- `docs/ADR.md`: todas as decisões, em um único arquivo com tabela de estado. ADR "Aceita" não muda de conteúdo: criar outra que a substitua. ADR "Proposta" pode ser editada.
- `docs/DDD.md`: modelo de domínio, invariantes e etapas de validação.
- `docs/FERRAMENTAS.md`: ferramentas de toda mudança, de entrega e de diagnóstico por sintoma.
- `docs/CODIGOS.md`: códigos de problema, gerado a partir de `argio-tools/src/code.rs`. Código novo é uma variante de `Code`. Para atualizar a tabela: `ARGIO_ATUALIZAR=1 cargo test --locked -p argio-tools --lib code`.
- `docs/formato/aio-v24.schema.json` e `docs/exemplos/selo.aio`: formato do projeto (a leitura aceita as versões 1 a 24, cada uma com o seu DTO em `argio-storage/src/format/`). Os testes incluem o exemplo na compilação, então alterá-lo muda resultados.

## Arquitetura

```
argio-domain  <-  argio-catalog  <-  argio-simulation
      ^---------  argio-storage
argio-app: casos de uso; coordena os quatro
argio-update: rede, chaves TUF, aprovação minisign e instalador; só por argio-desktop, sem tocar no projeto
argio-tools: ferramentas em JSON para assistentes e linha de comando, e a conversa com a janela aberta; só por argio-app
argio-desktop: egui; usa o núcleo por argio-app, argio-update para atualizações, e os códigos de problema por argio-tools
argio-cli: executável `argio`, com o servidor MCP; usa argio-tools e argio-app
```

Um projeto passa por estas etapas, e cada tipo prova que a anterior ocorreu:

1. `argio_storage::open` lê bytes e devolve um `Document`, com a integridade estrutural garantida por `argio-domain`.
2. `argio_catalog::check` devolve um `CheckedDocument`: tipos, terminais e vínculos contato-bobina válidos. Só esse tipo chega ao motor. `argio-storage` não conhece o catálogo, então quem abre ou recupera um arquivo precisa chamar `check`.
3. `argio_simulation::compile` devolve um `Circuit` ou todos os `Blocker` que impedem simular.
4. `Session::start` e `Session::press` executam o circuito.

Pontos que não se percebem lendo um arquivo só:

- **O domínio trata tipo de componente e terminal como texto opaco.** O significado elétrico está em `ElectricalRole`, no catálogo. Cada papel lista seus terminais (`pins`, com nome e posição) e, nos contatos e botões, os caminhos (`paths`): pares de terminais que abrem e fecham juntos com o mesmo acionamento, como os polos de um disjuntor ou os dois pares de um contato NA+NF. Os polos avulsos (`ElectricalRole::Pole`) têm um terminal, e todos os de mesmo sinal viram a mesma rede ao compilar. Uma alimentação de corrente alternada (`Mains`) tem um condutor por terminal, nomeado (`L`, `N`, `PE`, `L1`...): os de mesmo nome são a mesma rede, uma carga só é alimentada entre dois condutores vivos, e o `PE` nunca alimenta (ADR-020). Um motor (`Motor`) é como um conjunto de cargas que gira: o monofásico é uma carga, e os trifásicos olham o condutor que chega a `U1`, `V1` e `W1` e a ordem dele dá o sentido (ADR-021); `Session::motors` os devolve. Um transformador cria um sistema de condutores à parte, ligado enquanto o primário estiver alimentado, e uma carga só é alimentada entre condutores do mesmo sistema (ADR-022). Um conversor (`Converter`) cria um sistema do mesmo jeito, com corrente contínua ou três fases, e a partida eletrônica (`Starter`) são contatos com o próprio comando. O relé de impulsos (`Impulse`) muda os contatos vinculados a cada pulso, o relé com contato (`Relay`) é bobina e contato no mesmo componente, e o seletor de três posições usa o disparo como a posição `II` (ADR-037). Um diodo leva um condutor de corrente contínua a outra rede, em um só sentido: `engine::Potentials` diz a que redes cada condutor chega, e é por ele que se pergunta se algo está alimentado (ADR-035). Um borne (`Block`) une todos os terminais em uma rede. Um cabo ou conector (`Through`) une só os dois terminais de cada via na compilação elétrica. O roteador continua trabalhando com fios e junções. No relé térmico, o disparo comanda os caminhos separadamente dos botões pressionados. Um contator é uma bobina e polos vinculados pelo rótulo, como um contato auxiliar.
- **Cor e condutor só marcam o desenho.** `Component::color` e `Wire::conductor` são `Choice`, texto que o catálogo confere (`ElectricalRole::colors()` e `CONDUCTORS`). O motor não os lê. Uma edição nova de fio que apaga e refaz fios herda o condutor pelo terminal (`Draft::inherited`). Na janela, a cor sempre vem com uma sigla de `i18n` (`color.<chave>.mark`, `conductor.<chave>.mark`), para a cor não ser a única diferença; as cores de `tint.rs` seguem a ordem do catálogo, e `tint::tests` falha se as listas divergirem.
- **O tempo só passa por `Session::wait`** (`Action::Wait`, `+N` no CLI, `waits` no assistente, F8 na janela). O atraso fica na bobina (`Component::delays`); o contato temporizado não tem temporizador próprio, e o tipo do contato escolhe qual atraso vale. Um laço que pisca se distingue de um oscilante pelos atrasos vencidos, que entram na repetição de estados.
- **Um esquema incompleto é válido.** Contato sem bobina ou terminal solto abre, edita e salva. Só `compile` o recusa.
- **Toda edição é um `Change`**, com valor anterior e posterior de cada entidade. `apply` é tudo ou nada, e `inverse()` desfaz. Uma operação nova é uma variante de `argio_app::editor::Edit`, planejada em `editor/draft.rs`. O `Draft` junta várias alterações da mesma entidade, que `apply` recusaria repetidas.
- **Fio só tem trechos horizontais e verticais, e nunca passa sobre componente** (RF-15). `editor/settle.rs` garante isso no fim de cada edição ou lote: retraça ou recusa. Dentro de um lote, o estado intermediário pode violar a regra. `assert_readable`, em `argio-app/tests/common`, confere o resultado.
- **Uma interface só altera o projeto por `Project::perform(&Action)` ou `Project::batch`**, que bloqueiam a edição durante a simulação. Um `Halt` nessa chamada já deixa o projeto parado e editável.
- **`Session::press` recebe o conjunto completo de botões pressionados, em um único evento.** Soltar dois botões juntos ou em sequência dá resultados diferentes (CA-17).
- **`Session::press` consome a sessão.** Um `Halt` (curto, série, oscilação) não deixa estado parcial para consultar.
- **Resultados não dependem da ordem de inserção.** Coleções são `BTreeMap` por ID, e diagnósticos saem sempre na mesma ordem (ADR-004). No desenho automático (`editor/layout.rs`, `router.rs` e `arrange.rs`), o desempate é por rótulo, porque IDs novos são aleatórios.
- **Os códigos de `argio_tools::Code` e os campos do JSON são contrato público.** Renomear um quebra automações. Texto vindo do projeto só sai em campos de dados, nunca em mensagens, porque pode conter instruções para enganar um assistente.
- **Uma `Version` identifica projeto e revisão.** Um pedido feito sobre outra versão é recusado, e isso impede que um assistente sobrescreva o que a pessoa acabou de mudar.
- **Domínio, catálogo e simulação não acessam relógio, disco nem gerador de IDs.** Esses valores entram como argumento.

### Gravação (`argio-storage`)

- A saída é canônica: o mesmo documento gera sempre os mesmos bytes. Qualquer mudança no que o arquivo aceita, inclusive um tipo de componente novo, incrementa `version` e ganha um DTO próprio em `src/format/`.
- Acesso ao disco para abrir e gravar passa pela trait `Disk`. Os testes usam `FaultyDisk` (`tests/common/mod.rs`) para fazer falhar cada operação, uma a uma. Uma etapa nova na gravação precisa entrar na trait e na lista esperada de `failure_at_any_step_should_keep_a_complete_file`.
- Um destino que não pode existir usa `rename_new`, e não `rename`, que substituiria o arquivo que outro programa acabou de criar.
- `Saved::unconfirmed` preenchido significa que o conteúdo novo já está no destino, mas o projeto continua pendente. Nenhuma revisão conta como salva, nem a anterior.
- A trava de recuperação é solta com `unlock()` explícito. Só fechar o arquivo falha de forma intermitente em Unix, porque um processo filho em criação herda a trava.
- Os leitores de `.aio`, de recuperação e de preferências têm um alvo cada em `fuzz/`, que nenhum outro comando compila. Depois de mudar um leitor, rodar o alvo dele, como em `docs/FERRAMENTAS.md`. Um leitor novo ganha um alvo.
- As funções bloqueiam por até segundos. A janela só as alcança por `argio_app::workspace::Workspace`, que usa uma thread de E/S e entrega os resultados em `poll`. `argio_app::files` bloqueia, e é para a linha de comando.

### Janela (`argio-desktop`)

- `window.rs` tem a ordem dos painéis, as propriedades, os diálogos e o andamento dos pedidos. A aparência é a da ADR-034, e cada parte tem um arquivo em `window/`: `title.rs` (barra de título, sem a do sistema), `menus.rs`, `ribbon.rs` (faixa gerada do catálogo), `options.rs` (ações da aba de opções), `families.rs` (aba e grupo de cada tipo, pela chave), `library.rs` (painel lateral e procura), `console.rs` (linha de comando sobre o desenho e histórico no painel lateral), `status.rs` e `widgets.rs`. Um tipo novo do catálogo precisa caber em um grupo de `families.rs`, e o nome dele, abreviado por `brief_names`, precisa ser curto e distinto no grupo, ou o teste falha. `icons.rs` desenha os ícones e a logo. `command.rs` interpreta a linha de comando da janela e entrega as operações a `argio-tools`. `window/focus.rs` decide para onde vão as teclas. `canvas.rs` tem gestos e desenho, `canvas/keys.rs`, o desenho pelo teclado, e `canvas/reader.rs`, o que o leitor de tela encontra nele. `symbol/` desenha os símbolos com uma caneta que também mede: a área sensível de `view::body` vem dessa medida, e não de uma tabela. `view.rs` converte tela e desenho. `layers.rs` guarda o que as camadas escondem, só na janela (ADR-028): o desenho, o mouse e o retângulo respeitam, e o teclado e o leitor de tela, não. `canvas/scenery.rs` desenha a bússola, os eixos e a mira. `canvas/sheet.rs` junta as formas do desenho inteiro e `pdf.rs` as escreve em uma folha (ADR-036): uma forma do `egui` que o desenho passe a usar precisa entrar em `pdf.rs`, ou some do papel. `theme.rs` tem as cores e as medidas. `main.rs` só liga isso ao sistema, e é a única parte sem teste.
- Os testes (`src/tests.rs`) usam a janela inteira sem tela, com cliques e teclas. Esperar a thread de E/S com `settle`.
- Um quadro não pode pedir outro sem motivo: `send_viewport_cmd` sempre pede, então título e fechamento só são enviados quando mudam. A animação de um motor girando é um motivo, e pede com atraso (ADR-038): os testes param em um quadro que só pede outro depois de um tempo.
- Todo comando tem caminho pelo teclado, com foco visível (RF-09, ADR-003). Os testes de `src/tests/keyboard.rs` falham se um ponteiro for usado ou se o foco sumir. Para uma novidade:
  - painel novo entra em `Region`, para o `F6`;
  - item de menu ou de lista usa `picked`, porque o `egui` só os fecha com um clique;
  - item dentro de uma área que rola chama `follow_focus`;
  - botão de diálogo usa `buttons` ou `start_at`, e o foco começa no que não perde trabalho;
  - botão desenhado à mão chama `widget_info` com o nome dele;
  - cor nova passa pelo teste de `src/tests/contrast.rs`.
- O leitor de tela (ADR-003) recebe um nó por componente e terminal, e só quando está em uso. Para uma novidade:
  - painel ou diálogo novo chama `entitle`, com o nome dele;
  - texto que aparece sozinho e interessa a quem não vê passa por `announce`. O que não tem texto visível vai para `Voice::say`;
  - estado novo de componente entra em `spoken`, e `src/tests/reader.rs` confere o que é falado.
- As fontes do `egui` não têm vários símbolos gráficos. Usar palavras.
- Todo texto visível vem de `i18n.rs` (ADR-007). Uma mensagem nova é uma linha em `messages!` e outra em cada arquivo de `src/i18n/`. Código de problema e tipo de componente novos também precisam de texto nos três. Guardar a mensagem (`fn(Texts) -> &str` ou `Code`), e não o texto pronto, no que continua na tela: o idioma pode mudar.
- Os testes fixam o idioma em `window_in`. `assert_readable`, em `src/tests/languages.rs`, acusa texto cortado ou sobreposto. Uma tela nova entra em `tour`.

### Atualizações (`argio-update`, ADR-016)

- `argio-update` não recebe nem altera o projeto `.aio`; por isso fica fora de `argio-app`. O download só começa depois de um botão, e `VerifiedPackage::install` só é chamado depois de a pessoa confirmar e o diálogo de salvar resolver as alterações pendentes.
- Os valores `ARGIO_TUF_ROOT`, `ARGIO_MINISIGN_PUBLIC`, `ARGIO_TUF_BASE`, `ARGIO_RELEASE_BASE`, `ARGIO_INSTALL_FORMATS` e `ARGIO_PUBLISHER` entram por `option_env!` na compilação. Sem as duas âncoras públicas, o menu explica que o canal não está configurado. Fora de testes, a rede exige HTTPS. Os testes usam chaves descartáveis e HTTP local; o exemplo `channel` prepara e renova a árvore local.
- O alvo TUF é `stable.json`; o estado contra retorno fica em `stable/trusted.json`, e a agenda semanal em `atualizacoes/agenda.json`, ambos por usuário. A aprovação Minisign exige o comentário exato `argio X.Y.Z` e a lista `SHA256SUMS`, com o hash do pacote escolhido. O catálogo é dado de terceiros: só aparece como texto, sem virar caminho nem comando.
- `VerifiedPackage::prepare` e `install` conferem a assinatura nativa. O ZIP passa pela extração e pela conferência dos executáveis nos dois momentos. Os testes em Linux executam o extrator do ZIP com um verificador simulado. Authenticode, avaliação do DMG e instaladores reais precisam de homologação no sistema de destino.
- `Updater::new` lê `agenda.json` e identifica o pacote com `InstalledPackage::current()` na thread da interface; `notices()` lê os avisos de licença até 8 MiB ao abrir o diálogo. Medir em disco lento ao mexer nessas leituras.

### Registro local (ADR-011)

- `log.rs`, em `argio-desktop`, recebe os eventos do `tracing` e os grava em outra thread, por `argio_storage::append_log`. Os outros crates só emitem eventos, e os de outras bibliotecas são descartados.
- **Só entram números e textos fixos do programa.** Nunca registrar rótulo, caminho, mensagem de erro ou de pânico: a pessoa pode enviar o arquivo a outra. Um texto novo entra na lista de `src/tests/log.rs`, que confere cada valor.
- Um problema mostrado à pessoa passa por `log::problem`, com o `Code`. Um trabalho novo da thread de E/S recebe um nome em `Worker::send`.

### Assistente na janela (ADR-015)

```
assistente -> argio mcp -> live::Guest -> socket ou pipe local -> live::Host -> Window::attend -> Project
```

- `argio_tools::live` tem os dois lados da conversa. `Host` só entrega pedidos e acorda a janela. Quem os executa é `window/assistant.rs`, na thread da interface, com o mesmo `argio_tools::Assistant` que atende arquivos.
- Nada chega ao projeto antes de a pessoa permitir. Um pedido de que o assistente desistiu precisa ser retirado, para não ser executado depois da resposta de falha.
- Uma interação nova que deixe algo pela metade na janela (gesto, diálogo, texto) precisa entrar em `Window::is_busy`. O diálogo do sistema para escolher um arquivo já entra, por `next_ask` e `picked`.
- O assistente nunca confirma no lugar da pessoa. Na janela, `replace` de `save` não tem efeito.
- `Window::advance` roda também com a janela minimizada, quando não há quadro para desenhar. O que o assistente precisa fica nele, não em `show`.
- Mudar as mensagens trocadas incrementa `PROTOCOL`.
- Os testes de `argio-desktop/src/tests/assistant.rs` usam o socket real. Para um teste que espera a pessoa, usar `call_while`, que mantém a janela funcionando durante o pedido.

### Pacotes (`packaging`, ADR-006 e ADR-012)

- `linux/package.sh` monta uma árvore de arquivos só, e dela saem `.deb`, `.rpm` e AppImage. Um arquivo novo no pacote entra na árvore e em `linux/argio.spec`. Ainda não há pacotes de Windows e macOS.
- `build.sh` empacota um commit, não a pasta. Uma mudança sem commit fica de fora, e uma chave esquecida na pasta também.
- `winit`, `wgpu` e outras abrem bibliotecas do sistema pelo nome, durante a execução. Uma nova precisa ser escrita em `linux/control` e `linux/argio.spec`, porque nenhuma ferramenta a percebe. `test.sh` falha se faltar uma que a janela use em X11.
- Uma licença nova em `deny.toml` entra também em `packaging/about.toml`.
- O CA-29 executa o bloco de Linux de `packaging/CONFERIR.md`, e precisa do `minisign` instalado.

## Branches

Existem somente `dev`, `main` e `pub`. Trabalhar em `dev`, sem criar branches de tarefa. `pub` é o canal de atualização (`stable/`, ADR-016): não enviar `dev` para ela. A pasta pode estar em uso por outra sessão de agente: incluir no commit apenas os próprios arquivos, por caminho.

## Convenções

- Português em documentação, comentários e `///`. Inglês em identificadores, nomes de teste, mensagens de `#[error]` e commits (`feat(storage): ...`).
- Teste de cenário de aceite começa com o ID, como `ca_22_change_by_another_program_should_not_be_overwritten`. Se só cobre parte do cenário, um `///` diz o que falta.
- `unsafe` é proibido. `unwrap`, `expect`, `panic!` e `_` em `match` de `enum` são negados. A exceção usa `#[expect(..., reason = "...")]` no menor escopo. Funções auxiliares em `tests/` precisam dela, porque a liberação de `clippy.toml` só vale dentro de `#[test]` e `#[cfg(test)]`.
- Erros de biblioteca usam `thiserror`. `anyhow` só pode entrar em `argio-desktop`. Problema no circuito é dado (`Blocker`, `Halt`, `Warning`), não erro de programa.
- A chave privada do `minisign` não entra no repositório nem no GitHub Actions (ADR-012).
