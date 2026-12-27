#!/bin/bash
# Uso: pkexec <caminho>/ferramentas/desfazer.sh. Volta aos serviços de antes.
set -euo pipefail
systemctl disable --now dell-controller.service
rm -f /etc/systemd/system/dell-controller.service /etc/systemd/user/dell-avisos.service /etc/systemd/user/dell-bandeja.service /usr/local/bin/dell /usr/local/bin/dell-bandeja /usr/local/bin/dell-ui /usr/share/applications/dell-ui.desktop /usr/share/icons/hicolor/scalable/apps/dell-controller.svg
rm -rf /usr/local/share/dell-controller
systemctl daemon-reload
for servico in nvidia-powerd thermald awccd; do
    if systemctl cat "$servico.service" >/dev/null 2>&1; then
        systemctl enable --now "$servico.service"
    fi
done
