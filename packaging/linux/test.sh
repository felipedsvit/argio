#!/bin/sh
# Instala os pacotes de target/entrega em sistemas limpos e descartáveis, e os usa.
#
# As capturas da janela e os registros ficam em target/entrega-teste, para uma pessoa olhar.
set -eu
cd "$(dirname "$0")/../.."
out=target/entrega-teste
rm -rf "$out"
for case in debian:trixie=deb debian:trixie=wayland ubuntu:24.04=deb fedora:44=rpm ubuntu:24.04=AppImage fedora:44=AppImage; do
    system=${case%=*} kind=${case#*=}
    shots=$out/$(echo "$system-$kind" | tr : -)
    mkdir -p "$shots"
    echo "== $kind em $system"
    docker run --rm \
        --volume "$PWD/target/entrega:/entrega:ro" \
        --volume "$PWD/packaging/linux/smoke.sh:/smoke.sh:ro" \
        --volume "$PWD/$shots:/capturas" \
        --env "OWNER=$(id -u):$(id -g)" \
        "$system" sh /smoke.sh "$kind" >"$shots/registro.txt" 2>&1 ||
        { tail -n 30 "$shots/registro.txt"; echo "FALHOU: $kind em $system"; exit 1; }
    tail -n 1 "$shots/registro.txt"
done
