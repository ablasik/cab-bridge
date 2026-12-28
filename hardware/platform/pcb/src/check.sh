#!/bin/bash
# check.sh BOARD SEED+100 [OFF] in an isolated routing job
set -eu
board=$1
rm -f "p/$board-top.png" "p/$board-bottom.png" "p/gerber-$board.zip"
OFF=${3:-} python3 fin.py "$board" "$2"
python3 fab.py "$board"
uv run -q --no-project --with gerbonara --with shapely python board_checks.py "$board" "p/fin-$board.pc" "p/gerber-$board.zip"
for view in top bottom; do
    /Applications/PCBCraft.app/Contents/MacOS/pcbcraft-cli snapshot "p/fin-$board.pc" "$view" "p/$board-$view.png" --size 1100x820
done
echo "CLEAN $board $2"
