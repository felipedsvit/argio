#!/bin/sh
# Gera os pacotes de Linux em target/entrega, sem assinatura (ADR-012).
#
# Uso: packaging/linux/build.sh [commit]
#
# Só entra o que está no commit, por padrão o último. Assim, um arquivo esquecido na pasta, como uma
# chave, não tem como chegar a um pacote.
set -eu
cd "$(dirname "$0")/../.."
commit=${1:-HEAD}
out=target/entrega

git archive "$commit:packaging/linux" | docker build --quiet --tag argio-pacotes - >&2
rm -rf "$out"
mkdir -p "$out"
git archive "$commit" |
    docker run --rm --interactive --env "SOURCE_DATE_EPOCH=$(git log -1 --format=%ct "$commit")" \
        --env ARGIO_TUF_ROOT --env ARGIO_MINISIGN_PUBLIC \
        --env ARGIO_TUF_BASE --env ARGIO_RELEASE_BASE --env ARGIO_INSTALL_FORMATS \
        argio-pacotes sh -euc 'mkdir /src; cd /src; tar -x; exec sh packaging/linux/package.sh' \
        >"$out/tudo.tar"
tar -x -f "$out/tudo.tar" -C "$out"
rm "$out/tudo.tar"
(cd "$out" && sha256sum -- * >SHA256SUMS && cat SHA256SUMS)
