# Parts list

Generated from the project, prices from `parts.json`. Prices are from 2026-12-23 and only show the size of the bill.

One desk = drive lever with direction buttons, control module, brake lever.

## Boards

JLCPCB, 1.6 mm, **black**, five pieces of each, one order for every board, all in one parcel. Upload the ZIP file from `pcb/gerber/`, choose the values of the table, switch on "PCB Assembly", then upload `pcb/assembly/desk-NAME-parts.csv` as BOM and `desk-NAME-placement.csv` as CPL. JLCPCB fits everything but the switches and encoders (SW...): you solder those, because they sit in the panel.

| Board    | Parts from JLCPCB | Layers | Copper | Finish         | Assembly | Side  | Assemble | The desk needs |
| -------- | ----------------- | ------ | ------ | -------------- | -------- | ----- | -------- | -------------- |
| `main`   | 65                | 2      | 1 oz   | lead-free HASL | Economic | back  | 2        | 1              |
| `node`   | 25                | 2      | 1 oz   | lead-free HASL | Economic | front | 2        | 2              |
| `sensor` | 4                 | 2      | 1 oz   | lead-free HASL | Economic | front | 2        | 2              |
| `power`  | 68                | 2      | 1 oz   | lead-free HASL | Economic | front | 2        | 1              |
| `knobs`  | 1                 | 2      | 1 oz   | lead-free HASL | Economic | back  | 2        | 1              |
| `lid`    | 1                 | 2      | 1 oz   | lead-free HASL | Economic | back  | 2        | 2              |

- **Price: about 1300 PLN net for all six boards with parts and shipping, 1600 PLN with VAT.** `power`, `main`, `node` and `lid` have changed since. Quoted by JLCPCB in USD, two fitted pieces each: `power` 106.14, `main` 51.30, `node` 43.54, `sensor` 28.92, `knobs` 9.44, `lid` 9.60, the USB-C sockets about 13, DHL for 2.3 kg about 54 (read for a parcel of that weight, the cart shows the real one). Five fitted pieces instead of two: `node` 61.14, `sensor` 39.23.
- **Test the display before you order `main`:** a Pico, the display, its flat cable and a few resistors on the bench, [BENCH.md](../../prototypes/electronics-sim/BENCH.md). It settles R37 and R38, two resistors on `main`.
- **Buy the USB-C sockets first.** JLCPCB assembles only what lies in its own warehouse. When the order page leaves J1 and J4 of `power` out, pre-order USB4105-GF-A (C3020560) in its parts library: at least 9 pieces, 9.65 USD. That takes about 17 days.
- **Tick the Pico sockets of `main` yourself** (A1A, A1B in the parts step). The page leaves them out because it is not sure of the match, although they are in stock. The right part is C7509519.

- **JLCPCB fits two or five pieces, nothing between.** Two are enough for one desk, without a fitted spare of `node`, `sensor` and `lid`. Three bare boards of each come along.

Every other switch of the order page:

| Option                                                                                                                                                                   | Choose                              | Why                                                                                                                             |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Surface finish                                                                                                                                                           | LeadFree HASL                       | ENIG is flatter, but costs 16 USD more and turns the assembly to Standard. After trying it, set Economic and the quantity again |
| Confirm Production file                                                                                                                                                  | Yes, "Do not confirm automatically" | 1.05 USD. You see the file before the board is made                                                                             |
| Confirm Parts Placement                                                                                                                                                  | Yes, "Do not confirm automatically" | 0.45 USD. You see every part and its pin 1 before it is soldered                                                                |
| Outer copper, via covering, via hole                                                                                                                                     | 1 oz, Tented, 0.3 mm                | the values of the design, no extra charge                                                                                       |
| Mark on PCB                                                                                                                                                              | Remove Mark                         | no order number on the board                                                                                                    |
| Deburring (small boards only)                                                                                                                                            | Yes                                 | smooth edges                                                                                                                    |
| Tooling holes                                                                                                                                                            | Added by JLCPCB                     | they need them to hold the board                                                                                                |
| Parts selection                                                                                                                                                          | By Customer                         | the files name every part, the other way costs 10 USD                                                                           |
| Nitrogen reflow                                                                                                                                                          | Yes (for Economic)                  | set by JLCPCB, 0.86 USD                                                                                                         |
| Everything else: gold fingers, castellated holes, edge plating, blind slots, UL marking, Kelvin test, baking, cleaning, coating, special stencil, function test, storage | No                                  | the boards have none of it or do not need it                                                                                    |

