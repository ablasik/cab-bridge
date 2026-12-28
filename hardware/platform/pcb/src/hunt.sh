#!/bin/bash
# hunt.sh BOARD SECONDS SEED... : route and check each seed in its own folder.
set -eu
b=$1; t=$2; shift 2
pids=()
for s in "$@"; do (
    d="p/job-$b-$s"
    rm -rf "$d"
    mkdir -p "$d/p" "$d/k"
    cp ./*.py ./*.sh "$d/"
    if [ -n "${KEEP:-}" ]; then cp "route_$b.json" "$d/"; fi
    cd "$d"
    if bash rt.sh "$b" "$t" "$s" >log 2>&1 &&
        grep -q "left \[\]" log && grep -q "faults 0" log &&
        { [ -n "${LOOSE:-}" ] || grep -q "groups 1 \[\]" log; } &&
        bash check.sh "$b" "1$s" "${OFF:-}" >res 2>&1; then
        echo "CLEAN $b $s $(grep -oE 'vias [0-9]+' log | head -1)"
    else
        echo "no $b $s: see $d/log and $d/res"
        exit 1
    fi
) &
    pids+=("$!")
done
# A search can use any passing seed.
result=1
for pid in "${pids[@]}"; do if wait "$pid"; then result=0; fi; done
exit "$result"
