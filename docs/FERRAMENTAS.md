# ArgIO — Ferramentas de segurança, qualidade e diagnóstico

Este guia explica como usar cada ferramenta. Os motivos das escolhas estão na [ADR-009](ADR.md#adr-009--padrões-de-código-e-testes), na [ADR-011](ADR.md#adr-011--auditoria-e-cadeia-de-suprimentos), na [ADR-012](ADR.md#adr-012--assinatura-e-publicação-dos-pacotes) e na [ADR-016](ADR.md#adr-016--verificação-e-instalação-de-atualizações).

As versões são as publicadas em 16/12/2026. Os comandos de toda mudança, do `cargo-fuzz`, dos pacotes de Linux, do `cargo audit bin`, do `minisign` e da espera de 7 dias foram executados neste projeto. Os demais seguem a documentação de cada ferramenta e ainda precisam ser confirmados na primeira execução.

## Resumo

| Ferramenta | Quando | Bloqueia |
| --- | --- | --- |
| `cargo fmt`, `cargo clippy` | Toda mudança | Sim |
| `cargo deny` 0.22 | Toda mudança | Sim |
| Espera de 7 dias do Cargo | Toda atualização de dependência | Sim |
| `criterion` | Antes de uma entrega e ao mexer no motor ou no leitor | Não |
| `cargo-fuzz` 0.13.2 | Toda semana | Não; abre correção |
| `cargo-auditable` 0.7.8 | Toda entrega | Sim |
| `cargo audit bin` (`cargo-audit` 0.23.0) | Toda entrega e toda semana | Sim na entrega |
| `minisign` 0.12 | Toda entrega | Sim |
| `cargo flamegraph`, `perf`, Instruments, `heaptrack`, `dhat`, `cargo-bloat`, `cargo-llvm-lines` | Somente quando houver problema | Não |

## Em toda mudança

```sh
cargo fmt --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked
cargo test --locked -p argio-update --example channel
cargo deny check
```

O `cargo deny` confere vulnerabilidades, licenças, origem e crates proibidos. Por isso, não é preciso rodar também `cargo audit` sobre o `Cargo.lock`. O exemplo `channel` não é executado pelo `cargo test --locked` do workspace e prepara e renova uma árvore local com chaves descartáveis. O `clippy` cruzado para Windows e macOS exige `cmake` e compilador de C por causa de `aws-lc-sys`.

### Integração contínua

Os comandos acima são executados no computador de quem faz a mudança. O fluxo [`ci.yml`](../.github/workflows/ci.yml) os repete no GitHub **somente ao enviar uma tag de versão**, como `v0.2.0`: `clippy` e testes em Windows, Linux e macOS, formatação em Linux e `cargo deny` com as regras de [`deny.toml`](../deny.toml). As ações são fixadas por hash de commit, e o fluxo só pode ler o repositório.

- A execução a cada envio está comentada no arquivo, por causa do custo. Cada execução completa custa por volta de US$ 0,24 depois da franquia.
- Uma falha que só ocorra em Windows ou macOS aparece apenas na tag. Nesse caso, corrigir e criar uma tag nova, sem publicar a anterior.
- Em repositório privado, os minutos consomem a franquia da conta e depois são cobrados. O minuto custa US$ 0,006 em Linux, US$ 0,010 em Windows e US$ 0,062 em macOS ([preços do GitHub](https://docs.github.com/en/billing/reference/actions-runner-pricing), consultados em 17/12/2026).

O fluxo [`lembrete-eframe.yml`](../.github/workflows/lembrete-eframe.yml) abre uma issue em 22/12/2026 se o `eframe` ainda estiver na versão 0.38.0. Usa um minuto em Linux, uma única vez. Apagar o arquivo ao cumprir a [ADR-013](ADR.md#adr-013--egui-0380-até-22122026).

### Espera de 7 dias

Em `.cargo/config.toml`:

```toml
[registry]
global-min-publish-age = "7 days"
```

O Cargo ignora versões mais novas que isso ao resolver dependências e aceita as que já estão no `Cargo.lock`. Exceção para correção de segurança urgente, só no comando da atualização e registrada na revisão:

```sh
CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p <crate>
```

### Desempenho

```sh
cargo bench --locked -p argio-app
```

Mede abrir, salvar, iniciar a simulação e acionar um botão no projeto de referência, e compara com a execução anterior na mesma máquina. O projeto fica em `target/tmp/referencia.aio`. Para medir a janela com ele, em Linux com Wayland:

```sh
cargo build --release --locked -p argio-desktop
WAYLAND_DEBUG=client target/release/argio-desktop target/tmp/referencia.aio 2> quadros.txt
```

- Cada quadro é um `wl_surface.commit` depois de um `attach` na mesma superfície. A diferença entre os horários de dois quadros seguidos, durante um arraste, é o tempo a comparar com o [limite do PRD](PRD.md#desempenho).
- A frequência da tela limita o resultado. Repetir com a janela vazia mostra quanto vem do sistema. As medidas do PRD usaram uma tela virtual de 240 Hz, sem monitor.
- O tempo até o primeiro quadro fica no registro local, em `first_frame_ms`.

### Registro local

A janela grava versão, códigos de problema, duração das operações e pânicos em `registro.log`, na pasta de dados do usuário:

| Sistema | Pasta |
| --- | --- |
| Linux | `~/.local/share/argio` |
| Windows | `%LOCALAPPDATA%\ArgIO` |
| macOS | `~/Library/Application Support/ArgIO` |

O arquivo não contém rótulos, conteúdo de projetos nem caminhos ([ADR-011](ADR.md#adr-011--auditoria-e-cadeia-de-suprimentos)). Pode ser pedido a quem relata um problema.

## Toda semana

**`cargo-fuzz`** altera arquivos válidos ao acaso, guarda os aceitos que alcançam código novo e continua a partir deles. A maior parte das alterações troca valores e mantém o JSON válido (`fuzz/src/lib.rs`), para chegar às regras que vêm depois do leitor de JSON. Precisa de Linux ou macOS e de um compilador de C++. O crate fica em `fuzz/`, fora do workspace, e por isso os comandos de toda mudança não o conferem.

```sh
cargo install cargo-fuzz --version 0.13.2 --locked
cargo fuzz run -s none aio -- -seed_inputs=docs/exemplos/selo.aio -max_len=16384 -timeout=10 -max_total_time=600
cargo fuzz run -s none recovery -- -seed_inputs=fuzz/seeds/recovery.json -max_len=16384 -timeout=10 -max_total_time=600
cargo fuzz run -s none preferences -- -seed_inputs=fuzz/seeds/preferences.json -max_len=16384 -timeout=10 -max_total_time=600
cargo fuzz run -s none update -- -seed_inputs=fuzz/seeds/update.json -max_len=131072 -timeout=10 -max_total_time=600
```

- `-s none` desliga o sanitizer, que exigiria Rust nightly. Os crates do projeto não têm `unsafe` para ele conferir.
- Uma falha encerra o comando com erro e grava a entrada em `fuzz/artifacts/<alvo>/`. `cargo fuzz tmin -s none <alvo> <arquivo>` a reduz.
- Cada falha vira um teste comum antes da correção.
- Para testar a versão 9 com os tipos novos, usar também `fuzz/seeds/aio-v9.aio` em `-seed_inputs`. Para os atrasos da versão 10, `fuzz/seeds/aio-v10-timed.aio`. Para o contador e a biestável da versão 11, `fuzz/seeds/aio-v11-counter.aio`. Para a corrente alternada, a tomada e o limitador da versão 12, `fuzz/seeds/aio-v12-mains.aio`. Para os motores da versão 13, `fuzz/seeds/aio-v13-motors.aio`. Para o transformador e o resistor trifásico da versão 14, `fuzz/seeds/aio-v14-transformers.aio`. Para os motores de corrente contínua e o freio da versão 15, `fuzz/seeds/aio-v15-dc-motors.aio`. Para as duas velocidades, o Dahlander, o rotor bobinado e o trifásico como monofásico da versão 16, `fuzz/seeds/aio-v16-speeds.aio`. Para os motores de passo da versão 17, `fuzz/seeds/aio-v17-steppers.aio`. Para o número de exibição dos terminais da versão 18, `fuzz/seeds/aio-v18-numbers.aio`.
- Para os detectores NA+NF de quatro fios da versão 19, usar `fuzz/seeds/aio-v19-detector.aio`. Para os valores de exibição da versão 20, usar `fuzz/seeds/aio-v20-values.aio`. As entradas descobertas ficam em `fuzz/corpus/`, fora do Git, e aceleram a execução seguinte.

**`cargo audit bin`** reexamina os executáveis das versões mantidas. Encontra avisos publicados depois da entrega.

```sh
cargo audit bin <executável>
```

## Em toda entrega

1. **Gerar os pacotes de Linux.** Só precisa de Docker. O resultado fica em `target/entrega`: os três pacotes, a lista de componentes (SBOM) de cada executável, os avisos de licença, as instruções de conferência e `SHA256SUMS`.

   ```sh
   packaging/linux/build.sh            # do último commit; aceita outro como argumento
   ```

   A compilação leva a lista de dependências embutida (`cargo auditable`) e os três `--remap-path-prefix` da [ADR-009](ADR.md#adr-009--padrões-de-código-e-testes). Só entra o que está no commit: uma mudança ainda não gravada fica de fora.

2. **Usar os pacotes em sistemas limpos.** Instala cada um, faz o exercício de referência pela linha de comando e o simula na janela, confere a associação com `.aio` e remove o pacote.

   ```sh
   packaging/linux/test.sh
   ```

   Olhar as capturas em `target/entrega-teste`. O teste percebe que a tela mudou ao pressionar o botão, mas não que ela esteja bonita ou legível.

3. **Procurar avisos de segurança nos executáveis**, com a lista embutida neles.

   ```sh
   cargo audit bin <executável>
   ```

4. **Assinar com `minisign`**, seguindo a [sequência de publicação](ADR.md#adr-012--assinatura-e-publicação-dos-pacotes).

### `minisign`

| Sistema | Instalação |
| --- | --- |
| Debian e Ubuntu | `apt install minisign` |
| macOS | `brew install minisign` |
| Windows | `scoop install minisign` ou `choco install minisign` |

Criar a chave uma única vez, no computador de quem aprova as entregas e fora da pasta do projeto:

```sh
minisign -G -p argio.pub -s ~/.minisign/argio.key
```

O programa pede uma senha. Não usar `-W`, que grava a chave sem proteção. Só `argio.pub` pode ser publicado ou versionado.

Assinar a lista de hashes, na pasta dela, com nome e versão no comentário:

```sh
minisign -S -s ~/.minisign/argio.key -m SHA256SUMS -t 'argio 0.2.0'
```

Verificar em Linux:

```sh
CHAVE='<conteúdo da segunda linha de argio.pub>'
versao=0.2.0
[ "$(minisign -V -Q -P "$CHAVE" -m SHA256SUMS)" = "argio $versao" ] &&
  sha256sum -c --strict --ignore-missing SHA256SUMS
```

Conferir só `minisign -V` não basta: a assinatura de uma versão antiga continua válida. É a comparação com `argio $versao` que recusa a troca.

## Somente quando houver problema

Começar pelo sintoma. Medir sempre a versão otimizada, guardar o resultado anterior à mudança e repetir a medição na mesma máquina.

| Sintoma | Ferramenta | Sistema |
| --- | --- | --- |
| Operação acima do [limite do PRD](PRD.md#desempenho) | `cargo flamegraph` | Todos |
| O gráfico não explica a lentidão | `perf` | Linux |
| Lentidão só em macOS | Instruments | macOS |
| Memória crescente ou pico ao abrir projeto | `heaptrack` | Linux |
| Alocações demais em uma função conhecida | `dhat` | Todos |
| Executável cresceu sem explicação | `cargo-bloat` | Todos |
| Compilação lenta ou código genérico demais | `cargo-llvm-lines` | Todos |

```sh
# Onde o tempo é gasto. Gera flamegraph.svg. Em Linux, precisa do perf instalado.
cargo flamegraph --bin argio-desktop

# Contadores do processador e detalhes por função
perf stat -e cycles,instructions,cache-misses target/release/argio-desktop
perf record --call-graph dwarf target/release/argio-desktop && perf report

# macOS
xcrun xctrace record --template 'Time Profiler' --launch -- target/release/argio-desktop

# Memória. O primeiro comando informa o arquivo gerado.
heaptrack target/release/argio-desktop
heaptrack --analyze <arquivo-gerado>

# Tamanho do executável, por crate e por função
cargo bloat --release --crates
cargo bloat --release -n 20

# Código genérico que mais gera instruções
cargo llvm-lines -p argio-simulation --release | head -20
```

- O perfil de entrega já mantém as informações de linha que `flamegraph` e `perf` usam.
- `dhat` exige mudar o código para trocar o alocador, e a própria documentação o descreve como experimental. Usar em uma branch descartável.
- Se a correção resultar em um limite novo, criar um benchmark `criterion` para ele. A ferramenta de diagnóstico não entra na integração contínua.

## Adiadas ou fora

`cargo-vet`, `cargo-geiger`, Miri, sanitizers e `hyperfine` não fazem parte da primeira versão. Motivos na [ADR-009](ADR.md#adr-009--padrões-de-código-e-testes) e na [ADR-011](ADR.md#adr-011--auditoria-e-cadeia-de-suprimentos).
