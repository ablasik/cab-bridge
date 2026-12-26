# Electronics of the desk, checked by calculation

The display cable, the I2C buses and the pins of the Pico. The power board is calculated in `hardware/platform/pcb/src/power_calc.py`. Nothing here is measured.

```bash
cd prototypes/electronics-sim
uv run --no-project --with numpy --with scipy python run.py           # all checks, writes the table below
uv run --no-project --with numpy --with scipy python run.py --check   # the same without writing
```

| File         | Content                                                                                        |
| ------------ | ---------------------------------------------------------------------------------------------- |
| `signals.py` | display cable with every wire and both plugs, I2C capacitance                                  |
| `run.py`     | the pins of the Pico; the table; a self-check of the models against results known without them |

## Weak points, worst first

1. **Crosstalk in the display cable, 0.61 V with the wires side by side as in the plug.** Two limits apply, see below: 0.5 V for a right picture, 0.15 V for what the level shifter guarantees. **Changed on revision 2** of the main board: a flat cable with a second ground wire, and two resistors of 150 ohm, R37 and R38. **On revision 3** the plug J3 has nine contacts in the order of the cable, with ground on both sides of the clock: 0.12 V are left.
2. **Four modules on one side load I2C with up to 580 pF, the standard allows 400 pF.** The sensor switch BSS138P adds up to 57 pF per module to each line while it is off, and up to 185 pF in the one module where it is on: its whole gate charge then hangs on the line. **Changed on revision 2:** Nexperia NX3020NAK as Q1 and Q2 of the node board, at most 23 pF off and 100 pF on. That makes 392 pF, just inside the limit. The same case and pins, only another line in the parts list. The transistor alone does not make 400 kHz possible: with it the edges take up to 325 ns with three modules and 378 ns with four, limit 300 ns. The 100 kHz of the firmware settle that, limit 1000 ns.

## Why the 12 V of the lamps has a switch and not a fuse

U4 of the power board (TPS1H200A) ends a short within a microsecond and tries again about every second. A resettable fuse of 1.1 A lets up to 2.2 A flow for ever, and until it trips the input drops so far that the Pico restarts. Of the chips compared, U4 was the only one with visible legs and good stock at TME and JLCPCB.

## The display cable

All of this is calculated. **[BENCH.md](BENCH.md) is the test that decides it**, before the main board is ordered.

**Does noise after a clock edge matter?** Yes. The ST7796S takes a bit at the rising edge of the clock and wants the data still for 10 ns before and 10 ns after it. The falling edge does no harm, it is 33 ns away at 15 MHz. The rising edge disturbs the data wire just inside those 10 ns, and a slower clock does not change that.

**Which limit is right?** There are two. The TXS0108E guarantees a low at its output only with at most 0.15 V at its input. That is no threshold: the output then stays below 0.55 V, and the ST7796S takes up to 0.9 V as low. So about 0.5 V at the input still arrive as a low. The level at which the shifter starts one of its pulses by mistake is in no document, so a design should stay below 0.15 V.

| Change                                                     | Needs                        | Noise  | Against 0.5 V | Against 0.15 V |
| ---------------------------------------------------------- | ---------------------------- | ------ | ------------- | -------------- |
| none, 2 mA pins                                            | nothing                      | 0.61 V | fails         | fails          |
| CLK twisted with GND, DIN with VCC                         | cable                        | 0.29 V | 42 % left     | fails          |
| **flat cable VCC, GND, CLK, GND, DIN, DC, CS, RST, BL**    | cable                        | 0.18 V | 64 % left     | 21 % over      |
| the same and 150 ohm in CLK and DIN at the Pico, 4 mA pins | main board, two resistors    | 0.14 V | 73 % left     | 8 % left       |
| **the same and a 9 pin plug in the order of the cable**    | main board, plug and housing | 0.12 V | 77 % left     | 22 % left      |

The noise contains the low level itself: the pull-ups of the shifter lift it by 0.03 V with 150 ohm.

