# DragonBridge boards · KiCad 11

Open a project in KiCad, then open its Schematic Editor or PCB Editor from the project manager.

| Project                            | Function                                             |
| ---------------------------------- | ---------------------------------------------------- |
| [desk-main](desk-main.kicad_pro)   | Pico, power, USB, microSD and module buses           |
| [desk-lever](desk-lever.kicad_pro) | Motor, encoder, temperature sensor and lever buttons |
| [desk-panel](desk-panel.kicad_pro) | Twelve buttons and their lamps                       |
| [desk-knobs](desk-knobs.kicad_pro) | Display interface and two encoders                   |
| [desk-lid](desk-lid.kicad_pro)     | Three buttons on the lever module                    |

Engineers who learned on valves find the same circuits drawn their way in [retro](../retro/README.md).

Keep this directory together. The library tables use `${KIPRJMOD}` for the local symbol libraries, footprints and the STEP models in `3dmodels/`. Some footprints have placement-specific artwork and pad orientation. Open the 3D Viewer with Alt+3 and use the board stackup colours.

[Konnect-EDA](https://github.com/Orchis-ai-LLC/Konnect-EDA/releases) is optional. Start Konnect from the PCB Editor for the board you are working on. Its local session files are not part of the project. Checks and fabrication exports use KiCad CLI directly.

These projects are the source of the boards: change them here, in the editors or through Konnect. Nothing generates or overwrites them. After a change, `save.sh` checks the saved board and writes the Gerber files, the schematic PDF and the files for the assembly, see [the scripts](../src/README.md).

## JLCPCB assembly

The project symbol table includes [JLCPCB](JLCPCB.kicad_sym), a local library of the 88 LCSC order codes used by the five boards. In the symbol chooser search for the LCSC code or MPN. The entries use the project's own footprints. Each existing symbol and footprint pair keeps its original reference, placement and routing.

Save the schematic and the PCB. In the KiCad project manager open [JLCPCB.kicad_jobset](JLCPCB.kicad_jobset) and run **JLCPCB assembly**. The job runs Python 3 and the installed KiCad CLI for the current project. Keep the sibling `src/` directory with this folder. The two order files go to [assembly](../assembly/README.md). The optional stock report and job log stay in `../src/p/`.

The order fields are `LCSC`, `Manufacturer`, `MPN`, `Datasheet`, `Package` and `Assembly`. The JLCPCB and LCSC URL fields link to the supplier. Use **Update PCB from Schematic** after changing fields. Preserve the package, pad numbering, polarity and mounting side when changing a part. Some pins have board-specific power roles, so check the pin types when reusing symbols.
