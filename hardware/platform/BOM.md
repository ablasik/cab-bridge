# Parts list

Generated from the project, prices from `parts.json`. Prices are from 2026-12-23 and only show the size of the bill.

One desk = drive lever with direction buttons, control module, brake lever.

## Boards

JLCPCB, 1.6 mm, **black**, 1 oz copper, five pieces of each, one order for every board, all in one parcel.

| Board   | Parts from JLCPCB | Size mm      | Layers | Side of the parts | The desk needs |
| ------- | ----------------- | ------------ | ------ | ----------------- | -------------- |
| `main`  | 110               | 90.0 × 85.5  | 2      | front             | 1              |
| `panel` | 46                | 130.0 × 86.0 | 2      | back              | 1              |
| `knobs` | 9                 | 25.3 × 57.2  | 2      | back              | 1              |
| `lever` | 71                | 80.0 × 56.0  | 4      | front             | 2              |
| `lid`   | 1                 | 77.0 × 20.9  | 2      | back              | 2              |

- **Do not order yet.** The files for the assembly in `pcb/assembly/` and the price still belong to the older boards. They come in the next step.
- **The motor chip TMC9660 is scarce:** 47 pieces at JLCPCB on 2026-12-27. Look at it before you order anything else for the levers.
- **JLCPCB fits two or five pieces, nothing between.** Two are enough for one desk, without a fitted spare of `lever` and `lid`. Three bare boards of each come along.

## Electronics

<!-- generated: boards -->

