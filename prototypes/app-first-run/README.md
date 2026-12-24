# First start and licence notices

Two changes in the app. Both were looked at in the browser preview (Tauri calls mocked), light and dark, English and Polish.

## First-run guide

`FirstRunGuide` (`src/features/desk/components/first-run-guide.tsx`) is a card at the bottom left of the desk page. It shows
the first step that is not done, what to do, and a button where one helps. The order and the rules are in
`src/lib/first-run.ts` (tested in `first-run.test.ts`). It reads the state the app already has and polls nothing itself.

| Step                 | Done when                                     | Button                         |
| -------------------- | --------------------------------------------- | ------------------------------ |
| 1 Connect the desk   | frames come in (`receiving`), USB or Wi-Fi    | Open settings                  |
| 2 Connect SimRail    | MQTT connected (External input is on in game) | Turn on, if sending is off     |
| 3 Choose the vehicle | there is an active profile                    | none, the list is on the right |
| 4 Calibrate levers   | every lever of the vehicle has a position     | Calibrate (first lever to do)  |
| 5 Check the buttons  | any button was pressed once (remembered)      | Buttons                        |

It disappears when all five are done, or with **Hide**. Progress is kept by `useFirstRunTracker` (`src/hooks/use-first-run.ts`), mounted for the whole session: a press made on the Buttons page counts, and the first time no step is left the guide is marked done for good (`localStorage`). It never blocks anything: `ReadyState`
above it keeps showing the transient problems (weak USB port, power board, drive lever held). The guide shows nothing
of its own for those.

## Licence notices

`pnpm run licenses` (`scripts/licenses.mjs`) writes `src/assets/licenses.json`, which About, Licences shows. It fails on a
licence that is not allowed in `scripts/license-policy.mjs` and has no entry in `scripts/license-decisions.json`.

- **npm**: the modules vite really put into the bundle (read from a build in memory), plus tailwindcss and tw-animate-css, which the CSS imports. 55 packages.
- **Rust**: normal dependencies (no build scripts, no tests) of the app on Windows, macOS and Linux, from `cargo metadata --locked`. 365 crates and the Rust standard library.
- **Arduino libraries** of `sketch.yaml`, a new one fails the script until its licence is entered. 3 libraries.
- **Firmware core**: arduino-pico, ArduinoCore-API, Pico SDK, TinyUSB, lwIP, BearSSL, cyw43-driver, the GCC runtime and newlib, from the linker maps of the pico2 and pico2w builds. Plus **htmx** (0BSD).
- The script needs the crates fetched and the firmware built once (it reads the Arduino data folder). `pnpm check` runs `pnpm licenses:check`, which fails when `pnpm-lock.yaml`, `Cargo.lock`, `sketch.yaml`, `htmx.js.h`, the decisions or `scripts/notices/sources.json` changed and the list was not made again (`pnpm run licenses`).

### Findings

No licence forbids selling the finished modules. These need care (the full wording is in `scripts/license-decisions.json` and shown in About):

1. **arduino-pico core and ArduinoCore-API, LGPL-2.1**, linked statically into every `.uf2`. Public source of our own firmware is **not enough**.
   Section 6 of the core's `LICENSE` lets the firmware stay MIT if the MIT terms permit modification and reverse engineering for the customer's own use (they do), and:
    - every sold module **and every download** carries a prominent notice that the library is used and a copy of the LGPL;
    - plus one of: **a)** the complete corresponding source of the library as built (arduino-pico 6.5.0, with any change) shipped along, together with our firmware source and the build script so the user can relink;
      **c)** a written offer, valid three years, for the same materials at no more than the cost of distribution (fits a sold module);
      **d)** for a download, the same materials offered from the same place as the download.
    - If the firmware displays copyright notices while running, the library's must be among them with a pointer to the LGPL. The configurator page has no such line yet.
2. **cyw43-driver** (Pico 2 W only, absent from the Pico 2 map). The vendored copy has two licences. `LICENSE.RP` allows use and redistribution together with Raspberry Pi semiconductor devices
   under BSD conditions and does not ban commercial use, so selling on the RP2350 is allowed. The other option, its general `LICENSE`, is non-commercial and does not apply. Upstream `main` of the driver is now plain MIT (github.com/georgerobotics/cyw43-driver).
