# Power board, revision 2: a short of the 12 V does no harm

**An older power board, kept for its comparison of current limits.** The present one takes 20 V only and has no step-up converter: `hardware/platform/pcb/src/boards.py`, `power_calc.py`. Nothing is measured, no board of this revision exists.

**Decision:** a switch with a current limit, U4 = Texas Instruments TPS1H200AQDGNRQ1, stands between the step-up converter and the plug. It limits the lamps to 0.54 to 0.75 A, then switches off and tries again about every second. Outline, holes and all connectors are where they were.

## The finding holds

The step-up converter U3 cannot switch its output off: the input flows through L2 and D2 into a short, whatever U3 does (TPS61175 data sheet, 7.3.3, limits only its own transistor).

- With 4.5 A from the charger (assumed: 150 % of 3 A) D2 reaches 199 °C with the highest forward voltage and about 156 °C with the typical one. The limit is 150 °C, so the answer is the same.
- F1 does not save it. It trips above 5.2 A at 23 °C, which the study used. At 50 °C this falls to about 3.85 A (74 %, Bel 0ZCF), and a current just below it still heats D2 to 171 °C.
- The dangerous range is a short of about 0.7 to 2.4 ohm at 9 V: the input stays high enough to keep the Pico and Q2 on, so nothing ends it in time. Below that the input collapses, the Pico stops and Q2 opens; then the Pico starts and it begins again.

## Comparison

Prices and stock: TME (net, one piece) and JLCPCB, read on 2026-12-24.

|                              | Resettable fuse                            | Switch with current limit               | eFuse                     | eFuse in SO8             | Another converter                        |
| ---------------------------- | ------------------------------------------ | --------------------------------------- | ------------------------- | ------------------------ | ---------------------------------------- |
| Part                         | Bel 0ZCG0110BF2B                           | **TI TPS1H200A-Q1**                     | TI TPS259573              | TI TPS25921A             | TI TPS61178                              |
| Limit                        | trips above 2.2 A at 23 °C, 1.7 A at 50 °C | 0.64 A, ±15 % by data sheet             | 0.5 to 4 A, about ±6 %    | 0.4 to 1.6 A, about ±6 % | hiccup after a short                     |
| Holds at 50 °C (0.48 A used) | 0.85 A                                     | 0.54 A                                  | set by a resistor         | set by a resistor        | -                                        |
| Time                         | up to 3 s at 4.5 A, never below 2.2 A      | below 1 µs into a dead short            | 5 µs                      | not read                 | not read                                 |
| Drop with 24 lamps, at most  | 0.10 V                                     | 0.19 V                                  | 0.03 V                    | 0.06 V                   | -                                        |
| Heat, 24 lamps               | 0.05 W                                     | 0.09 W                                  | 0.01 W                    | 0.03 W                   | -                                        |
| Space and legs               | 4.5 × 3.2 mm, easy                         | 3 × 3 mm, visible legs, pad below as U3 | 2 × 2 mm, no visible legs | 5 × 4 mm, visible legs   | 3 × 3.5 mm, no visible legs, new layout  |
| TME                          | 1.03 PLN, 7290 pieces                      | 10.39 PLN, 4975 pieces                  | 4.88 PLN, 187 pieces      | 4.82 PLN, **none**       | not read, the shop refused more requests |
| JLCPCB                       | C3760730, 613 pieces                       | C2653785, 9467 pieces, 1.99 USD         | C2155735, 3 pieces        | C189199, 5023 pieces     | C127918, 2413 pieces, 1.32 USD           |

### The fuse would protect D2 and the tracks, but not the desk

`short.py` in `../electronics-sim` holds every current up to 4.5 A as long as the slowest fuse allows: five times its average curve, because its table allows 0.5 s at 8 A where the curve shows 0.1 s.

- D2 reaches at most 111 °C (just below the trip current, where the fuse never acts), a 0.5 mm track gets at most 58 K warmer. Both pass.
- Up to 2.2 A may flow for ever. The contacts of the plug stand 2 A with thicker wire than ours.
- Until it trips the input drops: with a dead short to 1.8 V, so the Pico restarts. Its data sheet warns against repeated faults, and its resistance grows after a trip.

