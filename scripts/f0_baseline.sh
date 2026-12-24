#!/usr/bin/env bash
# F0 baseline: coleta somente leitura do ambiente e do Spectacle C++ instalado.
# Uso: scripts/f0_baseline.sh
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/fixtures/help"
DBUS_OUT="$ROOT/fixtures/dbus"
BASE="$ROOT/fixtures/baseline"
mkdir -p "$OUT" "$DBUS_OUT" "$BASE"

{
  echo "date_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "uname=$(uname -srmo)"
  echo "xdg_session_type=${XDG_SESSION_TYPE:-}"
  echo "xdg_current_desktop=${XDG_CURRENT_DESKTOP:-}"
  echo "wayland_display=${WAYLAND_DISPLAY:-}"
  echo "display=${DISPLAY:-}"
  echo "--- rust ---"
  rustc --version 2>&1 || true
  cargo --version 2>&1 || true
  echo "--- qt/kf6/kwin/tesseract ---"
  qmake6 -query QT_VERSION 2>&1 || true
  kwin_wayland --version 2>&1 | head -1 || true
  tesseract --version 2>&1 | head -2 || true
  echo "--- pacman ---"
  pacman -Q spectacle kquickimageeditor kwin qt6-declarative kconfig kirigami kpipewire tesseract 2>&1 || true
  echo "--- tools ---"
  for c in qdbus6 busctl gst-launch-1.0 pw-cli ffmpeg ffprobe qml6 cmake ninja; do
    printf '%s=' "$c"; command -v "$c" || echo missing
  done
} > "$BASE/environment.txt"

# Binário C++ instalado (6.8.4 neste ambiente)
spectacle --version > "$OUT/spectacle-installed-version.txt" 2>&1 || true
spectacle --help > "$OUT/spectacle-installed-help.txt" 2>&1 || true

# D-Bus: KWin ScreenShot2 (presente no KWin 6.8.4) e tentativa ScreenShot3
qdbus6 org.kde.KWin /org/kde/KWin/ScreenShot2 org.freedesktop.DBus.Introspectable.Introspect \
  > "$DBUS_OUT/kwin-screenshot2-introspect.xml" 2> "$DBUS_OUT/kwin-screenshot2-introspect.err" || true
if qdbus6 org.kde.KWin /org/kde/KWin/ScreenShot3 org.freedesktop.DBus.Introspectable.Introspect \
  > "$DBUS_OUT/kwin-screenshot3-introspect.xml" 2> "$DBUS_OUT/kwin-screenshot3-introspect.err"; then
  echo "screenshot3=available" > "$DBUS_OUT/kwin-screenshot3-status.txt"
else
  echo "screenshot3=unavailable" > "$DBUS_OUT/kwin-screenshot3-status.txt"
fi

# Atalhos globais registrados pelo Spectacle instalado
qdbus6 org.kde.kglobalaccel /component/org_kde_spectacle_desktop \
  org.kde.kglobalaccel.Component.shortcutNames > "$DBUS_OUT/kglobalaccel-shortcut-names.txt" 2>&1 || true

# Serviços/objetos do Spectacle instalado (pode não estar em execução)
{
  echo "--- service org.kde.Spectacle ---"
  qdbus6 org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus.NameHasOwner org.kde.Spectacle 2>&1 || true
  echo "--- object / (Spectacle) ---"
  qdbus6 org.kde.Spectacle / org.freedesktop.DBus.Introspectable.Introspect 2>&1 || true
} > "$DBUS_OUT/spectacle-service-probe.txt" 2>&1 || true

# Configuração do usuário: apenas hash/nome, sem copiar conteúdo pessoal
if [ -f "${XDG_CONFIG_HOME:-$HOME/.config}/spectaclerc" ]; then
  sha256sum "${XDG_CONFIG_HOME:-$HOME/.config}/spectaclerc" > "$BASE/user-spectaclerc.sha256"
  grep -E '^\[|^[A-Za-z].*=' "${XDG_CONFIG_HOME:-$HOME/.config}/spectaclerc" | sed -E 's/=.*/=<redacted>/' > "$BASE/user-spectaclerc-keys.txt"
fi

echo "Baseline salvo em $OUT, $DBUS_OUT e $BASE"
