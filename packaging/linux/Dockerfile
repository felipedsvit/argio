# Onde os pacotes de Linux são gerados (ADR-006). Nada disto precisa existir no computador.
#
# Debian 12 tem uma glibc mais antiga que a dos sistemas atendidos, e o executável só funciona em
# uma glibc igual ou mais nova que a de onde foi compilado.
FROM rust:1.100.1-slim-bookworm@sha256:e7e97f5b70b6b2ddad4aa07a235d2cf56863618ea254483aebf9e93fbac6f3bc

RUN apt-get update \
    && apt-get install -y --no-install-recommends cmake desktop-file-utils dpkg-dev file rpm \
        squashfs-tools \
    && rm -rf /var/lib/apt/lists/*

RUN cargo install --locked cargo-auditable@0.7.8 \
    && cargo install --locked --features cli cargo-about@0.9.3 \
    && cargo install --locked cargo-cyclonedx@0.5.10 \
    && rm -rf "$CARGO_HOME/registry"

# O que abre o AppImage, antes do conteúdo. O `cargo-packager` o baixaria sem conferir.
ADD --checksum=sha256:2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d \
    https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
    /opt/appimage-runtime
