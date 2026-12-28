#!/bin/bash
# save.sh NAME SEED : check the staged files again before replacing any saved board.
set -eu
board=$1
job="p/job-$board-$2"
grep -Fxq "CLEAN $board 1$2" "$job/res" || { echo "$board $2 is not clean"; exit 1; }

stage=$(mktemp -d p/save.XXXXXX)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/src"
cp "$job/p/fin-$board.pc" "$stage/desk-$board.pc"
cp "$job/p/gerber-$board.zip" "$stage/desk-$board.zip"
cp "$job/p/$board.pdf" "$stage/desk-$board.pdf"
cp "$job/k/$board/desk-$board".kicad_{pcb,sch,pro} "$stage/"
cp route_*.json "$stage/src/"
cp "$job/route_${board}_1$2.json" "$stage/src/route_$board.json"
python3 populate.py "$stage/desk-$board.pc"
uv run -q --no-project --with gerbonara --with shapely python board_checks.py "$board" "$stage/desk-$board.pc" "$stage/desk-$board.zip"
src=$PWD
ln -s "$src/p" "$stage/src/p"
(cd "$stage/src" && python3 "$src/jlc.py" && python3 "$src/parts.py")

mkdir -p ../schematics ../kicad ../gerber ../assembly
mv "$stage/desk-$board.pc" ../
mv "$stage/desk-$board.zip" ../gerber/
mv "$stage/desk-$board.pdf" ../schematics/
mv "$stage/desk-$board".kicad_* ../kicad/
mv "$stage/src/route_$board.json" .
mv "$stage/assembly/desk-$board-"*.csv ../assembly/
echo "saved $board"
