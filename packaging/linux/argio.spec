# O pacote .rpm, a partir da árvore montada por package.sh. Não compila nada.
Name: argio
Version: %{app_version}
Release: 1
Summary: Editor e simulador de esquemas elétricos de comando
License: LicenseRef-ArgIO-aviso

# Abertas pelo nome durante a execução, e por isso invisíveis a quem só lê o executável.
Requires: libEGL.so.1()(64bit)
Requires: libX11-xcb.so.1()(64bit)
Requires: libX11.so.6()(64bit)
Requires: libXcursor.so.1()(64bit)
Requires: libXi.so.6()(64bit)
Requires: libfontconfig.so.1()(64bit)
Requires: libwayland-client.so.0()(64bit)
Requires: libwayland-egl.so.1()(64bit)
Requires: libxkbcommon-x11.so.0()(64bit)
Requires: libxkbcommon.so.0()(64bit)
Requires: xdg-utils
Requires: file
Recommends: libvulkan.so.1()(64bit)
Recommends: mesa-vulkan-drivers
Recommends: xdg-desktop-portal

%description
Desenha circuitos com botões, relés, contatos e lâmpadas, e mostra o que
acontece ao acionar cada botão. Inclui a janela, o programa de linha de
comando argio e um servidor MCP para assistentes de inteligência artificial.

%install
cp -a %{tree}/usr %{buildroot}/

%files
/usr/bin/argio
/usr/bin/argio-desktop
/usr/share/applications/argio.desktop
/usr/share/icons/hicolor/256x256/apps/argio.png
/usr/share/icons/hicolor/scalable/apps/argio.svg
/usr/share/licenses/argio
/usr/share/mime/packages/argio.xml