3. **CYW43439 radio firmware blob (Pico 2 W only): OPEN, no deciding source.** In the vendored core `wifi_nvram_43439.h` carries "Copyright Broadcom Corporation", while `w43439A0_7_95_49_00_combined.h` (the firmware) has no notice.
   Checked with the browser: cyw43-driver upstream (`firmware/` has only a format README; the repository licence covers the driver), the pico-sdk README, and linux-firmware `WHENCE`
   (lists other `cyfmac` chips under `LICENCE.cypress`, not the 43439). Nothing there states the terms for reselling the blob. Ask Raspberry Pi or Infineon in writing before selling a Pico 2 W module.
4. **GCC runtime (libgcc, libstdc++)**: GPL-3.0 with the GCC Runtime Library Exception 3.1, which allows the firmware to stay MIT. Texts are included.
5. **newlib (libc, libm, libgloss)** is in both images. Permissive BSD-style licences. `COPYING.NEWLIB` is in `scripts/notices` from the official `newlib-4.6.0.20260123` tarball on sourceware.org (the release nearest the 4.6.0 of the toolchain; the git tag could not be fetched past the site's bot check).
6. **MPL-2.0 crates** (`cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`, `option-ext`, `serialport`): copyleft per file, linked unmodified. The notice and the crates.io source are enough.
7. **WebView2LoaderStatic.lib** (Microsoft, inside `webview2-com-sys`, Windows build): its terms are those of the Microsoft.Web.WebView2 package; the text of 1.0.3650.58 from nuget.org is in `scripts/notices/WebView2.txt` and in the list.
8. Also listed now: Rust standard library (MIT OR Apache-2.0), TinyUSB `dhserver.c` (MIT, Sergey Fetisov, via `dhcp.c`), the MicroPython DHCP server of the WiFi library (MIT, Pico 2 W).
   The Pico 2 and Pico 2 W linker maps were both read (built in a scratch folder); the W map adds cyw43, lwIP CYW43, mDNS and the DHCP server.
9. 22 crates were published without a licence file. Their texts are in `scripts/notices/crates`, fetched from the upstream repository at the exact commit of `.cargo_vcs_info.json`; the source of each is in `scripts/notices/sources.json` and shown in the Licences view. The objc2 family has only a `LICENSE.md` naming its licences, so the standard MIT text with the `Cargo.toml` author was added; `selectors` (MPL-2.0, no file in its repository) uses the Mozilla text. The ST7735 library has only a README line ("MIT license, all text above must be included"), which is shown.
10. The webview is not in the installer, and the own hardware licence (CC BY-NC-SA, `LICENSE-HARDWARE`) is not a dependency.

Only the radio blob (3) still lacks a text (`noText` in the decisions file).

### Release folder

`pnpm release:bundle` (needs a clean tree, a fresh list and built UF2s) writes `build/release/dragonbridge-<version>-notices`: all notices, the LGPL text, the arduino-pico 6.5.0 package as downloaded (checksum checked against the board index), the three Adafruit libraries, our source and scripts (`source.tar.gz`), the UF2s with `SHA256SUMS.txt`, `REBUILD.md`, the package notice and a template for the written offer (name, address, email to fill in).
`pnpm release:verify <folder>` unpacks the source, installs the core and libraries from the folder into a fresh Arduino data folder, builds, and compares the UF2s with the sums. **Result: both Pico 2 and Pico 2 W images are byte-identical.** This needed `src-firmware/build.mjs` to map the build, sketch and Arduino data folders out of the image (`-ffile-prefix-map`).
The toolchain (`pqt-gcc-riscv 5.0.0-9576866`) is downloaded by arduino-cli; the verify script reuses the cached copy, REBUILD.md names it.

### Configurator page

LGPL §6 asks for the library's copyright notice and a pointer to the licence only if the work displays copyright notices while it runs. The page and the screen show only the board name and the firmware version, so nothing is required there. If a copyright line is ever added, the arduino-pico notice and a pointer to the LGPL must be shown next to it.
Not legal advice: the findings come from reading the licence files.