**Check the preview before you pay.** Pin 1 of every chip and plug must lie at the printed dot, the bar of every diode at the printed bar.

- **Ribbon headers** (J1 and J2 of `main` and `node`): JLCPCB shows no outline for them. Pin 1 must lie at the dot, the slot of the box at the gap in the printed line. Turned by 180° the header fits the holes as well, so write this into the order remark: `J1, J2: pin 1 at the printed dot, key slot at the gap of the printed outline`.
- **`power`:** with the USB-C sockets at the upper edge, the dot of U1 lies at its upper left corner, next to C15 and D4.

More: [pcb/assembly/README.md](pcb/assembly/README.md).

## Electronics

<!-- generated: boards -->

| Part                                                                                                      | Order number                       | Control module | Lever module, each | Desk | Fitted by JLCPCB as       | Shop   | PLN net | Life cycle            |
| --------------------------------------------------------------------------------------------------------- | ---------------------------------- | -------------- | ------------------ | ---- | ------------------------- | ------ | ------- | --------------------- |
| Ribbon socket, 10 pins                                                                                    | Amphenol T812110A101CEU            |                | 2                  | 4    |                           | TME    | 2.94    | in the TME catalogue  |
| Ribbon header, 10 pins                                                                                    | Amphenol T821110A1S100CEU          | 2              | 2                  | 6    | C7500615                  | JLCPCB |         |                       |
| Resettable fuse 3 A, 24 V                                                                                 | Bel Fuse 0ZCF0300BF2C              | 1              |                    | 1    | C6063387                  | JLCPCB |         |                       |
| Encoder with push, 24 detents, knurled 6 mm shaft of 20 mm                                                | Bourns PEC11R-4220K-S0024          | 2              |                    | 2    | by hand                   | TME    | 7.27    | in the TME catalogue  |
| Coil 10 µH, 10 A                                                                                          | Bourns SRP1265A-100M               | 1              |                    | 1    | C840531                   | JLCPCB |         |                       |
| Coil 15 µH, 9 A                                                                                           | Bourns SRP1265A-150M               | 1              |                    | 1    | C189912                   | JLCPCB |         |                       |
| USB-C socket                                                                                              | GCT USB4105-GF-A                   | 2              |                    | 2    | C3020560                  | JLCPCB |         |                       |
| Pin sockets for the Pico, 20 contacts, two per desk                                                       | Harwin M20-7822046                 | 2              |                    | 2    | C7509519, DS1023-1x20SF11 | JLCPCB |         |                       |
| PH header, 10 pins, upright, sold from 5                                                                  | JST B10B-PH-K-S                    | 2              |                    | 2    | C158038                   | JLCPCB |         |                       |
| PH header, 4 pins, upright                                                                                | JST B4B-PH-K-S                     | 1              | 1                  | 3    | C131334                   | JLCPCB |         |                       |
| PH header, 7 pins, upright                                                                                | JST B7B-PH-K-S                     | 1              |                    | 1    | C157981                   | JLCPCB |         |                       |
| PH header, 8 pins, upright                                                                                | JST B8B-PH-K-S                     |                | 1                  | 2    | C157974                   | JLCPCB |         |                       |
| PH housing for the cable                                                                                  | JST PHR-10                         | 2              |                    | 2    |                           | TME    | 0.42    |                       |
| PH housing for the cable                                                                                  | JST PHR-4                          | 1              | 2                  | 5    |                           | TME    | 0.26    |                       |
| PH housing for the cable                                                                                  | JST PHR-7                          | 2              |                    | 2    |                           | TME    | 0.31    |                       |
| PH housing for the cable                                                                                  | JST PHR-8                          |                | 2                  | 4    |                           | TME    | 0.30    |                       |
| PH housing for the cable                                                                                  | JST PHR-9                          | 1              |                    | 1    |                           | LCSC   | 0.14    | C157949, sold from 20 |
| PH header, 4 pins, side entry                                                                             | JST S4B-PH-K-S                     |                | 1                  | 2    | C157926                   | JLCPCB |         |                       |
| PH header, 7 pins, side entry                                                                             | JST S7B-PH-K-S                     | 1              |                    | 1    | C157917                   | JLCPCB |         |                       |
| PH header, 8 pins, side entry                                                                             | JST S8B-PH-K-S                     |                | 1                  | 2    | C157915                   | JLCPCB |         |                       |
| PH header, 9 pins, side entry                                                                             | JST S9B-PH-K-S                     | 1              |                    | 1    | C157912                   | JLCPCB |         |                       |
| Crimp contact for the PH housings                                                                         | JST SPH-002T-P0.5S                 | 47             | 24                 | 95   |                           | TME    | 0.12    | in the TME catalogue  |
| Surge clamp 20 V, SMB                                                                                     | Littelfuse SMBJ20A                 | 1              |                    | 1    | C151257                   | JLCPCB |         |                       |
| I/O expander                                                                                              | Microchip MCP23017-E/SO            | 1              | 1                  | 3    | C47023                    | JLCPCB |         |                       |
| Capacitor 1210, 22 µF 25 V                                                                                | Murata GRM32ER71E226KE15L          | 8              |                    | 8    | C21397                    | JLCPCB |         |                       |
| Capacitor 1210, 10 µF 50 V                                                                                | Murata GRM32ER71H106KA12L          | 2              |                    | 2    | C77102                    | JLCPCB |         |                       |
| N-MOSFET of low capacitance, switches the angle sensor (TME NX3020NAK.215)                                | Nexperia NX3020NAK                 |                | 2                  | 4    | C551603                   | JLCPCB |         |                       |
| Button 16 mm, black aluminium, blue lit ring, 12 V (TME V16-10R-12B-A)                                    | ONPOW GQ16F-10E/J/B/12V/A          | 1              |                    | 1    | by hand                   | TME    | 24.52   | in the TME catalogue  |
| Button 16 mm, black aluminium, red lit ring, 12 V (TME V16-10R-12R-A)                                     | ONPOW GQ16F-10E/J/R/12V/A          | 1              |                    | 1    | by hand                   | TME    | 23.24   | in the TME catalogue  |
| Button 16 mm, black aluminium, white lit ring, 12 V (TME V16-10R-12W-A, 22.08 from 5 pieces, 23.24 below) | ONPOW GQ16F-10E/J/W/12V/A          | 9              | 3                  | 15   | by hand                   | TME    | 22.08   | in the TME catalogue  |
| Button 16 mm, black aluminium, yellow lit ring, 12 V (TME V16-10R-12Y-A)                                  | ONPOW GQ16F-10E/J/Y/12V/A          | 1              |                    | 1    | by hand                   | TME    | 23.24   | in the TME catalogue  |
| DIP switch, 2 poles                                                                                       | Omron A6T-2104                     |                | 1                  | 2    | by hand                   | TME    | 5.14    | in the TME catalogue  |
| ESD protection of the CC lines                                                                            | STMicroelectronics ESDA25L         | 1              |                    | 1    | C95343                    | JLCPCB |         |                       |
| USB Power Delivery controller, QFN-24, comes fitted on the board                                          | STMicroelectronics STUSB4500QTR    | 1              |                    | 1    | C2678061                  | JLCPCB |         |                       |
| ESD protection of the USB lines                                                                           | STMicroelectronics USBLC6-2SC6Y    | 1              |                    | 1    | C2969755                  | JLCPCB |         |                       |
| Capacitor 0805, 10 µF 25 V                                                                                | Samsung CL21A106KAYNNNE            | 4              | 3                  | 10   | C15850                    | JLCPCB |         |                       |
| Capacitor 0805, 1 µF 50 V                                                                                 | Samsung CL21B105KBFNNNE            | 6              |                    | 6    | C28323                    | JLCPCB |         |                       |
| Capacitor 0805, 220 nF 50 V                                                                               | Samsung CL21B224KBFNNNE            | 2              |                    | 2    | C5378                     | JLCPCB |         |                       |
| Capacitor 0805, 2.2 µF 25 V                                                                               | Samsung CL21B225KAFNNNE            | 1              |                    | 1    | C19110                    | JLCPCB |         |                       |
| Step-down converter 3 A, 5 V for the Pico and 12 V for the lamps                                          | Texas Instruments LMR33630ADDAR    | 2              |                    | 2    | C841384                   | JLCPCB |         |                       |
| I/O expander, 8 pins, I²C                                                                                 | Texas Instruments TCA9534APWR      | 1              |                    | 1    | C206010                   | JLCPCB |         |                       |
| Current-limited switch, protects the 12 V of the lamps                                                    | Texas Instruments TPS1H200AQDGNRQ1 | 1              |                    | 1    | C2653785                  | JLCPCB |         |                       |
| Lamp driver                                                                                               | Toshiba TBD62083AFWG               | 2              | 1                  | 4    | C165895                   | JLCPCB |         |                       |
| Resistor 0805, 1 %, 22 kΩ                                                                                 | UNI-ROYAL 0805W8F2202T5E           | 2              |                    | 2    | C17560                    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 24.9 kΩ                                                                               | UNI-ROYAL 0805W8F2492T5E           | 1              |                    | 1    | C17571                    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 47 kΩ                                                                                 | UNI-ROYAL 0805W8F4702T5E           | 1              |                    | 1    | C17713                    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 5.1 kΩ                                                                                | UNI-ROYAL 0805W8F5101T5E           | 2              |                    | 2    | C27834                    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 68 kΩ                                                                                 | UNI-ROYAL 0805W8F6802T5E           | 1              |                    | 1    | C17801                    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 9.09 kΩ                                                                               | UNI-ROYAL 0805W8F9091T5E           | 1              |                    | 1    | C17854                    | JLCPCB |         |                       |
| P-MOSFET, switches the lamp supply                                                                        | Vishay SI4435DDY-T1-GE3            | 1              |                    | 1    | C10491                    | JLCPCB |         |                       |
| Schottky diode 2 A, SMB                                                                                   | Vishay SS24-E3/52T                 | 1              |                    | 1    | C163209                   | JLCPCB |         |                       |
| Capacitor 0805, 10 nF 50 V                                                                                | Yageo CC0805KRX7R9BB103            | 2              |                    | 2    | C1710, CL21B103KBANNNC    | JLCPCB |         |                       |
| Capacitor 0805, 100 nF 50 V                                                                               | Yageo CC0805KRX7R9BB104            | 22             | 5                  | 32   | C49678                    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 100 kΩ                                                                                | Yageo RC0805FR-07100KL             | 5              | 1                  | 7    | C149504, 0805W8F1003T5E   | JLCPCB |         |                       |
| Resistor 0805, 1 %, 10 kΩ                                                                                 | Yageo RC0805FR-0710KL              | 8              | 2                  | 12   | C17414, 0805W8F1002T5E    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 130 kΩ                                                                                | Yageo RC0805FR-07130KL             | 1              |                    | 1    | C17450, 0805W8F1303T5E    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 150 Ω                                                                                 | Yageo RC0805FR-07150RL             | 2              |                    | 2    | C17471, 0805W8F1500T5E    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 1.5 kΩ                                                                                | Yageo RC0805FR-071K5L              | 4              |                    | 4    | C4310, 0805W8F1501T5E     | JLCPCB |         |                       |
| Resistor 0805, 1 %, 1 kΩ                                                                                  | Yageo RC0805FR-071KL               | 1              |                    | 1    | C17513, 0805W8F1001T5E    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 330 Ω                                                                                 | Yageo RC0805FR-07330RL             | 12             | 3                  | 18   | C17630, 0805W8F3300T5E    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 3.3 kΩ                                                                                | Yageo RC0805FR-073K3L              | 15             | 3                  | 21   | C26010, 0805W8F3301T5E    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 470 Ω                                                                                 | Yageo RC0805FR-07470RL             | 1              |                    | 1    | C17710, 0805W8F4700T5E    | JLCPCB |         |                       |
| Resistor 0805, 1 %, 4.7 kΩ                                                                                | Yageo RC0805FR-074K7L              | 2              | 2                  | 6    | C17673, 0805W8F4701T5E    | JLCPCB |         |                       |
| Angle sensor chip                                                                                         | ams AS5600-ASOM                    |                | 1                  | 2    | C79815                    | JLCPCB |         |                       |

