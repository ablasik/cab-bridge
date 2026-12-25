# CAD scripts

They make the parts of the model that are easier to calculate than to draw, and check it. Run them in this folder with `uv run --no-project --python 3.12 --with build123d python NAME.py`. Results go
to `build/`, which is not in git. The parameter `lever_angle` of the model turns both levers; set it back to 0 before saving.

| Script            | Does                                                                                                                                                                                                           |
| ----------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `solidcraft.py`   | talks to SolidCraft; writes `bodies.json`, the list of all bodies the documents are made from (plain `python3`)                                                                                                |
| `board_files.py`  | the boards as files of their own in `../part-files/`, which the desk links: the board from its Gerber files, the print of `board_print.py`, the parts of `board_parts.py`. Works in tabs of the open window    |
| `slice.py`        | functions for `print_step.py check`: slices a mesh with Bambu Studio                                                                                                                                           |
| `drawings.py`     | saved sections, saved views, exploded views and the drawing in the model, `../drawings/dragonbridge-desk.pdf`; run it after every change of the model (plain `python3`)                                        |
| `publish.py`      | `../dragonbridge-desk-public.sc`: the model that may be passed on, with own simple shapes instead of the makers' Pico and encoders (plain `python3`)                                                           |
| `shots.py`        | pictures for `../review/`, three sections through the left lever included (plain `python3`)                                                                                                                    |
| `models.py`       | one 3D model for every footprint, from the data sheets. PCBCraft and the desk show the same shapes                                                                                                             |
| `board_parts.py`  | the parts of all boards in their place in the desk, from `../pcb/src/boards.py` and `models.py`                                                                                                                |
| `board_print.py`  | what is printed on the boards: black mask, copper, pads and text as pictures from the Gerber files                                                                                                             |
| `jst.py`          | JST PH headers and plugs from the maker's drawing                                                                                                                                                              |
| `cables.py NAME`  | one cable as wires and sleeve: display, knobs, lid, sensor, power, usb, ribbon, ribbon-right, tail-left, tail-right, motor, motor-sensor, lever-sensor, lever-20v-left, lever-20v-right; writes `lengths.json` |
| `haptic_drive.py` | belt, pulley and motor of the haptic levers from the makers' drawings; checks that the belt of 252 mm fits the distance of the shafts                                                                          |
| `print_step.py`   | the print files `../print/*.step`, their test slicing and `slice.json`: `raw`, `export`, `check` (first `verify`: no file older than its part), `table`                                                        |
| `service.py`      | can every module come out without pulling at a cable: free length against needed length                                                                                                                        |
| `stability.py`    | weight of the desk and the push that tips or slides it, on the meshes of `overlaps.py`                                                                                                                         |
| `overlaps.py`     | every body against every other one, and both levers over their whole travel: `overlaps.py all` (plain `python3`, about 80 s)                                                                                   |
| `collisions.py`   | the overlaps that are meant, used by `overlaps.py`                                                                                                                                                             |

After a change of the model, in this order: `solidcraft.py`, `overlaps.py all`, `stability.py`, `service.py`, `print_step.py` (see [print/README.md](../print/README.md#making-these-files-again)), `shots.py`, `drawings.py`, `publish.py`, then `../docs.py`.
After a change of a board: `models.py` for a new footprint, `board_print.py`, `board_parts.py`, `board_files.py`, "Update links" in the desk, and `cables.py` for a changed cable. The sensor board is drawn in the desk itself: only its two print pictures are replaced there. The print of the button boards does not come with the link in SolidCraft 0.70.0, so the same pictures lie in the desk as well.

SolidCraft may write here when its MCP server runs with `--allow-path <this repository>/hardware`. Open the model from the repository, not from a copy.
