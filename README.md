<div align="center">

<img src="public/favicon.svg" width="88" alt="">

# DragonBridge

**Drive SimRail with real levers, buttons and lamps.**

Connects a self-built control desk with a Raspberry Pi Pico 2 to the train simulator.<br>
No key press emulation, no coding.

[![App: MIT](https://img.shields.io/badge/app-MIT-26426f)](LICENSE)
[![Desk: CC BY-NC-SA 4.0](https://img.shields.io/badge/desk-CC%20BY--NC--SA%204.0-26426f)](LICENSE-HARDWARE)
![Status: early development](https://img.shields.io/badge/status-early%20development-efb229)
![Tauri 2](https://img.shields.io/badge/Tauri-2-26426f)
![Raspberry Pi Pico](https://img.shields.io/badge/Raspberry%20Pi-Pico%202-26426f)

<picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/desk-dark.webp">
    <img src="docs/images/desk-light.webp" alt="DragonBridge showing the digital twin, selected vehicle and lever positions">
</picture>

</div>

> [!IMPORTANT]
> DragonBridge is not ready for everyday use yet. The app and the firmware build and pass their tests, but the firmware
> has not run on a real board and the desk has not been printed. There are no releases, so you build it yourself.

## Why

Self-built controllers for train simulators usually end in a chain of tools that turn a lever into key presses.
Positions get lost and the lever and the game drift apart. SimRail has an interface of its own for external hardware,
over MQTT. DragonBridge uses it: the game gets the position of the lever, and the desk gets the lamps and pressures of
the train back.

## What it does

- **Shows a digital twin of the desk.** Pick a lever, button or the LCD on the 3D model. Switch to 2D for a fixed view.
- **Sets up levers in the app.** Range, neutral zone and an emergency brake at the end of the travel, with a live preview.
- **Lights the lamps** of the buttons with the train: SHP, CA, doors, ETCS.
- **Organizes the LCD menu.** Drag vehicle functions into order or use the arrow buttons. Hide any you do not need.
- **Checks the hardware.** Service shows the supply, motor temperatures, faults and diagnostic tests. Telemetry shows the driving instruments.
- **Takes the power off when the connection is lost.** It comes back only after the lever was at zero.
- **Works over USB**, or over Wi-Fi with a Pico 2 W.
- **Speaks English and Polish**, in the app and on the desk.

|                 Levers                 |                 Buttons                  |
| :------------------------------------: | :--------------------------------------: |
| ![Lever page](docs/images/levers.webp) | ![Button page](docs/images/buttons.webp) |

## How it works

```mermaid
flowchart LR
    Desk["Desk<br>levers, buttons, lamps, screen"] <--> Pico["Raspberry Pi Pico<br>firmware"]
    Pico <-->|"USB or Wi-Fi"| App["DragonBridge<br>vehicle profile"]
    App <-->|MQTT| Game["SimRail"]
```

A **profile** says which lever and button does what in one vehicle. It is a JSON file you can edit in the app, export
and share.

| Profile           | Vehicle               | Made for                |
| ----------------- | --------------------- | ----------------------- |
| `impuls2-desk`    | 36WEd Impuls 2        | the modular desk        |
| `br285-desk`      | BR 285 (Traxx DE)     | the modular desk        |
| `cd163-desk`      | ČD 163                | the modular desk        |
| `dragon2-desk`    | ET25 Dragon 2         | the modular desk        |
| `ed250-desk`      | ED250 Pendolino       | the modular desk        |
| `elf-desk`        | EN76, EN96 Elf        | the modular desk        |
| `en57-desk`       | EN57, EN71            | the modular desk        |
| `ep08-desk`       | EP08                  | the modular desk        |
| `et22-desk`       | ET22                  | the modular desk        |
| `eu07-desk`       | EU07, EP07            | the modular desk        |
| `traxx-e186-desk` | E186, EU43 (Traxx MS) | the modular desk        |
| `impuls2`         | 36WEd Impuls 2        | a panel with 16 buttons |
| `eu07-basic`      | EU07                  | a panel with 16 buttons |

The profiles follow the [list of MQTT fields](docs/SIMRAIL-MQTT-FIELDS.md). None of them has been tried in the game yet.

## Get started

You need [Node.js](https://nodejs.org), [pnpm](https://pnpm.io/installation), [Rust](https://rustup.rs) and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) of your system. The app is made for Windows, where
SimRail runs. It is developed on macOS.

```bash
git clone https://github.com/ablasik/dragon-bridge.git
cd dragon-bridge
pnpm install
pnpm tauri dev
```

`pnpm tauri build` makes an installer for the system you are on. A tag such as `v0.1.0` on GitHub builds the Windows installer and
the firmware, and puts both into a draft of a release ([release.yml](.github/workflows/release.yml)).

**Then connect the desk and the game:**

1. Put the firmware on the Pico: [src-firmware/README.md](src-firmware/README.md).
2. Plug it in and click **Connect** on the Desk page.
3. In SimRail turn on **External input** in the control options and restart the session.
4. Open **Vehicles**, select a profile and choose **Use this profile**. **Desk** shows the next step.

Use **Settings → Advanced settings → Start demo** to try the interface offline. Close SimRail, disconnect the desk and save or undo profile changes first.
The demo shares its simulated inputs between the views and ends when a real connection opens.

Vehicle assignments and LCD visibility or order are saved together. Calibration belongs to the controller. Apply a haptic curve separately with the game closed.
On motor modules, S1 and S6 derive neutral from both end stops. S4 uses the low end for OFF. For other drive curves, capture neutral at the detent when prompted.
A new force profile brings its own emergency zone. Check it before driving.

## Build the desk

<img src="hardware/platform/review/desk-front.png" width="420" align="right" alt="CAD model of the modular desk">

The desk is modular and made for 3D printing: a control module with screen, knobs and lit buttons in the middle, up to
two lever modules on each side. It runs on a USB-C charger with
20 V and at least 1.5 A. The computer gets its data over a second USB-C cable or over Wi-Fi.

The CAD model, circuit boards, parts list and build guide are in [hardware/platform](hardware/platform/README.md). The
design is not finished: read [what is not tested yet](hardware/platform/README.md#not-tested-yet) before you order or print anything.

You can also start small. A Pico 2, a potentiometer and a few buttons are enough, the wiring is in the
[firmware README](src-firmware/README.md#wiring).

<br clear="right">

## Development

| Folder                                             | Content                                                                                   |
| -------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| [`src`](src)                                       | interface: React, TypeScript, Tailwind CSS, shadcn/ui                                     |
| [`src-tauri`](src-tauri)                           | backend: Rust, serial port, Wi-Fi and MQTT                                                |
| [`src-firmware`](src-firmware/README.md)           | firmware of the Pico and its settings page                                                |
| [`profiles`](profiles)                             | vehicle profiles                                                                          |
| [`hardware/platform`](hardware/platform/README.md) | the desk: CAD, circuit boards, build documents                                            |
| [`docs`](docs)                                     | [serial protocol](docs/SERIAL-PROTOCOL.md) and [MQTT fields](docs/SIMRAIL-MQTT-FIELDS.md) |

```bash
pnpm check            # format, lint, build, interface, Rust and firmware tests
pnpm test:firmware    # firmware logic, runs on the computer
pnpm build:firmware   # firmware for the Pico 2 and the Pico 2 W, needs arduino-cli
pnpm test:ux          # production UI with a simulated controller and Chrome or Playwright Chromium
pnpm virtual-desk     # firmware, app logic and a fake game together, see prototypes/virtual-desk
```

The most useful help right now is a test of a profile in the game or with real hardware. Please open an
[issue](https://github.com/ablasik/dragon-bridge/issues) and say which board and which vehicle you use.

## License

- **App, firmware and everything outside `hardware/`:** [MIT License](LICENSE). Use it, change it and sell it, as long as the license text stays with it.
- **The desk in [`hardware/`](hardware):** [CC BY-NC-SA 4.0](LICENSE-HARDWARE). Build it for yourself, change it and share it under the same license, with the name of the author. **Selling the files, parts, boards, kits or finished desks needs the permission of the author.**

Models of bought parts keep the [license of their authors](hardware/platform/parts/README.md).

If you send changes for the desk, you agree that the author may also use them commercially. Your name stays with them.

Author: Andrzej Błasik, [andrzej.blasik@icloud.com](mailto:andrzej.blasik@icloud.com)

DragonBridge is an independent project. It is not affiliated with or endorsed by the makers of SimRail or of any vehicle.
Names of games and vehicles belong to their owners and only say what the software works with.
