# check.sh BOARD SEED+100 [OFF] : KiCad export, PCBCraft import, electrical and design rules, Gerbers, independent read-back, pictures in p/
setopt nonomatch 2>/dev/null; rm -f p/$1-top.png p/$1-bottom.png p/gerber-$1.zip
OFF=$3 python3 fin.py $1 $2 2>&1 | grep -E "no clear|no place|no room|without a|^ERC|^DRC|rror" | grep -v '"error": *null' | cut -c1-230 | head -24; python3 fab.py $1 >/dev/null 2>&1
[ -f p/gerber-$1.zip ] && uv run -q --no-project --with gerbonara --with shapely python -W ignore gread.py $1 2>&1 | tail -2 | cut -c1-300
for v in top bottom; do /Applications/PCBCraft.app/Contents/MacOS/pcbcraft-cli snapshot p/fin-$1.pc $v p/$1-$v.png --size 1100x820 >/dev/null 2>&1; done; true
