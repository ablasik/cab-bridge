# DragonBridge control desk

A modular, 3D-printable control desk for SimRail: lever modules left and right, a control module with display, buttons and electronics in the middle.

![The desk](review/desk-front.png)

> [!WARNING]
> **Nobody has built this desk yet.** It is checked on the computer only, see [Not tested yet](#not-tested-yet). Print the test pieces and one lever before you order boards and parts for the whole desk.

Drawings: [drawings/dragonbridge-desk.pdf](drawings/dragonbridge-desk.pdf).

## Build order

1. **Print the test pieces**, buy the few parts to try them with, and try the feet on your table: [print/README.md](print/README.md#print-the-test-pieces-first).
2. **Build one lever mechanism as a trial**, before you order boards: print `frame`, `rotor`, `stem-h60`, the spacers, the friction pad and one grip, buy the parts of one lever ([BOM.md](BOM.md)) and follow steps 1 to 8 and 10 of [ASSEMBLY.md](ASSEMBLY.md#lever-mechanism-twice). It needs no board. Check that the belt goes over the pulley and can be tightened, that the lever turns freely with the friction set, and, with the grip about 17 cm above the table, that your hand and wrist are comfortable.
3. **Print** the other parts: [ASSEMBLY.md](ASSEMBLY.md#printing).
4. **Buy** the other parts and **order the boards**: [BOM.md](BOM.md).
5. **Solder** the DIP switches (buttons and encoders come later, in their panels; JLCPCB fits all the rest) and **make the cables**: [WIRING.md](WIRING.md#where-every-part-goes), [CABLES.md](CABLES.md). Load the [firmware](../../src-firmware/README.md) into the Pico.
6. **First power-up** on the bench, along with the assembly: [WIRING.md](WIRING.md#first-power-up).
7. **Assemble**: [ASSEMBLY.md](ASSEMBLY.md#order-of-the-whole-desk).
8. **First use**: [ASSEMBLY.md](ASSEMBLY.md#first-use).

Why the desk is built this way: [DESIGN.md](DESIGN.md). Which lever copies which vehicle: [LEVERS.md](LEVERS.md).

## Not tested yet

- Fits and feel of the levers, and whether the desk slides on a real table.
- The supply on `main` with a real charger, the currents and the heat of the lamps. Follow the order of the [first power-up](WIRING.md#first-power-up).
- The motor levers: calculated and simulated only. The firmware for them and for these boards is written, it has not run on a real board.
- The picture of the display at 15 MHz, the most its controller allows, over 24 cm of ribbon and the buffer on the knob board.
- USB through the spring contacts under the Pico.
- Colours and direction of the display, range of the Wi-Fi in the closed housing.
- Whether a hand reaches everything during assembly.

Limits of this version:

- The build guide describes the desk with three modules: drive lever, control, brake lever.
- A third or fourth lever module has no plate for its rear window yet.
- Levers that are not drawn yet: train brake of the Dragon, local brake, cruise control of the Dragon, EN57.

Did you build a part of it? Please tell how it went in an [issue](https://github.com/ablasik/dragon-bridge/issues).

## Files

| Path                               | Content                                                                                                                                   |
| ---------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| `dragonbridge-desk-public.sc`      | the whole desk, opens in SolidCraft                                                                                                       |
| `part-files/`, `module-housing.sc` | every part in its own file. The desk only links them                                                                                      |
| `print/`                           | print files and test pieces                                                                                                               |
| `pcb/`                             | boards for PCBCraft (`*.pc`) and KiCad, schematics as PDF (`schematics/`), Gerber files, files for JLCPCB (`assembly/`), scripts (`src/`) |
| `datasheets/`                      | which data sheets the desk is built from and where they come from                                                                         |
| `parts/`                           | STEP models of bought parts and where they come from                                                                                      |
| `parts.json`                       | how each part is printed; order number, shop and price of the bought parts                                                                |
| `cad/`                             | scripts that check the model and write the print files, drawings and pictures: [cad/README.md](cad/README.md)                             |
| `docs.py`                          | fills the tables in the documents from the boards and the model                                                                           |

## Change something

1. **A part:** change it in its own file in `part-files/` (housings: `module-housing.sc`), then "Update links" in the desk.
2. **A board:** change `pcb/src/boards.py`, see [pcb/src/README.md](pcb/src/README.md).
3. Run the checks and write the files again: [cad/README.md](cad/README.md).
4. `python3 docs.py` fills the tables between the `generated` marks. `python3 docs.py --check` fails when a document no longer matches the project.

The models open in [SolidCraft](https://solidcraft.io), the boards in [PCBCraft](https://github.com/tangency-labs/pcbcraft) or [KiCad](https://www.kicad.org), all free. The scripts are written for macOS and call SolidCraft, PCBCraft and Bambu Studio from `/Applications`; you need them only to change something, not to build the desk.

The scripts work on `dragonbridge-desk.sc`. It is not in git, because it holds models of the makers without a licence to pass them on: copy `dragonbridge-desk-public.sc` to that name.

## License

Author: Andrzej Błasik, andrzej.blasik@icloud.com. The desk is under [CC BY-NC-SA 4.0](../LICENSE): build it for yourself, change it and share it under the same licence. Selling the files, parts, boards, kits or finished desks needs the permission of the author. The app and the firmware are under the [MIT License](../../LICENSE).

Models of bought parts keep the licence of their authors, see [parts/README.md](parts/README.md).

DragonBridge is an independent project and has no connection to the makers of the vehicles, of SimRail or of the parts named here.
