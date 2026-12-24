# Conferir uma entrega do ArgIO

A conferência mostra que os arquivos foram aprovados pelo projeto, pertencem à versão anunciada e não mudaram no caminho. Não exige conta, e funciona sem internet depois de baixar os arquivos.

1. Baixar, na mesma pasta, o pacote desejado, `SHA256SUMS` e `SHA256SUMS.minisig`.
2. Instalar o [`minisign`](https://jedisct1.github.io/minisign/): `apt install minisign` em Debian e Ubuntu, `dnf install minisign` em Fedora, `brew install minisign` em macOS e `scoop install minisign` em Windows.
3. Obter a chave pública do projeto **fora da página de download**. Quem trocasse os pacotes trocaria também uma chave publicada ao lado deles. A chave do projeto tem o ID `16ADB23A41D5C933` e está no repositório, em [`packaging/minisign.pub`](minisign.pub): a linha a usar é a segunda.
4. Na pasta dos arquivos, executar o bloco do seu sistema, com a versão anunciada e a chave.

O resultado só vale se o nome do pacote aparecer com `OK` ou `SUCESSO`. Em qualquer outro caso, não instalar.

## Linux

```sh
versao=1.0.0
CHAVE='cole aqui a chave pública'
[ "$(minisign -V -Q -P "$CHAVE" -m SHA256SUMS)" = "argio $versao" ] &&
    sha256sum -c --strict --ignore-missing SHA256SUMS
```

## macOS

```sh
versao=1.0.0
CHAVE='cole aqui a chave pública'
[ "$(minisign -V -Q -P "$CHAVE" -m SHA256SUMS)" = "argio $versao" ] &&
    shasum -a 256 -c --strict --ignore-missing SHA256SUMS
```

## Windows, no PowerShell

```powershell
& {
    $ErrorActionPreference = 'Stop'
    $versao = '1.0.0'
    $chave = 'cole aqui a chave pública'
    $aprovado = minisign -V -Q -P $chave -m SHA256SUMS
    if ($aprovado -cne "argio $versao") { throw 'Assinatura recusada' }
    $conferidos = 0
    foreach ($linha in Get-Content SHA256SUMS) {
        $hash, $nome = $linha -split ' [ *]', 2
        if (-not (Test-Path -LiteralPath $nome)) { continue }
        if ((Get-FileHash -LiteralPath $nome -Algorithm SHA256).Hash -ne $hash) { throw "$nome mudou" }
        "${nome}: OK"
        $conferidos++
    }
    if ($conferidos -eq 0) { throw 'Nenhum arquivo da lista está nesta pasta' }
}
```
