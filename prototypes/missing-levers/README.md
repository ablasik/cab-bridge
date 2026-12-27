# Missing levers: Dragon train brake, local brake, Dragon cruise control, EN57

What is known about the levers whose feel is not written yet (S11 to S13 in `src-firmware/firmware/feels.h`), each fact with its source. What no source gives is marked **GUESS**. "Away" is away from the driver; lever angle 0 is the middle, negative angles are away, positive towards the driver.

These levers need no parts of their own: the motor makes the feel, so a new lever is a line in `feels.h`, a grip and a plate.

`python3 -B chain.py` sends the positions below through the real `lever.h` and `AxisMapping::output_value` (with `cargo test`) and checks the value the game gets.

| Lever                  | Positions (away to the driver)                                         | Hold / spring back                                                                              | Grip    | New plate                                    |
| ---------------------- | ---------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- | ------- | -------------------------------------------- |
| Dragon train brake     | fill, decrease, maintain, increase, emergency                          | maintain and emergency hold; fill, decrease, increase spring back (GUESS for fill and decrease) | G2 ball | N10                                          |
| Dragon local brake     | release, decrease, maintain, increase, full brake                      | release, maintain, full hold; decrease and increase spring back (GUESS, copied from the Traxx)  | G1 cone | N11 (shared with Traxx and Elf, own legends) |
| Dragon cruise control  | Vmax, Vmin, OFF (seen in the cab); 120 to 0 km/h between is GUESS      | stepless wedge, OFF holds (the stepless wedge is inferred)                                      | G2 ball | N9                                           |
| EN57 master controller | 6, 5, 4, 3, 2, 1, 0 = Biii, Bii, Bi, R, S, P, 0 (Steam guide)          | all hold (GUESS)                                                                                | G3 T    | N12                                          |
| EN57 brake valve       | release EP, drive EP, drive, brake EP, drive PN, hold PN, brake PN, EB | release EP springs back to drive EP (the game, Steam guide), the other seven hold               | G2 ball | N13                                          |

## Dragon 2 (ET25): train brake

