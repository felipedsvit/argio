#!/bin/sh
# Instala um pacote e faz o exercício de referência do PRD com ele, dentro de um contêiner limpo.
set -eux
kind=$1
cd /tmp

# Primeiro só o pacote: as dependências dele precisam bastar para o programa abrir.
export DEBIAN_FRONTEND=noninteractive
case $kind in
deb | wayland) apt-get update -q && apt-get install -qy /entrega/argio-*-amd64.deb ;;
rpm) dnf install -qy /entrega/argio-*-x86_64.rpm ;;
AppImage)
    cp /entrega/argio-*-x86_64.AppImage ArgIO.AppImage
    # Sem FUSE no contêiner, o AppImage se extrai sozinho.
    export APPIMAGE_EXTRACT_AND_RUN=1
    # O mínimo de um sistema com janelas, que o AppImage supõe existir. Sem Vulkan, que os outros
    # pacotes recomendam, a janela usa OpenGL.
    if command -v apt-get; then
        apt-get update -q
        apt-get install -qy libegl1 libfontconfig1 libwayland-client0 libwayland-egl1 libx11-xcb1 \
            libxcursor1 libxi6 libxkbcommon-x11-0
    else
        dnf install -qy fontconfig libX11-xcb libXcursor libXi libglvnd-egl libwayland-client \
            libwayland-egl libxkbcommon-x11
    fi
    if ldconfig -p | grep libvulkan; then exit 1; fi
    printf '#!/bin/sh\nexec /tmp/ArgIO.AppImage "$@"\n' >/usr/local/bin/argio-desktop
    chmod 755 /usr/local/bin/argio-desktop
    ln -s /tmp/ArgIO.AppImage /usr/local/bin/argio
    ;;
esac

# Depois o que só o teste usa.
if command -v apt-get; then
    apt-get install -qy --no-install-recommends desktop-file-utils imagemagick \
        libglib2.0-bin shared-mime-info x11-utils xauth xdotool xvfb
    # Um compositor Wayland, dentro da tela virtual, que repassa a ele o teclado.
    if [ "$kind" = wayland ]; then
        apt-get install -qy --no-install-recommends weston libgl1-mesa-dri libegl-mesa0 \
            xkb-data
    fi
else
    dnf install -qy ImageMagick desktop-file-utils glib2 shared-mime-info xdotool xprop \
        xorg-x11-server-Xvfb
fi

# O exercício de referência do PRD, desenhado e simulado pela linha de comando.
argio --version
argio edit --create --ops - exercicio.aio <<'JSON'
[
  { "op": "insert", "type": "source.dc2", "label": "G1" },
  { "op": "insert", "type": "button.momentary.no", "label": "S1" },
  { "op": "insert", "type": "coil.relay", "label": "K1" },
  { "op": "insert", "type": "contact.aux.no", "label": "K1.1", "coil": "K1" },
  { "op": "insert", "type": "lamp.pilot", "label": "H1" },
  { "op": "connect", "from": "G1.+", "to": "S1.1" },
  { "op": "connect", "from": "S1.2", "to": "K1.A1" },
  { "op": "connect", "from": "K1.A2", "to": "G1.-" },
  { "op": "connect", "from": "G1.+", "to": "K1.1.1" },
  { "op": "connect", "from": "K1.1.2", "to": "H1.X1" },
  { "op": "connect", "from": "H1.X2", "to": "G1.-" }
]
JSON
argio simulate exercicio.aio S1 - | tee simulado.txt
grep -c 'lit *H1$' simulado.txt | grep -qx 1

# O mesmo projeto na janela: aberto pela linha de comando e simulado pelo teclado.
export DISPLAY=:9 LC_ALL=C.UTF-8 LANGUAGE=pt_BR LANG=pt_BR.UTF-8 XDG_RUNTIME_DIR=/tmp/execucao
mkdir -m 700 "$XDG_RUNTIME_DIR"
Xvfb "$DISPLAY" -screen 0 1100x720x24 &
for _ in $(seq 50); do xprop -root >/dev/null 2>&1 && break; sleep 0.2; done

shot() { sleep 2; import -window root "/capturas/$1.png"; }
same() { compare -metric AE "/capturas/$1.png" "/capturas/$2.png" null:; }
if [ "$kind" = wayland ]; then
    weston --backend=x11 --shell=kiosk --width=1100 --height=720 --socket=wayland-teste \
        --no-config >/capturas/weston.log 2>&1 &
    for _ in $(seq 50); do [ -S "$XDG_RUNTIME_DIR/wayland-teste" ] && break; sleep 0.2; done
    xdotool mousemove 550 360
fi

start() {
    if [ "$kind" = wayland ]; then
        # Sem DISPLAY, a janela só tem o Wayland para usar.
        env -u DISPLAY WAYLAND_DISPLAY=wayland-teste WAYLAND_DEBUG=client \
            argio-desktop exercicio.aio 2>/tmp/wayland.txt &
        sleep 8
        grep -q 'wl_surface.*commit' /tmp/wayland.txt
        return
    fi
    argio-desktop exercicio.aio &
    window=$(timeout 60 xdotool search --sync --onlyvisible --class argio | head -n 1)
    xdotool windowfocus --sync "$window"
    sleep 3
}

for round in 1 2; do
    start
    if [ "$kind" != wayland ]; then xprop -id "$window" WM_CLASS | grep -q '"argio"'; fi
    shot "$round-aberto"
    xdotool key F5
    # O último componente, em ordem de rótulo, é o botão S1.
    xdotool key shift+Tab
    shot "$round-repouso"
    xdotool keydown space
    shot "$round-pressionado"
    xdotool keyup space
    shot "$round-solto"
    if same "$round-repouso" "$round-pressionado"; then echo "S1 não mudou nada"; exit 1; fi
    same "$round-repouso" "$round-solto"
    xdotool key shift+F5
    xdotool key ctrl+q
    wait "$!"
done
# Reabrir repete os mesmos resultados.
same 1-pressionado 2-pressionado

# A janela segue o idioma do sistema, nos outros dois também.
for language in es_ES en_US; do
    export LANGUAGE=$language LANG=$language.UTF-8
    start
    shot "idioma-$language"
    if same 1-aberto "idioma-$language"; then echo "A janela não mudou de idioma"; exit 1; fi
    xdotool key ctrl+q
    wait "$!"
done

cp "$HOME/.local/share/argio/registro.log" /capturas/registro.log
grep -q first_frame_ms /capturas/registro.log
if grep -E 'panic|ERROR|WARN' /capturas/registro.log; then exit 1; fi

if [ "$kind" != AppImage ]; then
    # O gerenciador de arquivos reconhece o projeto e o abre com o ArgIO.
    gio info -a standard::content-type exercicio.aio | grep -q 'type: application/x-argio$'
    gio mime application/x-argio | head -n 1 | grep -q 'argio\.desktop$'
    test -s /usr/share/licenses/argio/AVISOS.md
    test -s /usr/share/licenses/argio/LICENCAS-DE-TERCEIROS.txt
    # Remover não deixa nada do pacote nem apaga o que é da pessoa.
    if command -v apt-get; then apt-get remove -qy argio; else dnf remove -qy argio >/dev/null; fi
    [ -z "$(find /usr -iname '*argio*')" ]
    test -s exercicio.aio
fi
chown -R "$OWNER" /capturas
echo "ok"
