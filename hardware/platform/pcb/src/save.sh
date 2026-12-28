#!/bin/bash
# save.sh NAME. Checks the board saved in ../kicad and makes its production files. Works on a private copy, so KiCad may stay open, and replaces nothing until all checks pass.
set -eu
board=$1
case "$board" in main|lever|panel|knobs|lid) ;; *) echo "Unknown board: $board" >&2; exit 1 ;; esac
if [ -e "../kicad/~desk-$board.kicad_pcb.lck" ]; then echo "KiCad has $board open: only what is saved there counts"; fi
mkdir -p p
stage=$(mktemp -d p/save.XXXXXX)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/src"
cp -R ../kicad "$stage/kicad"
src=$PWD
uv run -q --no-project --with gerbonara --with shapely python fab.py "$board" "$stage/kicad" "$stage/files"
ln -s "$src/p" "$stage/src/p"
(cd "$stage/src" && python3 "$src/jlc.py" "$board" --project-dir ../kicad --output ../assembly && python3 "$src/parts.py")

mkdir -p ../schematics ../gerber ../assembly
mv "$stage/files/gerber-$board.zip" "../gerber/desk-$board.zip"
mv "$stage/files/$board.pdf" "../schematics/desk-$board.pdf"
mv "$stage/files/$board-"*.png p/
mv "$stage/assembly/desk-$board-"*.csv ../assembly/
echo "saved $board"
# The same board in 3D. It can fail alone, for example while SolidCraft is closed: the production files are good then.
../../cad/board_update.sh "$board" || echo "3D model of $board not updated: run cad/board_update.sh $board"
