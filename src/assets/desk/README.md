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
