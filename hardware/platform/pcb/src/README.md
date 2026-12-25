# Board scripts

`boards.py` describes the parts, nets, plugs and cables of all eight boards. The other scripts turn it into the files one folder up. Run everything in this folder; working files go to `p/` and `k/` and are
not in git.

| Script                         | Does                                                                                                                             |
| ------------------------------ | -------------------------------------------------------------------------------------------------------------------------------- |
| `boards.py`                    | the design itself; run it to list the boards and pads that are too close                                                         |
| `spacing.py`                   | room between solder joints, and no part under or inside another one                                                              |
| `hunt.sh NAME SECONDS SEED...` | routes several two-digit seeds side by side and runs every check on each. Use this one                                           |
| `rt.sh NAME SECONDS SEED`      | one seed: `route.py`, `snap.py`, `stitch.py`, `verify.py`. The result has the number SEED+100                                    |
| `check.sh NAME SEED+100 [OFF]` | `fin.py` (KiCad files, import into PCBCraft, electrical and design rules), `fab.py` (Gerber), `gread.py` (reads the Gerber back) |

A board is saved only when `hunt.sh` prints CLEAN: 0 errors in both rule checks, no missing pad, no open net and no short in the Gerber files, no copper under the antenna of the Pico 2 W.
`save.sh NAME SEED` then copies its files one folder up. `populate.py` puts the parts with their 3D models into the PCBCraft file, so "3D render" shows the finished board; run `../../cad/models.py` and `haptic_models.py` once before. PCBCraft 0.3.0 keeps the colour of the solder mask on the own computer, not in the file: run `black.py` after a new route. It also runs `jlc.py`, which writes the parts lists and the placement files for JLCPCB to `../assembly/`, and `copper.py`, which measures tracks and gaps in the Gerber files.

**Names of the files:** `gerber.py` gives the Gerber files the endings that JLCPCB lists (GTL, GBL, GTS, GBS, GTO, GBO, GTP, GBP, GKO, inside G2L and G3L) and writes slots as G85, its "alternate drill mode".

**Print:** letters are 1 mm high, the least JLCPCB prints readably. A part number without a clear place beside its own part is left out, `kicad.py` lists them.

**Copper up to 2 oz:** JLCPCB makes it from 0.16 mm tracks and gaps and 0.254 mm rings round plated holes. The six boards of the plain desk keep one rule: tracks and gaps at least 0.2 mm, rings at least 0.254 mm (`LIMIT`, `RING` in `boards.py`); `fin.py` sets it as the design rule and `copper.py` measures it in the Gerber files. A board is drawn wider where it has room (`ws`, `wp`, `clr`, `via` in `boards.py`): 0.3 mm tracks and gaps, 0.6 mm for power, vias of 1.0 mm with a 0.4 mm hole. No copper lies within 3 mm of the middle of a screw (`head`). Pads stand at least 0.2 mm apart, the web of mask 2 oz needs: `power` therefore has windows as large as its pads (`mask`). `cuts` takes the ground pour away where it would leave a finer gap between two of its own pieces.

**Haptic boards, 1 oz only:** `haptic` has four layers (`inner`): both inner ones are ground without tracks, because on two layers the tracks cut the ground under the processor into islands. `gread.py` and `copper.py` read them, `verify.py` and `spacing.py` know only the two outer layers. `haptic-sensor` has two. The legs of the processor on `haptic` stand 0.4 mm apart, so `haptic` and `haptic-sensor` have limits of their own (`limit`, `ring`, `drill`, `pour`, `mask`): tracks and gaps from 0.15 mm, vias of 0.6 mm with a 0.3 mm hole, solder mask windows as large as the pads. JLCPCB makes 0.10 mm tracks and gaps and 0.13 mm between two pads under black mask in 1 oz ([capabilities](https://jlcpcb.com/capabilities/pcb-capabilities)). Never order them in the same panel or with the same copper as the others.

**Order in the tracks:** small boards are drawn by hand (`wire` in `boards.py`), the router joins only what is left. On the others it lays long tracks left-right on the front and up-down on the back, on common lines, and cuts the corners at 45 degrees (`tidy`, `viac`, `back`). Copper areas (`zones`) join their pads without tracks.

Environment variables, as used for the saved boards:

| Board           | Seed         | OFF, ground pads with a track instead of spokes | LOOSE | Prices                |
| --------------- | ------------ | ----------------------------------------------- | ----- | --------------------- |
| `main`          | 65           | `SW8.2,SW4.2`                                   | 1     | `viac` 100            |
| `node`          | 63           | `J1.2,J2.2`                                     |       | `viac` 100            |
| `power`         | 71           |                                                 | 1     | `tidy` 0, `back` 1.5  |
| `lid`           | 61           |                                                 |       | all tracks by hand    |
| `knobs`         | 61           |                                                 |       | all tracks by hand    |
| `sensor`        | 61           |                                                 |       | all tracks by hand    |
| `haptic`        | 71, `KEEP=1` |                                                 | 1     | `tidy` 0.5, `viac` 60 |
| `haptic-sensor` | 61           |                                                 | 1     | all tracks by hand    |

A pad in OFF gets no spokes to the pour, so it needs a ground track drawn in `boards.py`. The prices stand in `boards.py`; `TIDY`, `VIAC` and `BACK` in the environment replace them for a trial.

PCBCraft imports at most 256 labels of a schematic, so neighbours with the same net share one.

Ground legs next to a pad under a chip are tied to it by fixed tracks (`ties`, `tied` in `boards.py`). `power_calc.py` calculates the lamp supply, `haptic_calc.py` the haptic boards.

`KEEP=1` starts from the saved `route_NAME.json`: a net keeps its tracks when they still meet all its pads and no foreign one. Use it for a small change, the rest of the board stays as it was.

`LOOSE=1` accepts ground groups that only the copper pour joins; the rule check and the read-back still prove that they are joined.