- **Values:** `main_brake` 0 high flow, 1 decrease brake force, 2 maintain, 3 increase, 4 emergency: [SimRail wiki](https://wiki.simrail.eu/en/MQTT/Trains/Dragon2). The profile `profiles/dragon2-desk.json` has six steps, because it is made for the lever S10 of the Impuls 2.
- **Name in the cab:** "Commande du frein indirect", in the middle of the desk next to the AFB lever and the drive/brake switch: [SimRail wiki FR](https://simrail-wiki.fr/fr/Trains/ET25). The pneumatic brake is Knorr-Bremse: [transportszynowy.pl](https://www.transportszynowy.pl/Kolej/e6acta-d).
- **Direction:** a guide says to release by holding the pneumatic brake switch forward, the most forward setting charges the pipe faster: [Steam guide](https://steamcommunity.com/sharedfiles/filedetails/?id=3038535766). So fill is away from the driver, as on the Traxx. The cold-start text says to hold the brake in "reduce braking force" until the force is 0 %: [SimRail wiki CZ](https://wiki.simrail.cz/Electric_locomotive_ET25).
- **Hold and spring back:** no source for the Dragon itself. The wiki says its drive and control are similar to the Traxx MS2 ([SimRail wiki FR](https://simrail-wiki.fr/fr/Trains/ET25)) and the Dragon fields are the Traxx service brake fields without "drive". On the Traxx the game shows fill, decrease and increase springing back and maintain and emergency holding: [handle picture](https://wiki.simrail.cz/subdom/wiki/images/8/88/Descriptions_of_Handles_for_TRAXX.png) on [the Traxx page](https://wiki.simrail.cz/Electric_locomotive_E186_Traxx), seen in the picture. **GUESS:** the Dragon copies that. Fill has no neighbour that holds (the Traxx has "drive" next to it), so it springs back through decrease to maintain.
- **Angles:** −40°, −20°, 0°, +20°, +40° (**GUESS**, as everywhere: no source gives a travel in degrees). Fill and emergency at the ends, the other three evenly between them.
- **Grip:** G2 ball. The game cab picture ([ET25 wiki, numbered buttons](https://wiki.simrail.cz/subdom/wiki/images/8/8b/et25_tlacitka2.jpg)) shows the service brake (35) as a tall slim stem with a rounded oval black knob in a curved slot with about five marks, near G2 (seen in the picture, size not known).
- **Plate N10:** from away: FILL (or the symbol), decrease, maintain, increase, EB (red). Legends on the desk of the game: fill, decrease, maintain, increase, emergency.

## Dragon 2 (ET25) and Traxx: local brake

- **Dragon values:** `local_brake` 0 released (stable position), 1 decrease, 2 maintain, 3 increase, 4 full braking: [SimRail wiki](https://wiki.simrail.eu/en/MQTT/Trains/Dragon2). The desk has a "Levier de frein direct" on the right: [SimRail wiki FR](https://simrail-wiki.fr/fr/Trains/ET25).
- **Traxx (seen in the game picture):** release holds at the end away from the driver, decrease and increase spring back to maintain, maintain holds, full brake holds at the other end: [handle picture](https://wiki.simrail.cz/subdom/wiki/images/8/88/Descriptions_of_Handles_for_TRAXX.png). The Traxx field text calls decrease "unstable": [SimRail wiki](https://wiki.simrail.eu/en/MQTT/Trains/Traxx). The MaSzyna code agrees ("less and more spring back to const"): [MaSzyna PR 1004](https://github.com/MaSzyna-EU07/maszyna/pull/1004), which cites the driver's manual and gives no angles.
- **Dragon: GUESS** that it is the same lever as the Traxx (same values, same desk family).
- **Elf:** LEVERS.md already says the two next to the middle spring back; that is the same pattern.
- **Grip:** G1 cone. In the same cab picture ([wiki](https://wiki.simrail.cz/subdom/wiki/images/8/8b/et25_tlacitka2.jpg), number 8) the local brake is a short stick in a ribbed rubber boot with a black cylindrical flat-topped knob, the nearest of our grips is the cone (seen in the picture, size not known). Dragon and Traxx use different knobs, the segment is the same.
- **Plate N11:** release, decrease, maintain, increase, full brake. Dragon, Traxx and Elf use different legends (Elf: "Luzowanie", −, x, +, full brake symbol, "Hamowanie"), the segment is the same.

## Dragon 2 (ET25): cruise control

- **Name in the cab:** "Commande de l'AFB (régulateur automatique de vitesse)": [SimRail wiki FR](https://simrail-wiki.fr/fr/Trains/ET25); "Cruise control handle" in [SimRail wiki CZ](https://wiki.simrail.cz/Electric_locomotive_ET25). A guide says to push the AFB/cruise control lever to the wanted speed and that the maximum AFB speed is seen on the display: [Steam guide](https://steamcommunity.com/sharedfiles/filedetails/?id=3038535766).
- **Value:** `speed_ctrl` −1 disabled, 0 to 120 (the wiki: "0–120 = 0%–100% given force"): [SimRail wiki](https://wiki.simrail.eu/en/MQTT/Trains/Dragon2). The Dragon's top speed is 120 km/h ([SimRail wiki CZ](https://wiki.simrail.cz/Electric_locomotive_ET25)), so km/h is a **guess**, only the percentage is stated. It is continuous: a stepless lever. No source states springs.
- **Different from the Traxx:** the Traxx cruise control has steps (disabled, decrease, maintain, increase, Vmax); the Dragon field is a number.
- **Grip:** G2 ball. In the cab picture ([wiki](https://wiki.simrail.cz/subdom/wiki/images/8/8b/et25_tlacitka2.jpg), number 28) the cruise control is a short stem with a ball-like faceted knob in a short curved slot with small legends (too small to read); legends "Vmax, Vmin, OFF" seen in the cab give the order away to the driver: Vmax, Vmin, OFF.
- **Plate N9:** Vmax away, Vmin, OFF at the driver end; ticks every 20 km/h from 0 to 120 are a guess (the wiki says 0 to 120 is 0 to 100 % of given force, so km/h is a guess too).

## EN57 / EN71

### Master controller (nastawnik jazdy)

- **Values:** `main_controller` 0 to 6, integers: [SimRail wiki](https://wiki.simrail.eu/en/MQTT/Trains/Kibel).
- **Real positions:** the lever controller has 0, "przetok" (P), series, parallel and three shunt positions: [transportszynowy.pl, 14WE](https://www.transportszynowy.pl/Kolej/14webudowa) (the page is about the modernised 14WE). The Steam guide ([guide 3157249257](https://steamcommunity.com/sharedfiles/filedetails/?id=3157249257), a comment in it) names all seven: 0 off, P start-up (shunt) position, S series, R parallel, Bi, Bii, Biii shunt 1 to 3 (weak field), and the game controller notches up by itself and goes down only by returning to a lower position.
- **Direction controller:** a separate switch, "w tył", off, 0, forward 1, forward 2 (14WE page above). It is on the desk already as TYŁ / 0 / PRZÓD.
- **Hold:** every position holds (**GUESS**: no source says a position springs back; the guide says the lever goes back only if you move it).
- **Angles:** the calibration goes to the hard stops at ±40°, and the game gets the notch from where the lever stands between them. Notches +30° to −30° every 10° gave the game 0, 1, 2, 3, 3, 4, 5 (`chain.py`, real `lever.h` and the real `en57-desk` profile: the last notch is short of the stop). So the last notch is at the stop: 0 at +30°, then every 70/6 = 11.67° to −40° (**GUESS**, angles).
- **Grip:** G3 T, the drive grip of the desk. The real handle is a lever ("dźwigienkowy"); size not found.
- **Plate N12:** 0, P, S, R, Bi, Bii, Biii (Steam guide).

### Brake valve (Oerlikon FVel6)

- **Values:** `main_brake` 0 releasing EP, 1 driving EP, 2 driving, 3 braking EP, 4 driving PN, 5 maintain PN, 5.6 braking PN, 6 emergency, 7 disabled: [SimRail wiki](https://wiki.simrail.eu/en/MQTT/Trains/Kibel). The profile `profiles/en57-desk.json` has eight steps in this order.
- **Real valve:** positions I release EP, II drive EP, III brake EP, IV drive/release PN, V cut-off PN, VI brake PN gradual and emergency, VII off; EP release and EP brake have a single step, the driver moves the lever between I and II or III and IV to grade them, and brakes by turning counter-clockwise: [Wikipedia PL, Oerlikon FVel6](https://pl.wikipedia.org/wiki/Oerlikon_FVel6). The valve shaft is vertical and the lever turns in a horizontal plane, unlike our vertical lever (same page: "wałek pionowy zakończony jest dźwignią").
- **Game:** the guide says to move the service brake to the highest position (releasing EP) and let it go back to driving EP, and that moving it down from driving EP to braking EP applies force the longer you hold it: [Steam guide](https://steamcommunity.com/sharedfiles/filedetails/?id=3157249257). So **release EP springs back to drive EP** (documented for the game); braking EP is not documented as springing back (the force grows while the lever is held there). The real lever is not described.
- **Open:** how the game's "2 driving" fits the real order I to VII (the real valve has no position between drive EP and brake EP). The profile keeps the order of the values; the plate must follow the profile.
- **Grip:** G2 ball, as the other brakes (real handle not found).
- **Plate N13:** REL EP, DRIVE EP, DRIVE, BRAKE EP, DRIVE PN, HOLD PN, BRAKE PN, EB (red), from away to the driver.

## Open questions for the owner

1. EN57 brake valve: does brake EP also spring back in the game? The model holds it; a second ramp needs more than 80°.
2. Dragon cruise control: is it stepless and is km/h the scale? A 20 s video of the cab is enough. The "off below" option is in the app (`offBelow`).
3. Grips: G2 ball (service brake, cruise control) and G1 cone (local brake) are picks from one picture, not measured.
4. FS on S10: keep the hold (feels like a train-brake handle held in fill) or make it spring back as on the Traxx.