Together 442.88 PLN net for the parts you buy and solder or plug in yourself. What JLCPCB fits is in its own offer. Rows marked open are not in the sum, nor are the crimp contacts, which only way B of `CABLES.md` needs.

<!-- end: boards -->

Buttons: 18 in the desk, 15 white, 1 red (doors close), 1 yellow (CZUWAK/SHP), 1 blue (ETCS). `/A` in the maker's number is the black aluminium body. TME often has only a few white ones, check that first.

Way B of `CABLES.md`: order about 120 crimp contacts, the table counts the exact need. Way A needs none of them.

Resistors and capacitors are size 0805.

## Mechanical and bought parts, counted in the model

<!-- generated: model -->

| Part                                              | Desk of three modules | Order number                                                                               | Shop                  | PLN net each | Sold from | Where                                                                |
| ------------------------------------------------- | --------------------- | ------------------------------------------------------------------------------------------ | --------------------- | ------------ | --------- | -------------------------------------------------------------------- |
| M3×10 DIN 7991 countersunk                        | 46                    | B3X10/BN20 Bossard, ISO 10642, black steel 10.9                                            | TME                   | 0.10         | 100       | Control module 18, Lever module 24, joints between the modules 4     |
| Rubber foot 3M SJ5306, 9.5×3.8                    | 18                    | SJ5306/CL                                                                                  | TME                   | 0.43         | 96        | Control module 6, Lever module 12                                    |
| Display Waveshare 29318, 3.5 inch, 480 × 320      | 1                     | 29318, 3.5inch Capacitive Touch LCD                                                        | Kamami                | 94.17        |           | Control module 1                                                     |
| M3×10 DIN 912 socket head                         | 14                    | M3X10/D912-A2                                                                              | TME                   | 0.06         | 100       | Brake kit 2, Lever module 4, joints between the modules 8            |
| M3×12 DIN 912 socket head                         | 14                    | M3X12/D912-A4                                                                              | TME                   | 0.10         | 100       | Lever module 14                                                      |
| M3×45 DIN 912 socket head                         | 2                     | M3X45/D912-A2                                                                              | TME                   | 0.17         | 100       | Lever module 2                                                       |
| M8×100 DIN 912, class 8.8                         | 2                     | any brand, 8.8 zinc                                                                        | screw shop            | 1.79         | 2         | Brake kit 1, Lever module 1                                          |
| M8×65 DIN 931 hex bolt                            | 2                     | any brand, 8.8 or 10.9 zinc; not DIN 933, the set screw of the rotor needs the plain shank | Geobolt, 931002008065 | 0.90         |           | Brake kit 1, Lever module 1                                          |
| M3×16 DIN 7991 countersunk                        | 4                     | B3X16/BN20 Bossard, ISO 10642, black steel 10.9                                            | TME                   | 0.10         | 200       | joints between the modules 4                                         |
| M2×6 DIN 912 socket head                          | 44                    | B2X6/BN610                                                                                 | TME                   | 0.17         | 100       | Control module 20, Direction plate 4, Lever module 16, Start plate 4 |
| M3×5 DIN 913 set screw                            | 2                     | B3X5/BN4723                                                                                | TME                   | 0.17         | 100       | Brake kit 1, Lever module 1                                          |
| M3×10 DIN 914 set screw, cone point               | 2                     | B3X10/BN618 Bossard, DIN 914 cone point, A2                                                | TME                   | 0.21         | 10        | Brake kit 1, Lever module 1                                          |
| M4×8 DIN 913 set screw                            | 2                     | B4X8/BN617                                                                                 | TME                   | 0.06         | 100       | Lever module 2                                                       |
| M2 DIN 125 washer                                 | 8                     | any brand, A2                                                                              | screw shop            | 0.02         | 200       | Lever module 8                                                       |
| M3 DIN 125 washer                                 | 34                    | any brand, A2                                                                              | screw shop            | 0.02         | 100       | Lever module 22, joints between the modules 12                       |
| M8 DIN 125 washer                                 | 6                     | any brand, A2                                                                              | screw shop            | 0.07         | 25        | Brake kit 3, Drive kit 1, Lever module 2                             |
| M3 DIN 934 nut                                    | 2                     | M3/D934-A2                                                                                 | TME                   | 0.09         | 100       | Brake kit 1, Lever module 1                                          |
| M3 DIN 985 lock nut                               | 6                     | B3/BN161                                                                                   | TME                   | 0.06         | 100       | Lever module 2, Lock nut M3 DIN985 cheek 4                           |
| M8 DIN 985 lock nut                               | 4                     | M8/D985-A2                                                                                 | TME                   | 0.20         | 100       | Brake kit 2, Lever module 2                                          |
| Heat-set insert M3×5.7, hole 4.0                  | 72                    | Ruthex RX-M3x5.7                                                                           | printer shop          | 0.33         | 100       | Brake kit 2, Control module 22, Lever module 48                      |
| Bearing 608-2RS                                   | 4                     | SKF608-2RSH                                                                                | TME                   | 17.90        |           | Lever module 4                                                       |
| Bearing 623-2Z                                    | 6                     | SKF623-2Z (metal covers, same size)                                                        | TME                   | 18.49        |           | Lever module 6                                                       |
| Disc spring DIN 2093, 16×8.2×0.9                  | 4                     | any brand                                                                                  | screw shop            | 0.37         | 5         | Brake kit 2, Lever module 2                                          |
| Detent spring RS PRO 821-368, 4.63×20             | 4                     | 821-368                                                                                    | RS                    | 2.22         | 10        | Lever module 4                                                       |
| Magnet 6×2.5, diametric, N35H                     | 2                     | Enes MW 6A X 2,5 / N35H                                                                    | Enes                  | 1.87         |           | Brake kit 1, Lever module 1                                          |
| Knob Cliff KM15B, 15 mm, for a knurled 6 mm shaft | 2                     | KM15B                                                                                      | TME                   | 8.72         |           | Control module 2                                                     |
| Micro-B plug with cable, cut (Botland IMP-18217)  | 1                     | IMP-18217                                                                                  | Botland               | 3.17         |           | Cable USB data 1                                                     |