| Part                                                                                                      | Order number                       | Control module | Lever module, each | Desk | Fitted by JLCPCB as       | Shop   | PLN net | Life cycle            |
| --------------------------------------------------------------------------------------------------------- | ---------------------------------- | -------------- | ------------------ | ---- | ------------------------- | ------ | ------- | --------------------- |
| Linear regulator 3.3 V                                                                                    | AMS AMS1117-3.3                    |                | 1                  | 2    | C6186                     | JLCPCB |         |                       |
| Two N-MOSFET, 40 V, half bridge of the motor                                                              | Alpha Omega AO4882                 |                | 4                  | 8    | C477943                   | JLCPCB |         |                       |
| Ribbon socket, 10 pins                                                                                    | Amphenol T812110A101CEU            | 2              | 1                  | 4    |                           | TME    | 2.94    | in the TME catalogue  |
| Ribbon socket, 16 pins                                                                                    | Amphenol T812116A101CEU            | 2              |                    | 2    |                           | TME    | 1.92    | in the TME catalogue  |
| Ribbon header, 10 pins                                                                                    | Amphenol T821110A1S100CEU          | 2              | 2                  | 6    | C7500615                  | JLCPCB |         |                       |
| Ribbon header, 16 pins                                                                                    | Amphenol T821116A1S100CEU          | 2              |                    | 2    | C7500633                  | JLCPCB |         |                       |
| Motor controller and gate driver                                                                          | Analog Devices TMC9660ATB+T        |                | 1                  | 2    | C46628628                 | JLCPCB |         |                       |
| Resettable fuse 3 A, 24 V                                                                                 | Bel Fuse 0ZCF0300BF2C              | 1              |                    | 1    | C6063387                  | JLCPCB |         |                       |
| Encoder with push, 24 detents, knurled 6 mm shaft of 20 mm                                                | Bourns PEC11R-4220K-S0024          | 2              |                    | 2    | by hand                   | TME    | 7.27    | in the TME catalogue  |
| Coil 33 µH, 1.8 A                                                                                         | Bourns SRN6045TA-330M              |                | 1                  | 2    | C2044311                  | JLCPCB |         |                       |
| Coil 15 µH, 9 A                                                                                           | Bourns SRP1265A-150M               | 2              |                    | 2    | C189912                   | JLCPCB |         |                       |
| USB-C socket                                                                                              | GCT USB4105-GF-A-060               | 2              |                    | 2    | C3025063                  | JLCPCB |         |                       |
| Pin sockets for the Pico, 20 contacts, two per desk                                                       | Harwin M20-7822046                 | 2              |                    | 2    | C7509519, DS1023-1x20SF11 | JLCPCB |         |                       |
| XH header, 4 pins, upright                                                                                | JST B4B-XH-A                       |                | 1                  | 2    | C144395                   | JLCPCB |         |                       |
| PH header, 8 pins, upright                                                                                | JST B8B-PH-K-S                     |                | 1                  | 2    | C157974                   | JLCPCB |         |                       |
| XH header, 8 pins, upright                                                                                | JST B8B-XH-A                       |                | 1                  | 2    | C157972                   | JLCPCB |         |                       |
| PH header, 9 pins, upright                                                                                | JST B9B-PH-K-S                     | 2              |                    | 2    | C157968                   | JLCPCB |         |                       |
| PH housing for a cable                                                                                    | JST PHR-8                          | 1              | 2                  | 5    |                           | TME    | 0.30    |                       |
| PH housing for a cable                                                                                    | JST PHR-9                          | 2              |                    | 2    |                           | LCSC   | 0.14    | C157949, sold from 20 |
| PH header, 8 pins, side entry                                                                             | JST S8B-PH-K-S                     | 1              | 1                  | 3    | C157915                   | JLCPCB |         |                       |
| Crimp contact for the PH housings                                                                         | JST SPH-002T-P0.5S                 | 26             | 16                 | 58   |                           | TME    | 0.12    | in the TME catalogue  |
| Crimp contact for the XH housings                                                                         | JST SXH-001T-P0.6                  |                | 12                 | 24   |                           | TME    | 0.21    | in the TME catalogue  |
| XH housing for a cable                                                                                    | JST XHP-4                          |                | 1                  | 2    |                           | TME    | 0.26    |                       |
| XH housing for a cable                                                                                    | JST XHP-8                          |                | 1                  | 2    |                           | TME    | 0.41    |                       |
| Electrolytic capacitor 100 µF, 35 V                                                                       | KNSCHA RVE100UF35V67RV0072         |                | 1                  | 2    | C2836437                  | JLCPCB |         |                       |
| LED green                                                                                                 | Kento KT-0805G                     | 6              | 2                  | 10   | C2297                     | JLCPCB |         |                       |
| LED yellow                                                                                                | Kento KT-0805Y                     |                | 1                  | 2    | C2296                     | JLCPCB |         |                       |
| Resettable fuse 0.75 A, 33 V                                                                              | Littelfuse 1812L075/33DR           | 2              |                    | 2    | C151170                   | JLCPCB |         |                       |
| Surge clamp 20 V, SMB                                                                                     | Littelfuse SMBJ20A                 | 1              | 1                  | 3    | C151257                   | JLCPCB |         |                       |
| I/O expander                                                                                              | Microchip MCP23017-E/SO            | 1              |                    | 1    | C47023                    | JLCPCB |         |                       |
| Capacitor 1210, 22 µF 25 V                                                                                | Murata GRM32ER71E226KE15L          | 8              |                    | 8    | C21397                    | JLCPCB |         |                       |
| Capacitor 1210, 10 µF 50 V                                                                                | Murata GRM32ER71H106KA12L          | 2              | 3                  | 8    | C77102                    | JLCPCB |         |                       |
| LED red                                                                                                   | NationStar NCD0805R1               |                | 1                  | 2    | C84256                    | JLCPCB |         |                       |
| N-MOSFET of low capacitance, switches a lamp                                                              | Nexperia NX3020NAK                 |                | 3                  | 6    | C551603                   | JLCPCB |         |                       |
| Button 16 mm, black aluminium, blue lit ring, 12 V (TME V16-10R-12B-A)                                    | ONPOW GQ16F-10E/J/B/12V/A          | 1              |                    | 1    | by hand                   | TME    | 24.52   | in the TME catalogue  |
| Button 16 mm, black aluminium, red lit ring, 12 V (TME V16-10R-12R-A)                                     | ONPOW GQ16F-10E/J/R/12V/A          | 1              |                    | 1    | by hand                   | TME    | 23.24   | in the TME catalogue  |
| Button 16 mm, black aluminium, white lit ring, 12 V (TME V16-10R-12W-A, 22.08 from 5 pieces, 23.24 below) | ONPOW GQ16F-10E/J/W/12V/A          | 9              | 3                  | 15   | by hand                   | TME    | 22.08   | in the TME catalogue  |
| Button 16 mm, black aluminium, yellow lit ring, 12 V (TME V16-10R-12Y-A)                                  | ONPOW GQ16F-10E/J/Y/12V/A          | 1              |                    | 1    | by hand                   | TME    | 23.24   | in the TME catalogue  |
| DIP switch, 2 poles                                                                                       | Omron A6T-2104                     |                | 1                  | 2    | by hand                   | TME    | 5.14    | in the TME catalogue  |
| ESD protection of the USB lines                                                                           | ProTek SRV05-4-P-T7                | 1              |                    | 1    | C85364                    | JLCPCB |         |                       |
| ESD protection of the CC lines                                                                            | STMicroelectronics ESDA25L         | 1              |                    | 1    | C95343                    | JLCPCB |         |                       |
| USB Power Delivery controller, QFN-24, comes fitted on the board                                          | STMicroelectronics STUSB4500QTR    | 1              |                    | 1    | C2678061                  | JLCPCB |         |                       |
| Current shunt 50 mΩ                                                                                       | TA-I RLM12FTCMR050                 |                | 4                  | 8    | C912768                   | JLCPCB |         |                       |
| Line receiver for the encoder                                                                             | Texas Instruments AM26LV32EIPWR    |                | 1                  | 2    | C404024                   | JLCPCB |         |                       |
| Step-down converter 3 A, 5 V for the Pico and 12 V for the lamps                                          | Texas Instruments LMR33630ADDAR    | 2              |                    | 2    | C841384                   | JLCPCB |         |                       |
| RS-485 transceiver, 3.3 V                                                                                 | Texas Instruments SN65HVD75DR      | 2              | 1                  | 4    | C57928                    | JLCPCB |         |                       |
| Buffer with wide threshold, clock and data of the display                                                 | Texas Instruments SN74LVC2G17DBVR  | 1              |                    | 1    | C10429                    | JLCPCB |         |                       |
| I/O expander, 8 pins, I²C                                                                                 | Texas Instruments TCA9534APWR      | 1              |                    | 1    | C206010                   | JLCPCB |         |                       |
| Lamp driver, 8 outputs, I²C                                                                               | Texas Instruments TLC59108FIPWR    | 2              |                    | 2    | C2678527                  | JLCPCB |         |                       |
| Current-limited switch, protects the 12 V of the lamps                                                    | Texas Instruments TPS1H200AQDGNRQ1 | 1              |                    | 1    | C2653785                  | JLCPCB |         |                       |
| Electronic fuse of one motor                                                                              | Texas Instruments TPS26625DRCR     |                | 1                  | 2    | C2862873                  | JLCPCB |         |                       |
| P-MOSFET, switches the lamp supply                                                                        | Vishay SI4435DDY-T1-GE3            | 1              |                    | 1    | C10491                    | JLCPCB |         |                       |
| Spring contact, 11 mm working height, USB of the Pico                                                     | Xinyangze YZP0662-20138-01         | 2              |                    | 2    | C7471742                  | JLCPCB |         |                       |
| Schottky diode 3 A, SMB                                                                                   | hongjiacheng SS34B                 | 1              |                    | 1    | C7420366                  | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0603WAF1002T5E                     |                | 1                  | 2    | C25804                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0603WAF1302T5E                     |                | 1                  | 2    | C22797                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0603WAF1303T5E                     |                | 1                  | 2    | C22795                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0603WAF470JT5E                     | 2              |                    | 2    | C23182                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F1001T5E                     | 1              |                    | 1    | C17513                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F1002T5E                     | 12             | 2                  | 16   | C17414                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F1003T5E                     | 4              |                    | 4    | C149504                   | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F1200T5E                     | 2              |                    | 2    | C17437                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F1500T5E                     | 2              |                    | 2    | C17471                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F1501T5E                     | 5              | 3                  | 11   | C4310                     | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F2202T5E                     | 2              |                    | 2    | C17560                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F3002T5E                     | 1              |                    | 1    | C17621                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F3300T5E                     | 16             | 3                  | 22   | C17630                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F3301T5E                     | 16             | 3                  | 22   | C26010                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F4301T5E                     | 1              |                    | 1    | C17667                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F4700T5E                     | 1              |                    | 1    | C17710                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F4701T5E                     | 2              |                    | 2    | C17673                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F4702T5E                     | 1              |                    | 1    | C17713                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F5101T5E                     | 2              |                    | 2    | C27834                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F5602T5E                     | 1              |                    | 1    | C17756                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F6802T5E                     | 1              |                    | 1    | C17801                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F7501T5E                     | 1              |                    | 1    | C17807                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | 0805W8F9101T5E                     | 1              |                    | 1    | C17855                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | CC0603KRX7R9BB104                  | 1              | 3                  | 7    | C14663                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | CC0805KRX7R9BB104                  | 25             | 4                  | 33   | C49678                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | CL10A105KB8NNNC                    |                | 8                  | 16   | C15849                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | CL10A475KO8NNNC                    |                | 2                  | 4    | C19666                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | CL21A106KAYNNNE                    | 4              | 8                  | 20   | C15850                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | CL21A225KBQNNNE                    | 1              |                    | 1    | C377773                   | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | CL21B103KBANNNC                    | 2              |                    | 2    | C1710                     | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | CL21B105KBFNNNE                    | 6              |                    | 6    | C28323                    | JLCPCB |         |                       |
| resistor or capacitor                                                                                     | CL21B224KBFNNNE                    | 2              | 1                  | 4    | C5378                     | JLCPCB |         |                       |

