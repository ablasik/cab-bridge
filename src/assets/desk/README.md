# Pictures of the desk

Renders of the full model of the desk, made with `render.py` in Blender 5. `screen.png` is
the drive page as the firmware draws it.

The full model holds CAD files of the makers of bought parts, so it is not in this repository. Use
`hardware/platform/dragonbridge-desk-public.sc` instead: it has simple shapes in their place, so new pictures look a little
different there.

1. Export every visible body as OBJ with its material into one folder, with an `in.json` that maps each body to its
   component. The hardware reviews use the same export.
2. In an empty folder run `blender -b -P render.py -- <folder of the OBJ files> <target>` for `hero`, `panel`,
   `lever 0,1,...,16` and `brake`. Set `BLENDER_USER_RESOURCES` to an empty folder first: the script starts from
   factory settings, and that must not touch your own Blender add-ons.
3. Copy `out/*.webp` here. `out/*.json` has the place of every button in percent, for `index.ts`.

## Digital twin

The Digital twin page loads the public SolidCraft assembly on demand through React Three Fiber.
From `hardware/platform/cad` run `uv run --no-project --python 3.12 --with trimesh --with numpy --with scipy python twin.py` with SolidCraft installed to rebuild `desk.glb.gz`.
The exporter uses a separate session, zeroes the two joints and keeps the installed N1/N7 plates and G3/G2 grips.
It exports the outside of the assembled desk, including the 18 rings and movable button centres, the two knobs and the LCD plane.
Dimensions and pivots are in millimetres. The GLB carries the SolidCraft material names, linearised base colours, opacity and explicit roughness and metallic factors from the public document. For materials without PBR data, `assign_materials` supplies finish estimates. Mirrored and repeated bodies inherit their source material. The exporter rejects mixed materials in a single mesh.
The app adds grain normals to PETG, studio reflections, shadows, ambient occlusion and bloom. The live LCD replaces the CAD image. Lamp commands and selection affect emission independently of the unlit ring colours.

The view follows the first installed module on each side. With controller settings available, angles come from the calibrated encoder endpoints. Otherwise the view uses the first two raw serial axes. A missing reading shows a dash. The controller reports knob phases from power-up, modulo 24 clicks, and switch presses. The small inward motion of a pressed button or knob is illustrative. Firmware 3.2 reports lamp commands after the port limit. The sidebar shows driving instruments from the active profile and simulator telemetry. When firmware 3.2 reports vehicle rows, the LCD shows the label, value, selection and edit or confirmation mode of the physical controller. The app falls back to the driving view on other pages. It never requests the screen buffer, which can include a Wi-Fi password.

### Local demo

With no desk or simulator connected and no pending profile changes, open Settings, expand Advanced settings and select Start demo. The 24-second sequence covers release, power, coasting and braking. Pause it or drag a lever to inspect the controls. Click a button or knob in the model to operate its simulated counterpart. Levers, Buttons and Screen share the same state. Replay restarts the sequence. Exit demo, opening Settings or connecting to the desk or simulator ends it. No simulated data is published or stored in a profile.

Haptics previews the firmware curves at the grip. Apply sends only the selected preset and the two percentages for the chosen lever.
Service records travel and button bits while open. The lamp test stops on command or after two minutes.
The copied report contains the firmware version, settings revision, hardware readings and recorded test results.
