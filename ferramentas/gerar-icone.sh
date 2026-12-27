#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../crates/bandeja/assets"
rsvg-convert -w 64 -h 64 bandeja.svg -o bandeja-64.png
# A bandeja pede ARGB em ordem de rede.
python3 - <<'PY'
import subprocess
rgba = subprocess.run(["magick", "bandeja-64.png", "-depth", "8", "RGBA:-"], check=True, capture_output=True).stdout
open("bandeja-64.argb", "wb").write(b"".join(rgba[i+3:i+4] + rgba[i:i+3] for i in range(0, len(rgba), 4)))
PY
