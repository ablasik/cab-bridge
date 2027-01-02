<div align="center">

<h1>
  <picture>
    <source
      media="(prefers-color-scheme: dark)"
      srcset="docs/images/logo-dark.svg"
    >
    <img src="docs/images/logo-light.svg" width="340" alt="CabBridge">
  </picture>
</h1>

**Drive train simulators with real levers, buttons and lamps.**

Connects a self-built control desk with a Raspberry Pi Pico 2 to SimRail and MaSzyna.<br>
No key press emulation, no coding.

[![App: MIT](https://img.shields.io/badge/app-MIT-34363a)](LICENSE)
[![Desk: CC BY-NC-SA 4.0](https://img.shields.io/badge/desk-CC%20BY--NC--SA%204.0-34363a)](LICENSE-HARDWARE)
![Status: early development](https://img.shields.io/badge/status-early%20development-f0b429)
![Rust](https://img.shields.io/badge/Rust-egui-34363a)
![Raspberry Pi Pico](https://img.shields.io/badge/Raspberry%20Pi-Pico%202-34363a)

<picture>
  <source
    media="(prefers-color-scheme: dark)"
    srcset="docs/images/desk-dark.webp"
  >
  <img
    src="docs/images/desk-light.webp"
    alt="CabBridge showing the digital twin, selected vehicle and lever positions"
  >
</picture>

</div>

> [!IMPORTANT]
> CabBridge is not ready for everyday use yet. The app and the firmware build and pass their tests, but the firmware
> has not run on a real board and the desk has not been printed.

## Why

Self-built controllers for train simulators usually end in a chain of tools that turn a lever into key presses.
Positions get lost and the lever and the game drift apart. SimRail and MaSzyna have an interface of their own for
external hardware, over MQTT. CabBridge uses it: the game gets the position of the lever, and the desk gets the lamps and pressures of
the train back.

## What it does

- **Shows a digital twin of the desk.** Pick a lever, button or the LCD on the 3D model.
- **Sets up levers in the app.** Range, neutral zone and an emergency brake at the end of the travel, with a live preview.
- **Lights the lamps** of the buttons with the train: SHP, CA, doors, ETCS.
- **Organizes the LCD menu.** Drag vehicle functions into order or use the arrow buttons. Hide any you do not need.
- **Checks the hardware.** Service shows the supply, motor temperatures, faults and diagnostic tests. The desk page shows the driving instruments.
- **Takes the power off when the connection is lost.** Power comes back only after the lever was at zero.
- **Works over USB**, or over Wi-Fi with a Pico 2 W.
- **Speaks English and Polish**, in the app and on the desk.

|                 Levers                 |                 Buttons                  |
| :------------------------------------: | :--------------------------------------: |
| ![Lever page](docs/images/levers.webp) | ![Button page](docs/images/buttons.webp) |

## How it works

```mermaid
flowchart LR
    Desk["Desk<br>levers, buttons, lamps, screen"] <--> Pico["Raspberry Pi Pico<br>firmware"]
    Pico <-->|"USB or Wi-Fi"| App["CabBridge<br>vehicle profile"]
    App <-->|MQTT| Game["SimRail, MaSzyna<br>or another game"]
```

A **profile** says which lever and button does what in one vehicle. A **game** is a file too, so another
simulator that speaks MQTT in the same way needs no change of the app: [add a game](docs/7-software.mdx#another-game).

| Game                          | Vehicles                                                        | State                                                                                                                                                               |
| ----------------------------- | --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [SimRail](https://simrail.eu) | a profile for each of the 11 that it opens to external hardware | none has been tried in the game yet                                                                                                                                 |
| [MaSzyna](https://eu07.pl)    | EU07, EP07, EP08, Impuls and ED78                               | tried on a standing EP07 and ED78. Needs a version of the game with [its MQTT broker](https://github.com/MaSzyna-EU07/maszyna/pull/1622), which is not released yet |

## Get started

The installers for Windows, macOS and Linux and the firmware are on the [releases page](https://github.com/ablasik/cab-bridge/releases).
SimRail itself needs Windows. Choose another game under **Settings → Game**. **Settings → Virtual desk** runs the real firmware in the app, so you can look around without a desk.

To build the app yourself you need [Rust](https://rustup.rs):

```bash
git clone https://github.com/ablasik/cab-bridge.git
cd cab-bridge
cargo run --release -p cab-bridge-app
```

`cargo tool package` makes an installer for the system you are on, `cargo tool` lists [all commands](docs/7-software.mdx#folders-and-commands).
How to go on: [connect the desk and the game](docs/4-use.mdx#connect-the-desk-and-the-game).

## Documentation

Every fact is written once, in nine chapters. **`cargo run --release -p cab-bridge-site` writes them as a [website](docs/7-software.mdx#website)**. On GitHub the
chapters can be read too, but without their tables. Drawings with sections and exploded views are in
[cabbridge-desk.pdf](hardware/platform/drawings/cabbridge-desk.pdf), the model for SolidCraft is
[cabbridge-desk-public.sc](hardware/platform/cabbridge-desk-public.sc).

| Chapter                                  | Content                                                                          |
| ---------------------------------------- | -------------------------------------------------------------------------------- |
| [1. The desk](docs/1-desk.mdx)           | size, power, limits, what is not tested, safety, licences                        |
| [2. Build](docs/2-build.mdx)             | printing, cables, first power-up, assembly, first use                            |
| [3. Parts](docs/3-parts.mdx)             | counts, order numbers, shops, data sheets                                        |
| [4. Use and repair](docs/4-use.mdx)      | connecting, games, profiles, firmware, settings, screen, faults, taking it apart |
| [5. Electronics](docs/5-electronics.mdx) | every pin, every board, rules for the boards, ordering them                      |
| [6. Design](docs/6-design.mdx)           | why the desk is built this way, the real levers, changing the model              |
| [7. Software](docs/7-software.mdx)       | folders and commands, protocol, adding a game, tests without hardware            |
| [8. SimRail](docs/8-simrail.mdx)         | connection, topics, the profiles against the wiki                                |
| [9. MaSzyna](docs/9-maszyna.mdx)         | connection, topics, profiles, what was tried in the game                         |

## Contributing

The most useful help right now is a test of a profile in the game or with real hardware. Please open an
[issue](https://github.com/ablasik/cab-bridge/issues) and say which board and which vehicle you use.
Pull requests are welcome. [AGENTS.md](AGENTS.md) has the rules and the checks.

## License

- **App, firmware and everything outside `hardware/`:** [MIT License](LICENSE). Use it, change it and sell it, as long as the license text stays with it.
- **The desk in [`hardware/`](hardware):** [CC BY-NC-SA 4.0](LICENSE-HARDWARE). Build it for yourself, change it and share it under the same license, with the name of the author. **Selling the files, parts, boards, kits or finished desks needs the permission of the author.**

Models of bought parts keep the [license of their authors](docs/1-desk.mdx#licences).

If you send changes for the desk, you agree that the author may also use them commercially. Your name stays with them.

Author: Andrzej Błasik, [andrzej.blasik@icloud.com](mailto:andrzej.blasik@icloud.com)

CabBridge is an independent project. It is not affiliated with or endorsed by the makers of SimRail, MaSzyna or any vehicle.
Names of games and vehicles belong to their owners and only say what the software works with.