Together 427.02 PLN net for the parts you buy and solder or plug in yourself. What JLCPCB fits is in its own offer. Way B of `CABLES.md` needs the housings, contacts and ribbon sockets as well, 30.72 PLN net. Rows marked open are not in the sums.

<!-- end: boards -->

Buttons: 18 in the desk, 15 white, 1 red (doors close), 1 yellow (CZUWAK/SHP), 1 blue (ETCS). `/A` in the maker's number is the black aluminium body. TME often has only a few white ones, check that first.

Way B of `CABLES.md`: order some more crimp contacts than the table counts, it names the exact need. Way A needs none of them.

## Mechanical and bought parts, counted in the model

<!-- generated: model -->

| Part                                                      | Desk of three modules | Order number                                    | Shop                | PLN net each | Sold from | Where                                                               |
| --------------------------------------------------------- | --------------------- | ----------------------------------------------- | ------------------- | ------------ | --------- | ------------------------------------------------------------------- |
| M3×10 DIN 7991 countersunk                                | 48                    | B3X10/BN20 Bossard, ISO 10642, black steel 10.9 | TME                 | 0.10         | 100       | Control module 18, Lever module 26, joints between the modules 4    |
| Rubber foot 3M SJ5306, 9.5×3.8                            | 18                    | SJ5306/CL                                       | TME                 | 0.43         | 96        | Control module 6, Lever module 12                                   |
| Display Waveshare 29318, 3.5 inch, 480 × 320              | 1                     | 29318, 3.5inch Capacitive Touch LCD             | Kamami              | 94.17        |           | Control module 1                                                    |
| M3×10 DIN 912 socket head                                 | 10                    | M3X10/D912-A2                                   | TME                 | 0.06         | 100       | Lever module 2, joints between the modules 8                        |
| M3×12 DIN 912 socket head                                 | 8                     | M3X12/D912-A4                                   | TME                 | 0.10         | 100       | Lever module 8                                                      |
| M8×100 DIN 912, class 8.8                                 | 2                     | any brand, 8.8 zinc                             | screw shop          | 1.79         | 2         | Brake kit 1, Lever module 1                                         |
| M3×16 DIN 7991 countersunk                                | 4                     | B3X16/BN20 Bossard, ISO 10642, black steel 10.9 | TME                 | 0.10         | 200       | joints between the modules 4                                        |
| M2×6 DIN 912 socket head                                  | 38                    | B2X6/BN610                                      | TME                 | 0.17         | 100       | Control module 22, Direction plate 4, Lever module 8, Start plate 4 |
| M3×10 DIN 914 set screw, cone point                       | 2                     | B3X10/BN618 Bossard, DIN 914 cone point, A2     | TME                 | 0.21         | 10        | Brake kit 1, Lever module 1                                         |
| M3 DIN 125 washer                                         | 28                    | any brand, A2                                   | screw shop          | 0.02         | 100       | Lever module 16, joints between the modules 12                      |
| M8 DIN 125 washer                                         | 4                     | any brand, A2                                   | screw shop          | 0.07         | 25        | Brake kit 2, Lever module 2                                         |
| M3 DIN 934 nut                                            | 2                     | M3/D934-A2                                      | TME                 | 0.09         | 100       | Brake kit 1, Lever module 1                                         |
| M3 DIN 985 lock nut                                       | 4                     | B3/BN161                                        | TME                 | 0.06         | 100       | Lock nut M3 DIN985 cheek 4                                          |
| Heat-set insert M3×5.7, hole 4.0                          | 66                    | Ruthex RX-M3x5.7                                | printer shop        | 0.33         | 100       | Control module 22, Lever module 44                                  |
| Bearing 608-2RS                                           | 4                     | SKF608-2RSH                                     | TME                 | 17.90        |           | Lever module 4                                                      |
| Disc spring DIN 2093, 16×8.2×0.9                          | 4                     | any brand                                       | screw shop          | 0.37         | 5         | Brake kit 2, Lever module 2                                         |
| Knob Cliff KM15B, 15 mm, for a knurled 6 mm shaft         | 2                     | KM15B                                           | TME                 | 8.72         |           | Control module 2                                                    |
| M3×14 DIN 912 socket head                                 | 4                     | M3X14/D912-A2                                   | TME                 | 0.07         | 100       | Lever module 4                                                      |
| M3×40 DIN 912 socket head                                 | 2                     | any brand, A2                                   | screw shop          | open         |           | Lever module 2                                                      |
| M4×5 DIN 913 set screw                                    | 4                     | B4X5/BN24, supplied with most pulleys           | TME                 | 0.12         | 100       | Lever module 4                                                      |
| M6 DIN 125 washer                                         | 2                     | any brand, A2                                   | screw shop          | open         | 25        | Brake kit 1, Lever module 1                                         |
| M6 DIN 985 lock nut                                       | 2                     | M6/D985-A2                                      | TME                 | 0.09         | 100       | Brake kit 1, Lever module 1                                         |
| Shoulder screw ISO 7379, 8×50, M6, class 12.9             | 2                     | 06050737912                                     | Brymorex            | 3.54         |           | Brake kit 1, Lever module 1                                         |
| Spring plunger M5×18, steel, hexagon 1.5 mm               | 2                     | KIPP K0317.05                                   | acc24.pl or kipp.pl | 9.26         |           | Lever module 2                                                      |
| Belt Gates PowerGrip GT3 252-2MGT3-6, closed, 126 teeth   | 2                     | 9400-42179 (Rubix 1160129)                      | Rubix               | 31.05        |           | Lever module 2                                                      |
| Pulley 2GT, 20 teeth, 6 mm belt, 5 mm bore                | 2                     | AMS-18926                                       | Botland             | 6.42         |           | Lever module 2                                                      |
| Stepper motor with encoder StepperOnline 17HS15-1504-ME1K | 2                     | 17HS15-1504-ME1K, warehouse Germany             | stepperonline.pl    | 70.90        |           | Lever module 2                                                      |
| M8 DIN 985 lock nut                                       | 4                     | M8/D985-A2                                      | TME                 | 0.20         | 100       | Brake kit 2, Lever module 2                                         |

