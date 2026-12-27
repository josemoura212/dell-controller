#!/bin/bash
# Uso: pkexec <caminho>/ferramentas/instalar.sh, depois de cargo build --release
set -euo pipefail
raiz=$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)
install -Dm755 "$raiz/target/release/dell" /usr/local/bin/dell
install -Dm755 "$raiz/target/release/dell-bandeja" /usr/local/bin/dell-bandeja
install -Dm644 "$raiz/crates/bandeja/dell-bandeja.service" /etc/systemd/user/dell-bandeja.service
install -Dm644 "$raiz/crates/servico/dell-controller.service" /etc/systemd/system/dell-controller.service
install -Dm644 "$raiz/crates/servico/dell-avisos.service" /etc/systemd/user/dell-avisos.service
for imagem in silencio auto gmode luz luz-apagada; do
    install -Dm644 "$raiz/crates/servico/assets/avisos/$imagem.svg" "/usr/local/share/dell-controller/avisos/$imagem.svg"
done
if [[ -x "$raiz/ui/target/release/dell-ui" ]]; then
    install -Dm755 "$raiz/ui/target/release/dell-ui" /usr/local/bin/dell-ui
    install -Dm644 "$raiz/ui/dell-ui.desktop" /usr/share/applications/dell-ui.desktop
    install -Dm644 "$raiz/ui/assets/dell-controller.svg" /usr/share/icons/hicolor/scalable/apps/dell-controller.svg
    gtk-update-icon-cache -qtf /usr/share/icons/hicolor || true
fi
systemctl daemon-reload
for servico in nvidia-powerd thermald awccd; do
    if systemctl cat "$servico.service" >/dev/null 2>&1; then
        systemctl disable --now "$servico.service"
    fi
done
systemctl enable dell-controller.service
systemctl restart dell-controller.service