- **Cable, exactly:** nine wires of the 10-wire ribbon of the module bus (28 AWG, 1.27 mm) in the order of the table, wire 1 to contact 1 of J3 and so on. At the display the second ground wire joins the first one, as close to the plug as possible, and at most 12 mm of the wires are separated there.
- **Main board, exactly:** two resistors 150 ohm 0805 (Yageo RC0805FR-07150RL) in the nets `TFT_CLK` and `TFT_DIN`, within 10 mm of pins 4 and 5 of A1. The pins stay at their 4 mA, see below. With edges of 1 ns instead of 2 ns the noise is 0.16 V, 5 % above what the shifter guarantees and far below 0.5 V.
- **Firmware only:** nothing more to gain. 2 mA is the weakest setting, and a slower clock has the same edges.
- **The plug:** JST S9B-PH-K-S at JLCPCB, its housing PHR-9 at LCSC. TME has none in stock.
- **Not recommended:** a shorter cable, because the display unit has to lift out. A capacitor or a buffer for slower edges, because the resistors do it with the capacitance that is there. The panel would take 3.3 V directly, but the shifter sits on the bought display board and would have to be soldered out.

### Does the level shifter still switch with 150 ohm?

Yes, with 4 mA pins. The data sheet of the TXS0108E does not forbid a weaker driver. Section 7.3.2 says that its fall times, delays and 60 Mbps are only given for less than 50 ohm. We need 30 Mbps, so the question is what is left of the time. All values with the flat cable, a pin of 50 ohm and edges of 2 ns:

| Resistor              | Noise, limit 0.15 V | Slope, limit 10 ns/V | Clock low / high, at least 15 ns | Data before the clock, at least 10 ns | Pulse over before the next edge | Low level at the display, at most 0.9 V | Worst margin |
| --------------------- | ------------------- | -------------------- | -------------------------------- | ------------------------------------- | ------------------------------- | --------------------------------------- | ------------ |
| 0 ohm                 | 0.30 V              | 0.6 ns/V             | 30.6 / 25.2 ns                   | 24.8 ns                               | 12.1 ns                         | 0.43 V                                  | -99 %        |
| 47 ohm                | 0.21 V              | 2.1 ns/V             | 29.8 / 24.2 ns                   | 23.8 ns                               | 11.0 ns                         | 0.50 V                                  | -37 %        |
| 100 ohm               | 0.16 V              | 2.4 ns/V             | 25.9 / 20.6 ns                   | 20.1 ns                               | 7.2 ns                          | 0.56 V                                  | -6 %         |
| **150 ohm**           | 0.14 V              | 3.9 ns/V             | 21.7 / 16.7 ns                   | 16.2 ns                               | 3.1 ns                          | 0.62 V                                  | **+8 %**     |
| 150 ohm and 2 mA pins | 0.13 V              | 6.9 ns/V             | 13.6 / 12.6 ns                   | 12.0 ns                               | -1.2 ns                         | 0.70 V                                  | -16 %        |

- **Fit 150 ohm and leave the pins at 4 mA**, as `display.cpp` does. 150 ohm and 2 mA together are too slow. Without the resistors 2 mA would be better (`gpio_set_drive_strength` for `TFT_SCK` and `TFT_MOSI`).
- **Thresholds:** no document names the level at which the shifter starts its pulse. The times take the worst level between the two that the data sheet guarantees, 0.15 V and 2.9 V.
- **Low level:** while the input falls, the pull-ups are still 4 kohm. Even if no pulse started, the pass gate alone would bring the display to 0.62 V. After that they are 40 kohm. The display board has no other pull-ups on these lines.
- **Length of the pulse:** the data sheet says about 30 ns in section 7.3.3, but also allows pulses of 10 ns at the input. TI's SCEA044 takes the second value as the longest pulse, and so does the table. If it were 30 ns, it would run into the next edge at 15 MHz with every resistor, also with none.
- **If the picture is bad:** 10 MHz instead of 15 MHz in `display.cpp`, the Pico makes 9.4 MHz of it. The high time then more than doubles. A whole new picture takes 1.6 times as long.

## Settled in the firmware

| Was                                                                                            | Now                                                                                                                                                                                                                      |
| ---------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| display at 37.5 MHz: write cycle of 26.7 ns, the ST7796S wants 66 ns                           | 15 MHz, also for the start-up commands, which the library sends at 25 MHz. Only changed tiles of 16 x 8 pixels are sent: 9.6 ms when two digits of every gauge change, 35 ms when all do, 164 ms for a whole new picture |
| I2C at 400 kHz with more than one module on a side: edges of up to 386 to 559 ns, limit 300 ns | 100 kHz on such a side, limit 1000 ns. Every lever is read each 9.0 ms with four modules on one side, each 13.6 ms with four on both; the report stays at 125 Hz                                                         |
| low level at U1 up to 0.39 V, the STUSB4500 takes 0.35 V                                       | 12 mA pins, 0.15 V                                                                                                                                                                                                       |