### Why this switch

- It is the only chip of the list with visible legs and good stock at TME and JLCPCB. TME marks it "hard to get", as it does U2 and U3 of this board. TI lists it as active.
- It ends a dead short before the input notices it, and it needs neither the Pico nor a new wire.
- It costs 9 PLN more than the fuse and 0.1 V more of the lamp voltage.
- Another converter means a new coil, a new control loop and a chip without visible legs, for the same result.

## What changed on the board

- New: **U4**, **R14** 3.3 kΩ and **R16** 56 kΩ in parallel for the limit, **R15** 100 kΩ for the new attempts (data sheet, figure 6-9). The resistors are values the board already uses.
- New net `BOOST12` from D2 to U4, with C7, C8 and R9. `+12V` is only the part behind U4: pin 4 of J2.
- Copper areas for both nets, so no thin track carries the lamps.
- Print on the board: `DragonBridge power r2`.

R14 and R16 give 0.8 V × 2500 / (3.3 kΩ ∥ 56 kΩ) = 0.64 A. 24 lamps at 20 mA need 0.48 A.

One attempt of U4 lasts 40 ms, or less when it gets too hot: it stops at 60 K between its transistor and its logic or at 175 °C (data sheet, 6.3.5.4). If it is off for heat just when the 40 ms end, the next attempt follows without the pause of a second (6.3.2.3). The heat of D2 and of the tracks is therefore calculated as if the limit lasted for ever.

### No room at a weak 5 V 3 A port

The 5 V converter U2 stops between 3.3 and 3.9 V, typically at 3.6 V (TPS54302 data sheet, 5.5). Worst case: 4.75 V at the port, a cable of 0.25 ohm, U4 at its highest limit and the step-up converter at 85 % as in the other sums. The time domain model gives 3.92 V, because it loses only 4 % in the converter; the lower value counts.

| R14 and R16 set | Lowest limit, room over 24 lamps | Highest limit | Input at 85 % |
| --------------- | -------------------------------- | ------------- | ------------- |
| **0.64 A**      | 0.54 A, 13 %                     | 0.75 A        | 3.87 V        |
| 0.62 A          | 0.52 A, 9 %                      | 0.72 A        | 3.91 V        |
| 0.60 A          | 0.51 A, 5 %                      | 0.70 A        | 3.94 V        |
| 0.58 A          | 0.49 A, 2 %                      | 0.67 A        | 3.97 V        |

