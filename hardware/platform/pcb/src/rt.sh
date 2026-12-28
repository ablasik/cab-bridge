# rt.sh BOARD SECONDS SEED : route, exact ends, ground islands, tracks to the ground that is still apart, independent check
uv run -q --no-project --python 3.12 --with numba --with numpy python route.py $1 $2 $3 2>&1 | tail -3 | tr '\n' ' ' | cut -c1-2600
python3 snap.py $1 $3; uv run -q --no-project --with shapely python stitch.py $1 $((1$3)) | cut -c1-200; uv run -q --no-project --with shapely --with numpy python join.py $1 $((1$3)); uv run -q --no-project --with shapely python verify.py $1 $((1$3)) | head -1
