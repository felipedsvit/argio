# ArgIO

Editor e simulador desktop de esquemas elétricos de comando, escrito em Rust. Também pode ser operado por linha de comando e por assistentes de IA, com um servidor MCP próprio.

> A simulação representa apenas estados lógicos de comando. Ela não calcula tensão, corrente nem dimensionamento e não substitui a revisão de um profissional habilitado.

## Situação

Versão 1.0.0, para Linux. A janela está em português, espanhol e inglês e só foi conferida em Linux.

## Instalar

Em Debian ou Ubuntu (amd64), baixar o `.deb` em [Releases](https://github.com/felipedsvit/argio/releases) e, na pasta do arquivo:

```sh
sudo apt install ./argio-1.0.0-amd64.deb
```

Exemplos e passo a passo, com imagens, no [wiki](https://github.com/felipedsvit/argio/wiki).

## Compilar e executar

Requer o `rustup`, que instala a versão definida em `rust-toolchain.toml`, além de `cmake` e um compilador de C.

```sh
cargo run -p argio-desktop
cargo run -p argio-cli -- simulate docs/exemplos/selo.aio S1 - S0
cargo run -p argio-cli -- mcp --folder docs/exemplos
cargo test --locked
```

Os pacotes de Linux (`.deb`, `.rpm` e AppImage) são gerados em contêineres Docker com `packaging/linux/build.sh`.

## Conferir um download

As entregas são assinadas com [`minisign`](https://jedisct1.github.io/minisign/). Chave pública, ID `16ADB23A41D5C933`, também em [`packaging/minisign.pub`](packaging/minisign.pub):

```text
RWQzydVBOrKtFonzFOV+7+CXGlhGfRXqunriNhXElvQCdPw9wU8bElBC
```

Passos em [`packaging/CONFERIR.md`](packaging/CONFERIR.md).

## Documentação

- [Requisitos](docs/PRD.md)
- [Decisões de arquitetura](docs/ADR.md)
- [Modelo de domínio](docs/DDD.md)
- [Ferramentas](docs/FERRAMENTAS.md)
- [Códigos de problema](docs/CODIGOS.md)

## Segurança

Veja [SECURITY.md](SECURITY.md).

## Licença

Copyright © 2026 felipedsvit. Software livre sob a [GNU AGPL versão 3](LICENSE) (`AGPL-3.0-only`). Os avisos de segurança elétrica e de privacidade estão em [LICENSES/AVISOS.md](LICENSES/AVISOS.md).

Componentes e fontes de terceiros seguem as próprias licenças. As fontes [Inter](fonts/layout/Inter/LICENSE.txt) (tela) e [Tinos](fonts/impressao/Tinos/OFL.txt) (impressão) usam a SIL Open Font License 1.1.
