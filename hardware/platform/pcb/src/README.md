# Board scripts

`boards.py` describes the parts, nets, plugs and cables of all five boards. The other scripts turn it into the files one folder up. Run everything in this folder; working files go to `p/` and `k/` and are
not in git.

| Script                         | Does                                                                                                                             |
| ------------------------------ | -------------------------------------------------------------------------------------------------------------------------------- |
| `boards.py`                    | the design itself; run it to list the boards and pads that are too close                                                         |
| `spacing.py`                   | room between solder joints, and no part under or inside another one                                                              |
| `hunt.sh NAME SECONDS SEED...` | routes several two-digit seeds side by side and runs every check on each. Use this one                                           |
| `rt.sh NAME SECONDS SEED`      | one seed: `route.py`, `snap.py`, `stitch.py`, `verify.py`. The result has the number SEED+100                                    |
| `check.sh NAME SEED+100 [OFF]` | `fin.py` (KiCad files, import into PCBCraft, electrical and design rules), `fab.py` (Gerber), `gread.py` (reads the Gerber back) |

A board is saved only when `hunt.sh` prints CLEAN: 0 errors in both rule checks, no missing pad, no open net and no short in the Gerber files, no copper under the antenna of the Pico 2 W.
`save.sh NAME SEED` then copies its files one folder up. `populate.py` puts the parts with their 3D models into the PCBCraft file, so "3D render" shows the finished board; run `../../cad/models.py` once before. PCBCraft 0.3.0 keeps the colour of the solder mask on the own computer, not in the file: run `black.py` after a new route. It also runs `jlc.py`, which writes the parts lists and the placement files for JLCPCB to `../assembly/`, and `copper.py`, which measures tracks and gaps in the Gerber files.

**Names of the files:** `gerber.py` gives the Gerber files the endings that JLCPCB lists (GTL, GBL, GTS, GBS, GTO, GBO, GTP, GBP, GKO, inside G2L and G3L) and writes slots as G85, its "alternate drill mode".

**Print:** letters are 1 mm high, the least JLCPCB prints readably. A part number without a clear place beside its own part is left out, `kicad.py` lists them.

**Copper up to 2 oz:** JLCPCB makes it from 0.16 mm tracks and gaps and 0.254 mm rings round plated holes. The two-layer boards keep one rule: tracks and gaps at least 0.2 mm, rings at least 0.254 mm (`LIMIT`, `RING` in `boards.py`); `fin.py` sets it as the design rule and `copper.py` measures it in the Gerber files. A board is drawn wider where it has room (`ws`, `wp`, `clr`, `via` in `boards.py`): 0.3 mm tracks and gaps, 1.0 mm (`main`) or 0.6 mm for power, vias of 1.0 mm with a 0.4 mm hole. It also has vias of 0.82 mm with a 0.3 mm hole, because some stand in the soldered pads of its chips and carry their heat away (`heat`). No copper lies within 3 mm of the middle of a screw (`head`). Pads stand at least 0.2 mm apart, the web of mask 2 oz needs: `main` therefore has windows as large as its pads (`mask`). `cuts` takes the ground pour away where it would leave a finer gap between two of its own pieces.

**USB data (D+ and D-, `main`):** the only pair of the desk. Both lines are drawn by hand side by side, 0.3 mm wide and 0.2 mm apart, through U5 and not past it, on the front over the ground of the back. Raspberry Pi asks for 90 Ω, which needs much wider lines (see [RULES.md](../RULES.md)): these are too thin for it. At 12 Mbit/s USB forgives that.

**Choosing a part:** `python3 parts.py 0805 22uF 25V` searches the parts catalogue of JLCPCB on this computer, those without the feeder fee first. Without words it goes through the order files of all boards and names every part that costs the fee, and a free one of the same value if there is one; `save.sh` does that by itself. The catalogue (0.5 GB) is fetched at the first use and renewed after a week. It leaves some parts out and its stock numbers are not exact: whether a part is in stock shows on its page.

**Order in the tracks:** USB, the input and the outputs of the converters are drawn by hand (`wire` in `boards.py`), the router joins what is left. One side belongs to the ground: `back` is the price of a step on the back, below 0 of a step on the front, `viac` that of a via, `tidy` that of a step against the direction of the layer. Corners are cut at 45 degrees. Copper areas (`zones`) join their pads without tracks.

Environment variables, as used for the saved boards:

| Board   | Seed | OFF, ground pads with a track instead of spokes | LOOSE | Prices                         |
| ------- | ---- | ----------------------------------------------- | ----- | ------------------------------ |
| `main`  | 65   |                                                 | 1     | in `boards.py`                 |
| `lever` | 63   |                                                 | 1     | in `boards.py`                 |
| `panel` | 72   |                                                 | 1     | in `boards.py`                 |
| `knobs` | 72   |                                                 | 1     | in `boards.py`                 |
| `lid`   | 72   |                                                 | 1     | `tidy` 0, `viac` 50, `back` -9 |

A pad in OFF gets no spokes to the pour, so it needs a ground track drawn in `boards.py`. The prices stand in `boards.py`; `TIDY`, `VIAC` and `BACK` in the environment replace them for a trial.

The saved `lever` is a finished route laid once more (`KEEP=1`, last seed 63). The legs of its motor chip are drawn by hand in `boards.py`: without that the router finds no way round the chip.

**Schematic:** `kicad.py` draws it from the plans at its end (`PLAN`): blocks with a title, in them chips with the order of their legs and the parts at each leg. `R1` lies in the line, `vC1` hangs from it to ground, `^R2` stands on it, `_` before a leg leaves a gap. What is joined to what comes from `boards.py` alone. A part that is missing in the plan stops the script. `save.sh` puts the drawing as PDF into `../schematics/`. PCBCraft imports at most 256 labels, symbols of supplies and ground do not count; `lever` has the most, 153.

The part numbers printed on `knobs` stand where an older rule put them. A new export moves four of them away from the holes of vias.

Ground legs next to a pad under a chip are tied to it by fixed tracks (`ties`, `tied` in `boards.py`). `power_calc.py` calculates the lamp supply.

`KEEP=1` starts from the saved `route_NAME.json`: a net keeps its tracks when they still meet all its pads and no foreign one. Use it for a small change, the rest of the board stays as it was. With `AGAIN=1` every kept net is laid anew, one by one, as long as that saves vias or length: run it two or three times on a finished route with `VIAC=150`, that halved the vias of `main`.

`lever` has four layers (`inner` in `boards.py`), both inner ones are ground without tracks. Order it with 1 oz copper.

`LOOSE=1` accepts ground groups that only the copper pour joins; the rule check and the read-back still prove that they are joined.
