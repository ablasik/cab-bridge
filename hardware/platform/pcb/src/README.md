# Board scripts

The boards are designed in KiCad: the projects in [../kicad](../kicad/README.md) are the source. The scripts here read them, check them and write the production files one folder up. None of them changes a project. Working files go to `p/` and are not in git.

| Script            | Does                                                                                                                            |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| `save.sh NAME`    | checks the saved board and writes its Gerber files, schematic PDF and assembly files. Replaces nothing until every check passes |
| `boards.py`       | reads the KiCad projects for all other scripts, the documents and the desk model. Also holds the cables                         |
| `spacing.py`      | room between solder joints, and no part under or inside another one. Read its list after a change of the placement              |
| `retro.py`        | draws the [schematics in the old style](../retro/README.md) again, and refuses one whose connections differ from its source     |
| `power_calc.py`   | calculates the supplies                                                                                                         |
| `parts.py`        | the parts catalogue of JLCPCB                                                                                                   |
| `board_checks.py` | ERC, DRC, schematic parity and the read-back of a finished Gerber archive                                                       |

## Change a board

1. Change the schematic in KiCad 11 and bring the change to the board with "Update PCB from Schematic". Place, route and save.
2. `python3 spacing.py`. A new footprint with a body larger than its pads needs a line in `BODY` there.
3. `bash save.sh NAME`. KiCad may stay open, only what is saved counts.
4. `python3 ../../docs.py` fills the tables of the documents.

A new assembled part needs a matching entry in `../kicad/JLCPCB.kicad_sym` and a verified orientation in `ZERO` of `jlc.py` for polar or asymmetric parts, its mounting direction in `WAY` of `docs.py`, and a 3D model from `../../cad/models.py`, whose name is the name of the footprint for the scripts. The scripts take parts at right angles only.

## Tools

Install KiCad 11, Python 3.12 or later and uv. The scripts use `kicad-cli` on PATH or the standard macOS app path. Set `KICAD_CLI` to select another executable. Run these commands from `hardware/platform/pcb/src`:

```bash
python3 test_board_checks.py
python3 test_jlc.py
python3 jlc.py --check
uv run --no-project --with gerbonara --with shapely python board_checks.py main ../kicad/desk-main.kicad_pro ../gerber/desk-main.zip
bash save.sh main
```

`fab.py` fills the zones in a private copy, exports from it and renders both sides in `p/`. `jlc.py` runs the [JLCPCB BOM and CPL export](../assembly/README.md) from the same KiCad copy. `gread.py` checks missing pads and holes, open nets, shorts and copper inside keepouts. `copper.py` checks widths and clearances. `gerber.py` packs KiCad layers as GTL, GBL, GTS, GBS, GTO, GBO, GTP, GBP, GKO and, for lever, G2L and G3L. KiCad exports separate plated and non-plated Excellon drills and G85 slots.

## Rules of the boards

They stand in the project of each board (Board Setup) and in [RULES.md](../RULES.md).

**Print:** letters are 1 mm high, the least JLCPCB prints readably. A part number without a clear place beside its own part is left out.

**Copper up to 2 oz:** JLCPCB makes it from 0.16 mm tracks and gaps and 0.254 mm rings round plated holes. The two-layer boards keep one rule: tracks and gaps at least 0.2 mm, rings at least 0.254 mm. KiCad checks it as the design rule, and `copper.py` measures it in the Gerber files. No copper lies within 3 mm of the middle of a screw: the areas named SCREW keep it free. `main` has vias of 0.82 mm with a 0.3 mm hole, because some stand in the soldered pads of its chips and carry their heat away. Pads stand at least 0.2 mm apart, the web of mask 2 oz needs: `main` therefore has windows as large as its pads. The areas named CUT take the ground pour away where it would leave a finer gap between two of its own pieces.

**USB data (D+ and D-, `main`):** the only pair of the desk. Both lines run side by side, 0.3 mm wide and 0.2 mm apart, through U5 and not past it, on the front over the ground of the back. Raspberry Pi asks for 90 Ω, which needs much wider lines (see [RULES.md](../RULES.md)): these are too thin for it. At 12 Mbit/s USB forgives that.

**`lever`** has four layers, both inner ones are ground without tracks. Order it with 1 oz copper.

**Choosing a part:** `python3 parts.py 0805 22uF 25V` searches the parts catalogue of JLCPCB on this computer, those without the feeder fee first. Without words it goes through the order files of all boards and names every part that costs the fee, and a free one of the same value if there is one; `save.sh` does that by itself. The catalogue (0.5 GB) is fetched at the first use and renewed after a week. It leaves some parts out and its stock numbers are not exact: whether a part is in stock shows on its page.