Together 637.94 PLN net with whole packs, without shipping. Rows marked open are not in the sum.

<!-- end: model -->

Eight of the M3×10 screws and eight of the inserts are only for the optional ballast box.

### Small materials

<!-- generated: small -->

| Part                                                                                                                                | Desk   | Shop    | PLN net | For                                                                                      |
| ----------------------------------------------------------------------------------------------------------------------------------- | ------ | ------- | ------- | ---------------------------------------------------------------------------------------- |
| Finished cables, made to order: all kinds of `drawings/cable-order.pdf`, see `CABLES.md`                                            | 1 set  | LCSC    | open    | cables, way A                                                                            |
| Flat ribbon cable Connfly DS1057-10A282R, 10 wires, 1.27 mm, 28 AWG, roll of 30.5 m                                                 | 1 roll | TME     | 63.68   | both ribbons to the levers, 0.3 m used, only for way B                                   |
| Flat ribbon cable Connfly DS1057-16A282R, 16 wires, 1.27 mm, 28 AWG, roll of 30.5 m                                                 | 1 roll | TME     | 102.73  | ribbon to the display and the knobs, 0.25 m used, only for way B                         |
| Heat-shrink tube Cellpack CR4.8/2.4-BK, 4.8 mm black, per 1 m                                                                       | 2 m    | TME     | 3.92    | the sleeves of all cables                                                                |
| Heat-shrink tube Cellpack CR2.4/1.2-BK, 2.4 mm black, per 1 m                                                                       | 1 m    | TME     | 1.54    | joints of the display cable, and of the motor leads in way A                             |
| Closed-cell foam tape, 0.5 mm thick, 4 to 5 mm wide, 0.3 m                                                                          | 1      | open    | open    | between the glass of the display and its plate                                           |
| Cable ties HellermannTyton T18R-BK (111-01910), 100 × 2.5 mm, sold from 100                                                         | 1 pack | TME     | 9.10    | ribbons and button cables on the bridges of the side walls, the loops of the motor leads |
| Grease, a little, for example silicone or lithium grease                                                                            | 1      | at hand |         | holds washers and nuts in place while the lever is put together                          |
| USB cable GOOBAY-73954, USB-C to USB-C, 2 m, USB 2.0, 60 W                                                                          | 2      | TME     | 34.74   | charger to POWER, computer to DATA                                                       |
| Raspberry Pi Pico 2 W (a Pico 2 works too, without Wi-Fi)                                                                           | 1      | at hand |         | main board                                                                               |
| Pin header 1×20, 2.54 mm (not needed for a Pico 2 with headers)                                                                     | 2      | open    | open    | legs of the Pico                                                                         |
| USB-C charger with Power Delivery, 20 V and 1.5 A or more (the 20 V must stand in its list of outputs), for example IKEA SJÖSS 65 W | 1      | open    | open    | the desk                                                                                 |
| Wire 26 AWG in ten colours, 5 m each, instead of the finished cables                                                                | 1 set  | open    | open    | cables, way B only                                                                       |
| Filament PETG, black, 1 kg                                                                                                          | 3      | open    | open    | all printed parts and the test pieces                                                    |
| Filament PETG, a little white, red and yellow                                                                                       | 1 each | open    | open    | letters, the cap of the T grip and the ring round CZUWAK                                 |
| Label 70 × 40 mm, polyester film for laser printers, print `drawings/label.pdf` at 100 %                                            | 1      | open    | open    | underside of the control module                                                          |
| Solder, flux, isopropanol                                                                                                           | 1 each | open    | open    | switches and encoders                                                                    |
| Steel balls, 1.2 kg                                                                                                                 | 1      | open    | open    | only for the optional ballast box                                                        |

