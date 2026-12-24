#!/bin/sh
# Compila e empacota, dentro do contêiner. Os arquivos da entrega saem em um tar, na saída padrão.
set -eu
exec 3>&1 1>&2

here=packaging/linux
version=$(cargo pkgid --package argio-desktop)
version=${version##*[#@]}
name=argio-$version
target=x86_64-unknown-linux-gnu
tree=target/pacote
out=target/entrega
mkdir -p "$tree" "$out"

# De todos os sistemas, porque as ferramentas abaixo consultam a lista inteira.
cargo fetch --locked

# Sem os caminhos de quem compilou (ADR-009) e com a lista de dependências embutida (ADR-011).
native_paths="-ffile-prefix-map=$PWD=argio -ffile-prefix-map=$CARGO_HOME=cargo"
CFLAGS="${CFLAGS:+$CFLAGS }$native_paths" CXXFLAGS="${CXXFLAGS:+$CXXFLAGS }$native_paths" \
RUSTFLAGS="--remap-path-prefix=$PWD=argio --remap-path-prefix=$CARGO_HOME=cargo \
--remap-path-prefix=$(rustc --print sysroot)=rust" \
    cargo auditable build --release --frozen --package argio-desktop --package argio-cli
if grep -aoF -e "$PWD/crates" -e "$CARGO_HOME/" -e "$(rustc --print sysroot)/" \
    target/release/argio-desktop target/release/argio; then
    echo "O executável contém caminhos da máquina que o compilou"
    exit 1
fi

# A mesma árvore de arquivos serve aos três pacotes.
for program in argio-desktop argio; do
    install -D --strip "target/release/$program" "$tree/usr/bin/$program"
done
share=$tree/usr/share
install -D -m 644 $here/argio.desktop "$share/applications/argio.desktop"
desktop-file-validate "$share/applications/argio.desktop"
install -D -m 644 $here/argio.xml "$share/mime/packages/argio.xml"
install -D -m 644 packaging/argio.svg "$share/icons/hicolor/scalable/apps/argio.svg"
install -D -m 644 packaging/argio.png "$share/icons/hicolor/256x256/apps/argio.png"
# Fora de usr/share/doc, que instalações enxutas do Ubuntu descartam.
licences=$share/licenses/argio
install -D -m 644 LICENSES/AVISOS.md "$licences/AVISOS.md"
install -D -m 644 LICENSE "$licences/LICENSE"
install -D -m 644 fonts/impressao/Tinos/OFL.txt "$licences/OFL-Tinos.txt"
cargo about generate --frozen --fail --workspace --target "$target" \
    --config packaging/about.toml --output-file "$licences/LICENCAS-DE-TERCEIROS.txt" \
    packaging/about.hbs

# .deb
mkdir -p "$tree/DEBIAN" target/debian
printf 'Source: argio\n\nPackage: argio\nArchitecture: amd64\n' >target/debian/control
linked=$(cd target && dpkg-shlibdeps -O pacote/usr/bin/*)
sed -e "s/@VERSION@/$version/" -e "s/@LINKED@/${linked#*=}/" \
    -e "s/@SIZE@/$(du -sk "$tree/usr" | cut -f1)/" $here/control >"$tree/DEBIAN/control"
dpkg-deb --root-owner-group --build "$tree" "$out/$name-amd64.deb"
rm -r "$tree/DEBIAN"

# .rpm
rpmbuild -bb --quiet --target x86_64 --define "app_version $version" --define "tree $PWD/$tree" \
    --define "_topdir $PWD/target/rpm" --define "_rpmdir $PWD/$out" \
    --define "_rpmfilename $name-x86_64.rpm" --define "_buildhost argio" \
    --define "_binary_payload w19.zstdio" --define "use_source_date_epoch_as_buildtime 1" \
    --define "clamp_mtime_to_source_date_epoch 1" \
    --define "__os_install_post %{nil}" --define "_build_id_links none" $here/argio.spec

# AppImage: o programa que o abre, seguido da árvore compactada.
install $here/AppRun "$tree/AppRun"
cp "$share/applications/argio.desktop" packaging/argio.svg "$tree"
cp packaging/argio.png "$tree/.DirIcon"
cp $here/LICENCAS-DO-APPIMAGE.txt "$licences"
mksquashfs "$tree" target/arvore.squashfs -root-owned -noappend -comp zstd -quiet -no-progress
cat /opt/appimage-runtime target/arvore.squashfs >"$out/$name-x86_64.AppImage"
chmod 755 "$out/$name-x86_64.AppImage"

# O que entrou em cada executável, o código que a LGPL manda entregar e como conferir a entrega.
cp packaging/CONFERIR.md /opt/fontes/* "$out"
cat "$licences"/LICENCAS-*.txt >"$out/$name-linux-licencas.txt"
cargo cyclonedx --format json --spec-version 1.5 --target "$target" --override-filename sbom
cp crates/argio-desktop/sbom.json "$out/$name-linux-argio-desktop.cdx.json"
cp crates/argio-cli/sbom.json "$out/$name-linux-argio.cdx.json"

tar -c -C "$out" . >&3
