# IPS artwork

The 480 × 320 screen uses the existing RGB565 framebuffer. The banner and the three lever positions
are rasterized at their final size. The proportional text and line icons use four bits of coverage
per pixel, packed two per byte. The generated header lives in flash. A normal firmware build does
not need Python, FreeType or SVG tooling.

To rebuild the header, use Python 3 with Pillow 12.1 or later and `rsvg-convert` on PATH. Download
[Roboto Medium](https://raw.githubusercontent.com/googlefonts/roboto-2/main/src/hinted/Roboto-Medium.ttf)
and [Roboto Bold](https://raw.githubusercontent.com/googlefonts/roboto-2/main/src/hinted/Roboto-Bold.ttf)
from the hinted Roboto 2 sources into one directory. The generator verifies both source hashes.
The [Apache 2.0 notice](../../scripts/notices/roboto.txt) accompanies the generated subset.

```sh
python3 src-firmware/art/generate.py /path/to/ttf-directory
node src-firmware/test/run.mjs
node src-firmware/build.mjs
node prototypes/virtual-desk/run.mjs screen knob-order lamp-supply buzzer nobody-reads
```

The glyph order follows `polish.h`. Keep the ASCII and Polish tables in sync. The renderer measures
the full string and uses a smaller face if a translation needs more room. Icons follow the wording
of known vehicle functions. Unrecognized labels use the action type. Icons never determine what
a press sends.

Check the five pages on hardware in both languages. Try a full list, a single control, a long
label with accents, confirmation and cancellation, and a disconnected desk. The host simulator
checks command order and text. It cannot measure viewing angles, display latency or brightness.

## Offline web configurator

The configurator uses the same SVG files and Roboto faces. With FontTools and Brotli installed,
run `python3 src-firmware/art/web.py /path/to/ttf-directory` to regenerate `web_art.h`.
The web server sends the subset fonts, the artwork and `desk.css.h` as one stylesheet from flash.
Run `node prototypes/bringup/serve.mjs` to preview it locally with simulated sensor values.