Times are calculated from the bits on the wires in `src-firmware/test/test.cpp`, not measured.

## Passed, with a remark

- **Start of the Pico:** all pins start with a weak pull-down, the lamp drivers have pull-downs inside, the backlight stays dark.
- **Back-feeding:** VBUS of the Pico is open and D1 blocks. A computer at the socket of the Pico can push only the leakage of D1 back towards the USB-C socket, at most 0.4 mA at 25 °C by its data sheet.
- **Static discharge:** 8 kV into a contact charge its 100 nF to 15 V. The encoder lines have no such capacitor; their shafts are grounded through the lugs.

## All checks

Limits come from data sheets unless the source says "assumed". "calc" is a formula with worst case values, "sim" the model of the cable, "data sheet" a direct comparison, "proposal" the state after a change from the list above. A negative margin is a fault.

<!-- generated: checks -->

| Check                                                                                                   | Limit      | Worst case | Margin | From       | Source                                    | Note |
| ------------------------------------------------------------------------------------------------------- | ---------- | ---------- | ------ | ---------- | ----------------------------------------- | ---- |
| display, wires in the order of the plug, 2 mA pins: noise, level the shifter guarantees                 | ≤ 0.15 V   | 0.61 V     | -306 % | sim        | TXS0108E 5.3, VIL                         |      |
| I2C left, 4 modules: capacitance                                                                        | ≤ 400 pF   | 585 pF     | -46 %  | calc       | UM10204 table 11                          |      |
| display, wires in the order of the plug, 2 mA pins: noise, level the display takes                      | ≤ 0.5 V    | 0.61 V     | -22 %  | sim        | ST7796S 7.2, VIL; TXS0108E 5.5, VOLA      |      |
| I2C left, 1 module: rise time at 400 kHz                                                                | ≤ 300 ns   | 304 ns     | -1 %   | calc       | UM10204 table 11                          |      |
| display clock: write cycle of the ST7796S                                                               | ≥ 66 ns    | 66.7 ns    | +1 %   | data sheet | ST7796S 7.4.3, TSCYCW                     |      |
| I2C: low level of an MCP23017 at the Pico                                                               | ≤ 0.8 V    | 0.774 V    | +3 %   | calc       | MCP23017 D080; RP2350 VIL                 |      |
| I2C: current of a low level                                                                             | ≤ 3 mA     | 2.9 mA     | +3 %   | calc       | UM10204, 3 mA                             |      |
| display, wires in the order of the plug, 2 mA pins: peak of the clock                                   | ≤ 3.8 V    | 3.47 V     | +9 %   | sim        | TXS0108E 5.1, VCCB + 0.5 V                |      |
| 8 kV on a contact: current into the pin                                                                 | ≤ 50 mA    | 33.6 mA    | +33 %  | calc       | pin clamp, assumed 50 mA for 30 µs        |      |
| 3.3 V of the Pico, eight full modules, all contacts closed                                              | ≤ 300 mA   | 195 mA     | +35 %  | calc       | Pico 2 data sheet, 3V3 pin                |      |
| GP22 floats with the E9 leakage: gate of Q1                                                             | ≤ 0.9 V    | 0.564 V    | +37 %  | calc       | RP2350-E9; BSS138P threshold              |      |
| I2C left, 4 modules: rise time at 100 kHz                                                               | ≤ 1e+03 ns | 564 ns     | +44 %  | calc       | UM10204 table 11                          |      |
| display clock: data rate of its level shifter                                                           | ≤ 60 Mbps  | 30 Mbps    | +50 %  | data sheet | TXS0108E 5.13, 3.3 V to 3.3 V             |      |
| I2C left, 3 modules: rise time at 100 kHz                                                               | ≤ 1e+03 ns | 477 ns     | +52 %  | calc       | UM10204 table 11                          |      |
| I2C: low level of the Pico at U1, 12 mA pins                                                            | ≤ 0.35 V   | 0.151 V    | +57 %  | calc       | STUSB4500 table 22, VIL; RP2350 14.9, VOL |      |
| I2C left, 2 modules: rise time at 100 kHz                                                               | ≤ 1e+03 ns | 391 ns     | +61 %  | calc       | UM10204 table 11                          |      |
| 8 kV on a contact: voltage across its 100 nF                                                            | ≤ 50 V     | 15 V       | +70 %  | calc       | IEC 61000-4-2, 150 pF; capacitor 50 V     |      |
| lamp driver input while the expander resets                                                             | ≤ 0.6 V    | 0.033 V    | +94 %  | calc       | TBD62083A: 33 kohm inside; MCP23017 1 µA  |      |
| display clock: high and low time                                                                        | ≥ 15 ns    | 33.3 ns    | +122 % | data sheet | ST7796S 7.4.3                             |      |
| display, pairs CLK+GND and DIN+VCC, 2 mA pins: peak of the clock                                        | ≤ 3.8 V    | 3.33 V     | +12 %  | proposal   | TXS0108E 5.1, VCCB + 0.5 V                |      |
| display, pairs CLK+GND and DIN+VCC, 2 mA pins: noise, level the display takes                           | ≤ 0.5 V    | 0.29 V     | +42 %  | proposal   | ST7796S 7.2, VIL; TXS0108E 5.5, VOLA      |      |
| display, pairs CLK+GND and DIN+VCC, 2 mA pins: noise, level the shifter guarantees                      | ≤ 0.15 V   | 0.29 V     | -93 %  | proposal   | TXS0108E 5.3, VIL                         |      |
| display, flat cable with GND beside CLK, 2 mA pins: peak of the clock                                   | ≤ 3.8 V    | 3.33 V     | +12 %  | proposal   | TXS0108E 5.1, VCCB + 0.5 V                |      |
| display, flat cable with GND beside CLK, 2 mA pins: noise, level the display takes                      | ≤ 0.5 V    | 0.182 V    | +64 %  | proposal   | ST7796S 7.2, VIL; TXS0108E 5.5, VOLA      |      |
| display, flat cable with GND beside CLK, 2 mA pins: noise, level the shifter guarantees                 | ≤ 0.15 V   | 0.182 V    | -21 %  | proposal   | TXS0108E 5.3, VIL                         |      |
| display, flat cable and 0 ohm at the Pico: peak of the clock                                            | ≤ 3.8 V    | 3.99 V     | -5 %   | proposal   | TXS0108E 5.1, VCCB + 0.5 V                |      |
| display, flat cable and 0 ohm at the Pico: noise, level the display takes                               | ≤ 0.5 V    | 0.293 V    | +41 %  | proposal   | ST7796S 7.2, VIL; TXS0108E 5.5, VOLA      |      |
| display, flat cable and 0 ohm at the Pico: noise, level the shifter guarantees                          | ≤ 0.15 V   | 0.293 V    | -95 %  | proposal   | TXS0108E 5.3, VIL                         |      |
| display, flat cable and 47 ohm at the Pico: peak of the clock                                           | ≤ 3.8 V    | 3.36 V     | +11 %  | proposal   | TXS0108E 5.1, VCCB + 0.5 V                |      |
| display, flat cable and 47 ohm at the Pico: noise, level the display takes                              | ≤ 0.5 V    | 0.206 V    | +59 %  | proposal   | ST7796S 7.2, VIL; TXS0108E 5.5, VOLA      |      |
| display, flat cable and 47 ohm at the Pico: noise, level the shifter guarantees                         | ≤ 0.15 V   | 0.206 V    | -37 %  | proposal   | TXS0108E 5.3, VIL                         |      |
| display, flat cable and 100 ohm at the Pico: peak of the clock                                          | ≤ 3.8 V    | 3.31 V     | +13 %  | proposal   | TXS0108E 5.1, VCCB + 0.5 V                |      |
| display, flat cable and 100 ohm at the Pico: noise, level the display takes                             | ≤ 0.5 V    | 0.16 V     | +68 %  | proposal   | ST7796S 7.2, VIL; TXS0108E 5.5, VOLA      |      |
| display, flat cable and 100 ohm at the Pico: noise, level the shifter guarantees                        | ≤ 0.15 V   | 0.16 V     | -7 %   | proposal   | TXS0108E 5.3, VIL                         |      |
| display, flat cable and 150 ohm at the Pico: peak of the clock                                          | ≤ 3.8 V    | 3.3 V      | +13 %  | proposal   | TXS0108E 5.1, VCCB + 0.5 V                |      |
| display, flat cable and 150 ohm at the Pico: noise, level the display takes                             | ≤ 0.5 V    | 0.139 V    | +72 %  | proposal   | ST7796S 7.2, VIL; TXS0108E 5.5, VOLA      |      |
| display, flat cable and 150 ohm at the Pico: noise, level the shifter guarantees                        | ≤ 0.15 V   | 0.139 V    | +7 %   | proposal   | TXS0108E 5.3, VIL                         |      |
| display, flat cable, 150 ohm and a 9 pin plug in its order: peak of the clock                           | ≤ 3.8 V    | 3.3 V      | +13 %  | proposal   | TXS0108E 5.1, VCCB + 0.5 V                |      |
| display, flat cable, 150 ohm and a 9 pin plug in its order: noise, level the display takes              | ≤ 0.5 V    | 0.116 V    | +77 %  | proposal   | ST7796S 7.2, VIL; TXS0108E 5.5, VOLA      |      |
| display, flat cable, 150 ohm and a 9 pin plug in its order: noise, level the shifter guarantees         | ≤ 0.15 V   | 0.116 V    | +22 %  | proposal   | TXS0108E 5.3, VIL                         |      |
| display, flat cable and 150 ohm at the Pico, edges of 1 ns: noise, level the shifter guarantees         | ≤ 0.15 V   | 0.15 V     | -0 %   | proposal   | TXS0108E 5.3, VIL                         |      |
| display shifter, 0 ohm: slope at its input                                                              | ≤ 10 ns/V  | 0.587 ns/V | +94 %  | proposal   | TXS0108E 5.3                              |      |
| display shifter, 0 ohm: low time of the clock                                                           | ≥ 15 ns    | 30.6 ns    | +104 % | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 0 ohm: high time of the clock                                                          | ≥ 15 ns    | 25.2 ns    | +68 %  | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 0 ohm: data still before the clock                                                     | ≥ 10 ns    | 24.8 ns    | +148 % | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 0 ohm: pulse of 10 ns over before the next edge, share of half a clock                 | ≤ 100 %    | 63.7 %     | +36 %  | proposal   | SCEA044 section 4                         |      |
| display shifter, 0 ohm: low level at the display through the pass gate alone                            | ≤ 0.9 V    | 0.434 V    | +52 %  | proposal   | TXS0108E 7.3; ST7796S 7.2, VIL            |      |
| display shifter, 47 ohm: slope at its input                                                             | ≤ 10 ns/V  | 2.1 ns/V   | +79 %  | proposal   | TXS0108E 5.3                              |      |
| display shifter, 47 ohm: low time of the clock                                                          | ≥ 15 ns    | 29.8 ns    | +98 %  | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 47 ohm: high time of the clock                                                         | ≥ 15 ns    | 24.2 ns    | +61 %  | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 47 ohm: data still before the clock                                                    | ≥ 10 ns    | 23.8 ns    | +138 % | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 47 ohm: pulse of 10 ns over before the next edge, share of half a clock                | ≤ 100 %    | 67.1 %     | +33 %  | proposal   | SCEA044 section 4                         |      |
| display shifter, 47 ohm: low level at the display through the pass gate alone                           | ≤ 0.9 V    | 0.495 V    | +45 %  | proposal   | TXS0108E 7.3; ST7796S 7.2, VIL            |      |
| display shifter, 100 ohm: slope at its input                                                            | ≤ 10 ns/V  | 2.44 ns/V  | +76 %  | proposal   | TXS0108E 5.3                              |      |
| display shifter, 100 ohm: low time of the clock                                                         | ≥ 15 ns    | 25.9 ns    | +72 %  | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 100 ohm: high time of the clock                                                        | ≥ 15 ns    | 20.6 ns    | +37 %  | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 100 ohm: data still before the clock                                                   | ≥ 10 ns    | 20.1 ns    | +101 % | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 100 ohm: pulse of 10 ns over before the next edge, share of half a clock               | ≤ 100 %    | 78.5 %     | +21 %  | proposal   | SCEA044 section 4                         |      |
| display shifter, 100 ohm: low level at the display through the pass gate alone                          | ≤ 0.9 V    | 0.561 V    | +38 %  | proposal   | TXS0108E 7.3; ST7796S 7.2, VIL            |      |
| display shifter, 150 ohm: slope at its input                                                            | ≤ 10 ns/V  | 3.94 ns/V  | +61 %  | proposal   | TXS0108E 5.3                              |      |
| display shifter, 150 ohm: low time of the clock                                                         | ≥ 15 ns    | 21.7 ns    | +44 %  | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 150 ohm: high time of the clock                                                        | ≥ 15 ns    | 16.7 ns    | +11 %  | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 150 ohm: data still before the clock                                                   | ≥ 10 ns    | 16.2 ns    | +62 %  | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 150 ohm: pulse of 10 ns over before the next edge, share of half a clock               | ≤ 100 %    | 90.7 %     | +9 %   | proposal   | SCEA044 section 4                         |      |
| display shifter, 150 ohm: low level at the display through the pass gate alone                          | ≤ 0.9 V    | 0.62 V     | +31 %  | proposal   | TXS0108E 7.3; ST7796S 7.2, VIL            |      |
| display shifter, 150 ohm and 2 mA pins: slope at its input                                              | ≤ 10 ns/V  | 6.91 ns/V  | +31 %  | proposal   | TXS0108E 5.3                              |      |
| display shifter, 150 ohm and 2 mA pins: low time of the clock                                           | ≥ 15 ns    | 13.6 ns    | -9 %   | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 150 ohm and 2 mA pins: high time of the clock                                          | ≥ 15 ns    | 12.6 ns    | -16 %  | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 150 ohm and 2 mA pins: data still before the clock                                     | ≥ 10 ns    | 12 ns      | +20 %  | proposal   | ST7796S 7.4.3                             |      |
| display shifter, 150 ohm and 2 mA pins: pulse of 10 ns over before the next edge, share of half a clock | ≤ 100 %    | 104 %      | -4 %   | proposal   | SCEA044 section 4                         |      |
| display shifter, 150 ohm and 2 mA pins: low level at the display through the pass gate alone            | ≤ 0.9 V    | 0.698 V    | +22 %  | proposal   | TXS0108E 7.3; ST7796S 7.2, VIL            |      |
| I2C left, 1 module with NX3020NAK: capacitance                                                          | ≤ 400 pF   | 231 pF     | +42 %  | proposal   | UM10204 table 11                          |      |
| I2C left, 1 module with NX3020NAK: rise time at 400 kHz                                                 | ≤ 300 ns   | 223 ns     | +26 %  | proposal   | UM10204 table 11                          |      |
| I2C left, 4 modules with NX3020NAK: capacitance                                                         | ≤ 400 pF   | 398 pF     | +1 %   | proposal   | UM10204 table 11                          |      |
| I2C left, 4 modules with NX3020NAK: rise time at 100 kHz                                                | ≤ 1e+03 ns | 383 ns     | +62 %  | proposal   | UM10204 table 11                          |      |

<!-- end: checks -->

## Assumed, not from a data sheet

- 20 mA per lamp (value of the project; ONPOW gives none) and 0.25 A at 5 V for the Pico, the display and the modules.
- 10 pF per chip on I2C, 1 pF per 10 mm of track, 50 pF/m for loose wires. The ribbon is calculated: 44 pF/m.
- The gate charge at 4.5 V divided by 4.5 V as capacitance of a sensor switch that is on. It is an upper bound.
- 500 ohm for the pass gate of the TXS0108E, the upper end of its data sheet.
- 50 ohm for a pin at 4 mA and 120 ohm at 2 mA; edges of 2 ns; wires in the order of the plug 2 mm apart, 12 mm of separated wires at each plug of the display cable, 1.25 mm pitch at the display.

Not covered: radiated interference.

## Data sheets used

STUSB4500 DS12499 rev 8, TXS0108E SCES642L, ST7796S, RP2350 and Pico 2 data sheets, BSS138P, NX3020NAK, TI SCEA044 (TXS translators), TBD62083A, MCP23017, AS5600, UM10204, schematic of the Waveshare 3.5inch Capacitive Touch LCD.
