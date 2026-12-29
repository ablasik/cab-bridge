#!/bin/bash
# board_update.sh NAME...  The 3D model of a board after its production files changed: its part file is made again and the desk that is open in SolidCraft shows it. `cargo tool board save` runs this at its end.
set -eu
cd "$(dirname "$0")"
mkdir -p build
mkdir build/board-update.lock 2>/dev/null || { echo "3D: another update is running (cad/build/board-update.lock)" >&2; exit 1; }
trap 'rmdir build/board-update.lock' EXIT
files=()
for board in "$@"; do
  case "$board" in main|lever|panel) file=$board-board ;; knobs) file=knob-board ;; lid) file=button-board ;; *) echo "Unknown board: $board" >&2; exit 1 ;; esac
  uv run -q --no-project --python 3.12 --with gerbonara --with pillow --with numpy python board_print.py "$board" & print=$!
  uv run -q --no-project --python 3.12 --with build123d python board_parts.py "$file" & parts=$!
  wait $print; wait $parts
  uv run -q --no-project --python 3.12 --with build123d python board_files.py "$file"
  files+=("$file")
done
python3 -B board_links.py "${files[@]}"
