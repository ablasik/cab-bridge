# CAD scripts

They make the parts of the model that are easier to calculate than to draw, and check it. Run them in this folder with `uv run --no-project --python 3.12 --with build123d python NAME.py`. Results go
to `build/`, which is not in git. The parameter `lever_angle` of the model turns both levers; set it back to 0 before saving.

| Script           | Does                                                                                                                                                                                                |
| ---------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `solidcraft.py`  | talks to SolidCraft; writes `bodies.json`, the list of all bodies the documents are made from (plain `python3`)                                                                                     |
| `board_files.py` | the boards as files of their own in `../part-files/`, which the desk links: the board from its Gerber files, the print of `board_print.py`, the parts of `board_parts.py`. Works without the window |
| `slice.py`       | functions for `print_step.py check`: slices a mesh with Bambu Studio                                                                                                                                |
| `drawings.py`    | saved sections, saved views, exploded views and the drawing in the model, `../drawings/dragonbridge-desk.pdf`; run it after every change of the model (plain `python3`)                             |
| `publish.py`     | `../dragonbridge-desk-public.sc`: the model that may be passed on, with own simple shapes instead of the maker's encoders (plain `python3`)                                                         |
| `shots.py`       | pictures for `../review/` (plain `python3`)                                                                                                                                                         |
| `models.py`      | one 3D model for every footprint, from the data sheets. KiCad and the desk show the same shapes                                                                                                     |
| `board_parts.py` | the parts of all boards in their place in the desk, from `../pcb/src/boards.py` and `models.py`                                                                                                     |
| `board_print.py` | what is printed on the boards: black mask, copper, pads and text as pictures from the Gerber files                                                                                                  |
| `jst.py`         | JST PH headers and plugs from the maker's drawing                                                                                                                                                   |
| `pico.py`        | the Pico 2 W with headers from its data sheet, with the print of both sides, for `../part-files/pico-2-w.sc` (add `--with pillow`)                                                                  |
| `pico_file.py`   | its part file (plain `python3`)                                                                                                                                                                     |
| `cables.py NAME` | one cable as wires and sleeve or as a flat ribbon with its sockets: panel, display, knobs, lid, motor, encoder, sensor, ribbon, ribbon-right; writes `lengths.json`                                 |
| `cable_order.py` | the drawing of all cables for a maker of cables, `../drawings/cable-order.pdf`; run it after `../docs.py` (`uv run --no-project --with reportlab python cable_order.py`)                            |
| `print_step.py`  | the print files `../print/*.step`, their test slicing and `slice.json`: `raw`, `export`, `check` (first `verify`: no file older than its part), `table`                                             |
| `label.py`       | the rating label `../drawings/label.pdf` (`uv run --no-project --with reportlab python label.py`); `--ce` adds the CE mark, only after the signed declaration of conformity                         |
| `service.py`     | can every module come out without pulling at a cable: free length against needed length                                                                                                             |
| `stability.py`   | weight of the desk and the push that tips or slides it, on the meshes of `overlaps.py`                                                                                                              |
| `overlaps.py`    | every body against every other one, and both levers over their whole travel: `overlaps.py all` (plain `python3`, about 80 s)                                                                        |
| `collisions.py`  | the overlaps that are meant, used by `overlaps.py`                                                                                                                                                  |
| `fit.py`         | exact STEP checks of button plates, display holders, encoder tabs, knob travel and component internals on the private desk (build123d)                                                              |

After a change of the model, in this order: `solidcraft.py`, `overlaps.py all`, `fit.py`, `stability.py`, `service.py`, `print_step.py` (see [print/README.md](../print/README.md#making-these-files-again)), `shots.py`, `drawings.py`, `publish.py`, then `../docs.py`.
After a change of a board nothing by hand: `../pcb/src/save.sh NAME` ends with `board_update.sh NAME`, which makes the part file again (`board_print.py`, `board_parts.py`, `board_files.py`) and updates and saves the desk open in SolidCraft (`board_links.py`). Before it `models.py` for a new footprint, after it `cables.py` for a changed cable.

SolidCraft may write here when its MCP server runs with `--allow-path <this repository>/hardware`. Open the model from the repository, not from a copy.

### Encoder fit

[Bourns PEC11R, rev. 04/26](https://www.bourns.com/docs/product-datasheets/pec11r.pdf), pages 2 and 3, gives 14 mm across the free tabs and 13.2 mm across the **outside edges** of the recommended rectangular openings. With a width of 1.8 mm the centres are 11.4 mm apart. The PCB uses 1.8 × 3.6 mm routed slots at that pitch. Their rounded ends differ from the 1.8 × 2.6 mm nominal rectangles. Check the first board with the actual parts.

The private desk retains the free tabs of the supplier model so that `fit.py` can detect contact outside those two bends. The KiCad STEP uses straight tabs for the mounted part. Both use a cylindrical envelope for the 6 mm, 18-tooth shaft. The [Cliff KM15B drawing](https://www.cliffuk.co.uk/products/knobs/KM15B.pdf) gives a height of 15 mm and a rear recess of 2.4 mm. The check moves the knob through the 0.5 mm switch travel. It does not predict insertion force, tooth engagement or the effect of manufacturing tolerances.