Together 552.95 PLN net with whole packs, without shipping. Rows marked open are not in the sum.

<!-- end: model -->

Eight of the M3×10 screws and eight of the inserts are only for the optional ballast box.

### Small materials

<!-- generated: small -->

| Part                                                                                           | Desk   | Shop    | PLN net | For                                                             |
| ---------------------------------------------------------------------------------------------- | ------ | ------- | ------- | --------------------------------------------------------------- |
| Finished cables, made to order: all eight kinds of `drawings/cable-order.pdf`, see `CABLES.md` | 1 set  | LCSC    | open    | cables, way A                                                   |
| Flat ribbon cable Connfly DS1057-10A282R, 10 wires, 1.27 mm, 28 AWG, roll of 30.5 m            | 1 roll | TME     | 63.68   | both ribbons and the display cable, 0.75 m used, only for way B |
| Heat-shrink tube Cellpack CR4.8/2.4-BK, 4.8 mm black, per 1 m                                  | 2 m    | TME     | 3.92    | the sleeves of all cables                                       |
| Heat-shrink tube Cellpack CR2.4/1.2-BK, 2.4 mm black, per 1 m                                  | 1 m    | TME     | 1.54    | single joints: display cable, USB data cable                    |
| Closed-cell foam tape, 0.5 mm thick, 4 to 5 mm wide, 0.3 m                                     | 1      | open    | open    | between the glass of the display and its plate                  |
| Cable ties HellermannTyton T18R-BK (111-01910), 100 × 2.5 mm, sold from 100                    | 1 pack | TME     | 9.10    | cables, on the bridges of the side walls                        |
| Cyanoacrylate gel BONDICX-GEL/3G (or Loctite 454, LOC-454-3, 25.40)                            | 1      | TME     | 8.96    | the two magnets                                                 |
| Grease, a little, for example silicone or lithium grease                                       | 1      | at hand |         | holds washers and nuts in place while the lever is put together |
| USB cable GOOBAY-73954, USB-C to USB-C, 2 m, USB 2.0, 60 W                                     | 2      | TME     | 34.74   | charger to POWER, computer to DATA                              |
| Raspberry Pi Pico 2 W (a Pico 2 works too, without Wi-Fi)                                      | 1      | at hand |         | main board                                                      |
| Pin header 1×20, 2.54 mm (not needed for a Pico 2 with headers)                                | 2      | open    | open    | legs of the Pico                                                |
| USB-C charger with Power Delivery, 20 V 3 A (60 W or more), for example IKEA SJÖSS 65 W        | 1      | open    | open    | the desk                                                        |
| Wire 26 AWG in ten colours, 5 m each, instead of the finished cables                           | 1 set  | open    | open    | cables, way B only                                              |
| Filament PETG, black, 1 kg                                                                     | 3      | open    | open    | all printed parts and the test pieces                           |
| Filament PETG, a little white, red and yellow                                                  | 1 each | open    | open    | letters and one cap                                             |
| Solder, flux, isopropanol                                                                      | 1 each | open    | open    | switches and encoders                                           |
| Steel balls, 1.2 kg                                                                            | 1      | open    | open    | only for the optional ballast box                               |

Together 160.60 PLN net. Rows marked open are not in the sum.

<!-- end: small -->

- **Shops: TME first.** What TME does not have: one screw shop for M8, washers and disc springs, one shop each for spring, magnet, inserts, Kamami for the display, Botland for the micro-B cable inside the desk.
- Extra costs: shipping, small materials marked open. A crimping tool only for way B in `CABLES.md`.
- Countersunk screws are black steel without plating: wipe them with a little oil against rust.
- Axle: the M8×65 hex bolt (DIN 931) has a plain shank and a thread. Both bearings sit on the plain shank. Do not buy DIN 933 (thread all
  the way): the set screw of the rotor needs the plain shank.
- Disc springs: plain or phosphated, not zinc plated, stacked the same way round in pairs. A pair gives about 2000 N at three quarters of its travel (DIN 2093 table).
- Filament: PETG, black. A little white and red for the letters, yellow for the cap of the T grip. Weights are in the print table of `ASSEMBLY.md`.