**The values stay.** The ±15 % of U4 are wider than the room between the lamps and the port, so a lower limit only moves the problem to the lamps, which are used every day. If it goes wrong, the Pico restarts and nothing is harmed. With a typical U2 (3.6 V), or a cable of 0.15 ohm (4.21 V), the desk keeps running. Only a chip with a tighter limit would give room on both sides; the TPS25921A may, but TME has none. The bench test is step 11 of the [first power-up](../../hardware/platform/WIRING.md#first-power-up).

## U1: no holes in the pad that a machine solders

JLCPCB places U1. Revision 1 had four open 0.4 mm holes in the pad under it, below a full layer of paste: solder runs into such holes. Of all six boards this was the only case, U3 and U4 are soldered by hand.

| Way                                       | Fits the rules of JLCPCB without a paid step                                                                                          | Verdict    |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- | ---------- |
| **Vias outside the pad**                  | yes: normal vias of 0.4 mm under solder mask                                                                                          | **chosen** |
| Smaller vias in the pad, closed with mask | no: vias filled with mask must stay 0.35 mm from openings and have none of their own; in a pad only epoxy or copper, a paid step here | no         |
| Paste in windows round the holes          | yes, but the holes stay open in the same copper, so solder can still reach them                                                       | no         |

- The data sheet of the STUSB4500 (DS12499, figure 12) shows a plain pad without holes and asks only that it is connected to ground. It is, by four tracks to pins 6, 10, 12 and 13, and the vias stand outside the legs.
- The paste is 2.1 × 2.1 mm on a pad of 2.6 × 2.6 mm (65 %): without holes a full layer has nowhere to go and would lift the chip.
- **Heat:** the chip needs at most 0.21 mA. The most it can turn into heat is 0.11 W, for a moment, while it discharges the input through R2 from 21 V. At 100 K/W (assumed, the data sheet says 37 K/W) that is 12 K.
- Rules read on 2026-12-24: [capabilities](https://jlcpcb.com/capabilities/pcb-capabilities), [via covering](https://jlcpcb.com/help/article/pcb-via-covering).

## A short with revision 1, with the fuse and with U4

9 V charger at its upper limit, 24 lamps lit, 50 °C in the housing. "D2" is the temperature if the state lasts.

| Short    | A, revision 1 | VBUS  | D2 °C | A, fuse before it trips | VBUS  | A, U4 | VBUS  | D2 °C |
| -------- | ------------- | ----- | ----- | ----------------------- | ----- | ----- | ----- | ----- |
| 0.05 ohm | 4.5           | 0.9 V | 199   | 4.5                     | 1.8 V | 0.75  | 9.1 V | 71    |
| 0.5 ohm  | 4.5           | 2.9 V | 199   | 4.5                     | 3.8 V | 0.75  | 9.1 V | 71    |
| 1 ohm    | 4.5           | 5.2 V | 199   | 4.5                     | 6.1 V | 0.75  | 9.1 V | 71    |
| 2 ohm    | 3.8           | 8.3 V | 171   | 3.5                     | 8.4 V | 0.75  | 9.1 V | 71    |
| 4 ohm    | 2.1           | 8.8 V | 107   | 2.0                     | 8.9 V | 0.75  | 9.1 V | 71    |

From `short.py`:

```bash
cd prototypes/electronics-sim
uv run --no-project --with numpy --with scipy python short.py
```

Revision 1 and the fuse are a sum of resistances, U4 is the time domain model of `power.py`. Both agree on a 2 ohm short of revision 1 (self-check in `run.py`).

## Checks

Run without a window, with the scripts in `hardware/platform/pcb/src`, seed 77:

| Check                                                      | Result                                                       |
| ---------------------------------------------------------- | ------------------------------------------------------------ |
| `check.sh`: electrical and design rules of PCBCraft        | 0 errors, 0 warnings each                                    |
| `check.sh`: independent read-back of the Gerber files      | 197 pads, 98 holes, none missing, nothing open or joined     |
| `verify.py`: clearances                                    | 0 faults                                                     |
| `jlc.py`: holes at pads of parts a machine places          | none closer than 0.2 mm; the script refuses the former board |
| `spacing.py`                                               | no joints too close, no part under another                   |
| Compared with revision 1: outline, holes, plugs, old parts | same places                                                  |
| Narrowest copper, read from the Gerber file                | 0.76 mm before U4, 0.32 mm at its leg to the plug            |
| `docs.py --check`                                          | passes                                                       |

Before the change the same scripts gave the saved routes of revision 1 again (seed 82), so the tools work as they did.

## Before the main board is ordered

**Test the display cable on the bench before the main board is ordered.** The noise passes by 8 % only and the high time of the clock by 11 %, and both rest on assumed values: 50 ohm for a pin of the Pico and edges of 2 ns. With edges of 1 ns the noise is 0.16 V, over the guaranteed level. The test needs a Pico, the display, the flat cable of `CABLES.md` and two loose resistors of 150 ohm close to GP2 and GP3, see [BENCH.md](../electronics-sim/BENCH.md). If the picture has errors, try 10 MHz. The node board does not wait for this.

## Left open

- The current of a real lamp is assumed (20 mA). If 24 lamps take more than 0.5 A, U4 may switch them off: measure one lamp before the board is ordered.
- At a 5 V 3 A port with a long cable a short can restart the Pico, see above. Only the bench test decides.
- At a 5 V 1.5 A port a short still pulls the port down and the Pico restarts, because 0.75 A at 12 V takes about 2.4 A at 5 V (power balance, not simulated). Nothing overheats.
- A short of C7 or C8 themselves lies before U4 and is not limited.
- The limit is guaranteed only with 2.5 V or more across U4. For a slight overload the data sheet gives no numbers.
- The Pico does not learn of a short: the fault pin of U4 is open, because the plug has no free contact.
