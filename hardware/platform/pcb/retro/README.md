# The schematics, the old way

The five boards drawn like the diagram of a television set of the fifties: one sheet for each board, the signal from left to right, transistors in their bulbs, real lines instead of net names. Only ground, +3V3 and +12V end in a symbol.

| Diagram                    | Board                                                |
| -------------------------- | ---------------------------------------------------- |
| [1. main](desk-main.pdf)   | Pico, power, USB, microSD and module buses           |
| [2. lever](desk-lever.pdf) | Motor, encoder, temperature sensor and lever buttons |
| [3. panel](desk-panel.pdf) | Twelve buttons and their lamps                       |
| [4. knobs](desk-knobs.pdf) | Display interface and two encoders                   |
| [5. lid](desk-lid.pdf)     | Three buttons on the lever module                    |

They are for reading. The source of the boards stays in [../kicad](../kicad/README.md), so change nothing here: the next run overwrites it. The sheets also open in KiCad 11. For the paper and the ink there, copy `retro.json` to the `colors` folder of the KiCad settings and choose the theme **Retro** in the preferences of the Schematic Editor.

After a change of a schematic run in `../src`:

```bash
python3 retro.py main
```

Parts, values and connections come from the source. A sheet is only replaced when KiCad reads exactly the same connections from it and ERC finds nothing. A new part first needs a place in `../src/retro_sheets.py`, the script names those that have none.
