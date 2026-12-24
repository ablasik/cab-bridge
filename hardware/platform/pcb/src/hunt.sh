# hunt.sh BOARD SECONDS SEED... : routes and checks several seeds side by side, each in its own folder p/job-BOARD-SEED; BRIDGE, OFF and KEEP are passed on
b=$1; t=$2; shift 2; here=$PWD
for s in "$@"; do ( d=p/job-$b-$s; rm -rf $d; mkdir -p $d/p $d/k; cp *.py *.sh $d/; [ -n "$KEEP" ] && cp route_$b.json $d/; cd $d; bash rt.sh $b $t $s > log 2>&1
  if grep -q "left \[\]" log && grep -q "faults 0" log && { [ -n "$LOOSE" ] || grep -q "groups 1 \[\]" log; }; then bash check.sh $b 1$s "$OFF" > res 2>&1; else echo "not routed" > res; fi
  grep -q "DRC: 0 errors" res && grep -q "open {}" res && grep -q "shorts \[\]" res && echo "CLEAN $b $s $(grep -oE 'vias [0-9]+' log | head -1)" || echo "no $b $s: $(grep -m1 -E 'error:|not routed' res | cut -c1-110)" ) & done; wait
