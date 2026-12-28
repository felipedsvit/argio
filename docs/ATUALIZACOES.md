# Canal estável do ArgIO

A [ADR-016](ADR.md#adr-016--verificação-e-instalação-de-atualizações) descreve as decisões. O código de produção só consulta um canal quando a compilação contém as duas âncoras públicas. A instalação de cada formato tem uma habilitação adicional. Uma compilação sem canal mantém o menu disponível e explica a indisponibilidade. Nenhuma opção do projeto `.aio` controla estes valores.

## Preparar a distribuição

Publicar em [`felipedsvit/argio`](https://github.com/felipedsvit/argio), o próprio repositório do código. Antes da primeira entrega do canal, habilitar as [releases imutáveis](https://docs.github.com/en/code-security/how-tos/secure-your-supply-chain/establish-provenance-and-integrity/prevent-release-changes). Criar cada release como rascunho, anexar todos os arquivos e só então publicar, porque depois da publicação não é possível acrescentar nem trocar arquivos. O título e as notas na página do GitHub continuam editáveis, por isso o aplicativo usa as notas autenticadas no catálogo.

A tag `v*` é compilada com `--locked` conforme a ADR-012. Guardar o commit, identificação do fluxo, SBOM, avisos e hashes dos arquivos finais. A CI ainda não gera os pacotes nem o [atestado de procedência](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations) (pendência da ADR-012). Quando gerar, atestar os arquivos pelo fluxo que os produziu e conferir o atestado antes de promover a entrega.

O aplicativo lê os metadados em `pub/stable/`, então o canal só funciona depois que essa pasta existir na branch `pub` com os metadados TUF. A branch `pub` é só do canal: recebe os commits de `stable/`, e `dev` não é enviado para ela. Assim a renovação diária não faz `main` divergir de `dev`.

A credencial que grava em `pub` alcança o repositório do código. Antes de ligar a renovação, proteger `main`, `dev` e as tags `v*` contra essa credencial, e habilitar as releases imutáveis.

Usar uma raiz TUF com três chaves offline e quórum de duas, validade de um ano e instantâneos consistentes. Preparar e testar a raiz com as ferramentas do [TUF](https://theupdateframework.github.io/specification/latest/). Usar chaves diferentes para `targets`, `snapshot`, `timestamp` e aprovação Minisign. Guardar as privadas fora da árvore do projeto. Reservar ao serviço de renovação apenas a chave de `timestamp`. Conservar cópias protegidas em locais separados.

### Configuração de compilação

| Variável de compilação | Conteúdo |
| --- | --- |
| `ARGIO_TUF_ROOT` | JSON da raiz pública assinada, obtido de fonte independente e conferido antes da compilação. |
| `ARGIO_MINISIGN_PUBLIC` | Linha em base64 da chave pública aprovada, sem o comentário. |
| `ARGIO_TUF_BASE` | URL HTTPS com barra final para homologação. O padrão é `https://raw.githubusercontent.com/felipedsvit/argio/pub/stable/`. |
| `ARGIO_RELEASE_BASE` | URL HTTPS com barra final. O padrão é `https://github.com/felipedsvit/argio/releases/download/`. |
| `ARGIO_INSTALL_FORMATS` | Extensões validadas, separadas por vírgula, sem espaços. Exemplo de homologação Linux com `deb,rpm,AppImage`. Omitir para permitir apenas consulta. |
| `ARGIO_PUBLISHER` | SHA-256 hexadecimal do certificado Authenticode em DER ou identificador da equipe Apple. Obrigatório para instalar nesses sistemas. |

Usar uma compilação separada para homologação com ambas as URLs e chaves próprias, em perfis de usuário de teste. Em Linux, exportar as variáveis públicas antes de rodar `packaging/linux/build.sh`, que as repassa ao Cargo no contêiner. Incluir somente URLs e chaves públicas. A configuração de um processo já iniciado não muda o canal.

O Linux identifica o AppImage pelo caminho real do binário em `APPDIR` e pela presença de `APPIMAGE`. Para `/usr/bin/argio-desktop`, consulta a lista do pacote Debian ou o proprietário RPM. O MSI, ZIP e DMG precisam incluir o arquivo de texto `argio.package` ao lado do executável com `msi`, `zip` ou `dmg`. Sem identificação, somente consulta. O ZIP portátil tem raiz plana com `argio.exe`, `argio-desktop.exe`, a marca do pacote, `AVISOS.md` e `LICENCAS-DE-TERCEIROS.txt`. A imagem macOS contém `ArgIO.app` na raiz.

## Homologar e habilitar por formato

Começar por Debian com `.deb`, Fedora com `.rpm` e Ubuntu com AppImage. Compilar duas versões consecutivas com as mesmas âncoras de teste e servir os metadados e os arquivos assinados em um endereço HTTPS isolado. Se o servidor usar uma CA de laboratório, confiar nela apenas no perfil de teste. Em Linux, `SSL_CERT_FILE` pode apontar para o PEM da CA no processo de teste.

Associar `application/vnd.debian.binary-package` e `application/x-rpm` a um gerenciador de pacotes no perfil de teste. O ArgIO confere a categoria `PackageManager` do aplicativo associado por `xdg-mime` antes de abrir o arquivo por `xdg-open`. Repetir sem a associação e conferir **Salvar pacote**, a igualdade do SHA-256 e a janela aberta. A exportação não substitui arquivos existentes.

Na janela da versão anterior, baixar e confirmar a entrega. Conferir o instalador do sistema ou a pasta do AppImage. Em seguida, reabrir o projeto de referência, repetir a simulação e verificar preferências e recuperação. Anotar o resultado dos CA-41 a CA-49 por formato e incluir em `ARGIO_INSTALL_FORMATS` apenas os aprovados. A primeira compilação pública será instalada manualmente para trazer as âncoras de produção. Windows e macOS entram em entregas seguintes, após os testes nativos de assinatura e instalação.

A compilação pública usa as âncoras de produção. Gerar novos hashes para esses arquivos finais e obter a aprovação offline antes de publicá-los.

## Preparar a oferta

1. Assinar os executáveis e o MSI em Windows. Assinar, notarizar e anexar o comprovante no macOS. Produzir os pacotes finais, avisos e SBOM. Reunir tudo em uma pasta e gerar um único `SHA256SUMS`, com nomes simples únicos. Excluir a própria lista e a assinatura dela.
2. Conferir os hashes, tag, procedência disponível e exercício de referência. Na máquina de aprovação, assinar a lista com o comentário confiável exato `argio X.Y.Z`, como na ADR-012. Conferir em uma segunda máquina. Uma assinatura do executável isolado não satisfaz o contrato.
3. Preparar `catalogo.json` fora da pasta de pacotes conforme o [exemplo sintético completo](../fuzz/seeds/update.json). O objeto v1 contém `schema`, `version` SemVer estável, `notes` em texto simples para `pt-BR`, `es` e `en`, `sums_sha256` sobre os bytes de `SHA256SUMS`, e `packages`. Usar os hashes SHA-256 hexadecimais em minúsculas e tamanhos em bytes.
4. Cada pacote declara `os` (`linux`, `windows`, `macos`), `arch` (`x86_64`, `aarch64` ou `universal` no macOS), `format` (`deb`, `rpm`, `appimage`, `msi`, `zip`, `dmg`), `minimum` com três componentes numéricos, `name`, `size` e `sha256`. O mínimo se refere ao kernel no Linux, versão do sistema no macOS e versão com build no Windows. Publicar apenas combinações efetivamente homologadas. O nome segue `argio-X.Y.Z-<identificação>.<extensão>`, com `.AppImage` para o portátil Linux.
5. Gerar uma árvore local de preparação com o comando abaixo. Os caminhos são exemplos. As chaves TUF locais aceitam Ed25519 PKCS#8 em DER. O número de série deve superar todas as versões de metadados anteriores, inclusive as renovações diárias, exceto a raiz. Usar uma cópia da árvore já publicada, mantendo o histórico de raízes e alvos. Sobre ela, o comando recusa uma versão inferior e um catálogo diferente para a mesma versão: mudar só as notas exige uma versão nova.

```sh
cargo run --locked -p argio-update --example channel -- \
  --root "$RAIZ_PUBLICA" --output "$PREPARACAO/stable" \
  --timestamp-key "$CHAVE_TIMESTAMP" release \
  --assets "$PACOTES" --catalog "$CATALOGO" --public-key "$MINISIGN_PUBLICA" \
  --targets-key "$CHAVE_TARGETS" --snapshot-key "$CHAVE_SNAPSHOT" --serial "$SERIE"
```

O comando confere a assinatura da lista, o comentário, os nomes, os tamanhos e cada hash. Assina os metadados e prepara o alvo `stable.json`. Não cria tags nem faz publicação externa. Publicar os arquivos da versão em `vX.Y.Z` no repositório, confirmar os downloads anônimos e só então promover a árvore `stable/metadata/` e `stable/targets/` em um único commit na branch `pub`. A mesma versão não admite mudança de catálogo. Corrigir com uma versão superior.

## Renovar e recuperar

Executar diariamente em uma cópia atualizada do canal. Disponibilizar ao processo de renovação somente a raiz pública, a árvore publicada e a chave de `timestamp`.

```sh
cargo run --locked -p argio-update --example channel -- \
  --root "$RAIZ_PUBLICA" --output "$PREPARACAO/stable" \
  --timestamp-key "$CHAVE_TIMESTAMP" renew
```

Publicar somente o novo `stable/metadata/timestamp.json`, na branch `pub`, após conferir a execução. A validade é de sete dias. Alertar se a renovação falhar, se faltarem menos de três dias para expirar o timestamp ou menos de 14 dias para expirar os demais metadados. Renovar `targets` e `snapshot` offline antes de 90 dias com o mesmo catálogo, nova série e o comando `release`. A renovação diária recusa um snapshot que já não cobre a próxima semana.

Monitorar uma cópia fiel da árvore publicada com o comando abaixo. Ele verifica a cadeia TUF com a raiz pública, lista as expirações e sai com erro se a cadeia for inválida ou se algum prazo estiver abaixo do limite. Encaminhar a saída de erro ao alerta da tarefa agendada. A checagem usa somente a raiz pública e a cópia do canal.

```sh
cargo run --locked -p argio-update --example channel -- \
  --root "$RAIZ_PUBLICA" --output "$COPIA_PUBLICADA/stable" status
```

- **Troca de chaves TUF** — Emitir a raiz N+1, autorizada pelos quóruns antigo e novo. Manter cada raiz numerada. Se a nova raiz revogar a chave que assinou o timestamp publicado, executar `release` em uma pasta de preparação vazia com a nova raiz, as novas chaves e uma série maior que as já publicadas. Sobrepor os novos arquivos à cópia do canal, preservando as raízes numeradas e os alvos anteriores. Conferir a consulta com uma instalação que ainda embute a raiz antiga antes de publicar a árvore de uma vez. Se o quórum raiz for comprometido, interromper o canal e distribuir uma compilação de recuperação com âncoras novas por meio independente.
- **Troca de chave Minisign** — Na troca planejada, assinar a nova pública com a antiga e publicar uma versão de transição aprovada pela chave antiga que embuta a nova. Conservar a transição disponível para instalação manual. Em comprometimento, suspender ofertas, retirar o acesso aos arquivos afetados, informar o incidente pelos canais independentes e distribuir uma nova base verificada fora do canal. Uma chave baixada do servidor não substitui a chave embutida.
- **Falha de instalação** — Conservar o pacote confiável anterior e recorrer aos mecanismos do sistema. Em ZIP e AppImage, reabrir o anterior se o novo falhar. Para reverter uma entrega, publicar uma correção com versão superior. Nunca reduzir a versão no catálogo nem apagar o estado de confiança para contornar uma recusa.

## Verificação

Rodar `cargo test --locked -p argio-update`, `cargo test --locked -p argio-update --example channel` e `cargo test --locked -p argio-desktop`. A homologação automatizada usa chaves descartáveis, HTTP restrito a testes locais e pacotes sintéticos. Para o leitor do catálogo, usar `cargo fuzz run -s none update -- -seed_inputs=fuzz/seeds/update.json -max_len=131072 -max_total_time=600`.

Para cada formato, instalar uma versão anterior, salvar um projeto, preservar outro com cópia de recuperação e configurar um idioma. Validar o cancelamento, as falhas CA-44 a CA-47 e depois a atualização completa. Reabrir o projeto, executar o circuito de selo e conferir idioma e recuperação. Repetir com leitor de tela e nas duas arquiteturas da edição Universal. Registrar versão, arquitetura, sistema, formato e resultado antes de habilitar a instalação na compilação pública.
