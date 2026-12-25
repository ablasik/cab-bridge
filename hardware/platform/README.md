# DragonBridge control desk

A modular, 3D-printable control desk for SimRail: lever modules left and right, a control module with display, buttons and electronics in the middle.

![The desk](review/desk-front.png)

> [!WARNING]
> **Nobody has built this desk yet.** It is checked on the computer only, see [Not tested yet](#not-tested-yet). Print the test pieces and build the [test rig of the motor lever](../../prototypes/haptic-lever/RIG.md) before you order boards and parts for the whole desk.

Drawings: [drawings/dragonbridge-desk.pdf](drawings/dragonbridge-desk.pdf).

## Build order

1. **Print the test pieces** and buy the few parts to try them with: [print/README.md](print/README.md#print-the-test-pieces-first).
2. **Print** the parts: [ASSEMBLY.md](ASSEMBLY.md#printing).
3. **Buy** the parts and **order the boards**: [BOM.md](BOM.md).
4. **Solder** the switches and the encoders (JLCPCB fits all the rest) and **make the cables**: [WIRING.md](WIRING.md#where-every-part-goes), [CABLES.md](CABLES.md).
5. **First power-up** on the bench: [WIRING.md](WIRING.md#first-power-up).
6. **Assemble**: [ASSEMBLY.md](ASSEMBLY.md#order-of-the-whole-desk).
7. **First use**: [ASSEMBLY.md](ASSEMBLY.md#first-use).

Why the desk is built this way: [DESIGN.md](DESIGN.md). Which lever copies which vehicle: [LEVERS.md](LEVERS.md). The motor levers: [HAPTIC.md](HAPTIC.md).

## Not tested yet

- **How the motor levers feel and sound.** Only simulated.
- Fits and forces of the levers, and whether the desk slides on a real table.
- The power board with a real charger, and the currents and the heat of the lamps. Follow the order of the [first power-up](WIRING.md#first-power-up).
- The picture of the display over about 200 mm of cable, at 15 MHz, the most its controller allows. If it flickers or shows wrong pixels, make the flat cable described in [the electronics report](../../prototypes/electronics-sim/README.md#the-display-cable).
- Colours and direction of the display, range of the Wi-Fi in the closed housing, speed of the I2C bus with more than one module on a side.
- Whether a hand reaches everything during assembly.

Limits of this version:

- The build guide describes the desk with three modules: drive lever, control, brake lever. The feels S1 to S10 are in the firmware, but plates and grips exist as print files for these levers only. The others are drawn in `part-files/other-levers.sc`.
- A second module on the same side has no 20 V for its motor: the power board feeds one lever on each side. It also has no plate for its rear window yet.
- Levers without a feel or a plate yet: train brake of the Dragon, local brake, cruise control of the Dragon, EN57.

Did you build a part of it? Please tell how it went in an [issue](https://github.com/ablasik/dragon-bridge/issues).

## Files

| Path                               | Content                                                                                                       |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| `dragonbridge-desk-public.sc`      | the whole desk, opens in SolidCraft                                                                           |
| `part-files/`, `module-housing.sc` | every part in its own file. The desk only links them                                                          |
| `print/`                           | print files and test pieces                                                                                   |
| `pcb/`                             | boards for PCBCraft (`*.pc`) and KiCad, Gerber files, files for JLCPCB (`assembly/`), scripts (`src/`)        |
| `parts/`                           | STEP models of bought parts and where they come from                                                          |
| `parts.json`                       | how each part is printed; order number, shop and price of the bought parts                                    |
| `cad/`                             | scripts that check the model and write the print files, drawings and pictures: [cad/README.md](cad/README.md) |
| `docs.py`                          | fills the tables in the documents from the boards and the model                                               |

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
