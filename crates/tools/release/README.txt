DragonBridge {version}: what goes with every download and every sold module
=============================================================================

The controller firmware (firmware/*.uf2) contains the arduino-pico core and the
ArduinoCore-API, which are licensed under the GNU LGPL 2.1 (LICENSE-LGPL-2.1.txt).
This folder is the material that licence asks for. The firmware itself is MIT.

  NOTICES.txt                  notices of everything in the app and in the firmware
  LICENSE-LGPL-2.1.txt         the LGPL text (section 6: supply a copy)
  LICENSE-DragonBridge-MIT.txt our own licence
  {zip}           the complete source of the library as built (core {core}, SHA-256 in manifest.json)
  libraries/                   the three Adafruit libraries the firmware is built with
  source.tar.gz                our firmware source and the build scripts (commit {commit})
  firmware/, SHA256SUMS.txt    the firmware as shipped and its checksums
  REBUILD.txt                  how to build the same firmware again from this folder (relinking)
  WRITTEN-OFFER.template.txt   the written offer of section 6c, to fill in
  NOTICE-ON-PACKAGE.txt        the notice that must be prominent on the package and the download page

You may modify the firmware and the library for your own use and reverse engineer them for debugging.