Together 254.37 PLN net. Rows marked open are not in the sum.

<!-- end: small -->

- **Shops: TME first.** What TME does not have: one screw shop for M8, M6, washers, disc springs and the two M3×40, StepperOnline for the motors (warehouse Germany, no customs), Rubix for the belts, Botland for the pulleys, Brymorex for the axles, KIPP or acc24.pl for the spring plungers, one shop for the inserts, Kamami for the display.
- Extra costs: shipping, small materials marked open. A crimping tool only for way B in `CABLES.md`.
- Countersunk screws are black steel without plating: wipe them with a little oil against rust.
- Axle: a shoulder screw ISO 7379, shoulder 8 × 50 mm, thread M6. Both bearings sit on the shoulder.
- **Motor: only with the `-ME1K` at the end.** That is the one with the encoder of 4000 steps. A used one (`-USED`) is good enough for a trial on the bench, not for the desk. The price is the one shown in the shop.
- Pulley: 20 teeth of 2 mm, bore 5 mm, for a belt 6 mm wide, two set screws in its hub.
- Disc springs: plain or phosphated, not zinc plated, stacked the same way round in pairs. A pair gives about 2000 N at three quarters of its travel (DIN 2093 table).
- Filament: PETG, black. A little white and red for the letters, yellow for the cap of the T grip and the alerter ring. Weights are in the print table of `ASSEMBLY.md`.
- **Computer without USB-C:** any USB-A to USB-C cable that carries data fits DATA as well.

## Marks on the desk

The label under the control module comes from `drawings/label.pdf` (`cad/label.py` writes it).

| Mark                                               | On the label                 | Why                                                                                                                                                                                                                   |
| -------------------------------------------------- | ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Name, serial number, name and address of the maker | yes, address by hand         | the maker of every desk must be known                                                                                                                                                                                 |
| Input: USB-C PD, 20 V ⎓ 1.5 A                      | yes                          | the right charger                                                                                                                                                                                                     |
| Crossed-out bin with the bar                       | yes                          | electrical equipment in the EU carries it. Whoever sells desks must also register as a producer first                                                                                                                 |
| CE                                                 | **not yet**, a place is free | only [after the conformity assessment](https://europa.eu/youreurope/business/product-requirements/labels-markings/ce-marking/index_en.htm) with a signed EU declaration of conformity. Then `label.py --ce` prints it |

The CE marks of the charger, the Pico and other bought parts do not cover the finished desk.
