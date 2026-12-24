# Vehicle profiles against the SimRail wiki

Checked on Dec 24, 2026 against the official SimRail wiki (public, no sign-in needed).

## Result

- The wiki's [vehicle list](https://wiki.simrail.eu/en/Vehicles/Poland/Overview) has 11 vehicles with an
  [MQTT page](https://wiki.simrail.eu/en/MQTT/fields). Every one has a desk profile in `profiles/`. None is missing.
- The wiki changelog's last vehicle entry is the EU07-001 livery of the 4E (Feb to Aug 2026), so no new
  vehicle came after the profiles were written. The pages match `docs/SIMRAIL-MQTT-FIELDS.md` field by field, except for rows
  the wiki itself marks "not documented — verify" (EP08, Impuls 2); the doc shows those as "unverified on the wiki".
- The steam locomotive [Ty2](https://wiki.simrail.eu/en/Vehicles/Poland/Trains/Steam-locomotive/Ty2) is in the base game, but
  the wiki has no MQTT page for it ("work in progress"). Without fields there is no profile.
- Wagons are not driven; they have no profile.
- Fixed: the ČD 163 profile had no radiostop. It now has a confirmed "Radiostop" control on
  `physics_input_163/radio_radiostop` (0 released, 1 pressed, both documented), with Polish text.
- Added `src/lib/profiles.test.ts` (runs in `pnpm test:ui`). For every shipped profile it checks that each topic is on the
  wiki page of that vehicle and that every value the profile sends is allowed there. It reads
  `docs/simrail-mqtt-fields.json`, a copy of the wiki tables. It also checks the Polish text of every label.
  All profiles pass. A value without a source must be listed in the test and here.

## Documented, in the profile, unknown

`✔` documented and in the profile. `○` documented with values, not in the profile. `◌` the wiki lists a field but gives no
values, so the profile cannot use it. `–` the vehicle's wiki page lists none (unknown). Matching is by field-name keywords,
so read it as a guide; the exact lists are in the JSON.

| Vehicle (wiki page)                                                 | Power handle | Train brake | Local brake | Direction | Horn | Sanding | Pantograph | Main switch | SHP / CA | Radio | Lights | Wipers | Cab activation | ETCS | Speed | Brake pipe | Brake cylinder | Main tank |
| ------------------------------------------------------------------- | ------------ | ----------- | ----------- | --------- | ---- | ------- | ---------- | ----------- | -------- | ----- | ------ | ------ | -------------- | ---- | ----- | ---------- | -------------- | --------- |
| [EU07 / EP07](https://wiki.simrail.eu/en/MQTT/Trains/4E)            | ✔            | ✔           | ✔           | ✔         | ✔    | ✔       | ✔          | ✔           | ✔        | ✔     | ✔      | ✔      | ✔              | ✔    | ✔     | ✔          | ✔              | ✔         |
| [EP08](https://wiki.simrail.eu/en/MQTT/Trains/102E)                 | ✔            | ✔           | ✔           | ✔         | ✔    | ✔       | ✔          | ✔           | ✔        | ◌     | ✔      | ✔      | ✔              | –    | –     | ✔          | ✔              | ✔         |
| [ČD 163](https://wiki.simrail.eu/en/MQTT/Trains/71E)                | ✔            | ✔           | ✔           | ✔         | ✔    | ✔       | ✔          | ✔           | ✔        | ✔     | ✔      | –      | ✔              | –    | ✔     | ✔          | –              | ✔         |
| [ET22](https://wiki.simrail.eu/en/MQTT/Trains/201E)                 | ✔            | ✔           | ✔           | ✔         | ✔    | ✔       | ✔          | ✔           | ✔        | –     | ✔      | ✔      | ✔              | –    | –     | ✔          | ✔              | ✔         |
| [ET25 Dragon 2](https://wiki.simrail.eu/en/MQTT/Trains/Dragon2)     | ✔            | ✔           | ✔           | ✔         | ✔    | ✔       | ✔          | ✔           | ✔        | ✔     | ✔      | ✔      | ✔              | ✔    | –     | ✔          | ✔              | ✔         |
| [E186 / EU43 Traxx](https://wiki.simrail.eu/en/MQTT/Trains/Traxx)   | ✔            | ✔           | ✔           | ✔         | ✔    | ✔       | ✔          | ✔           | ✔        | –     | ✔      | ✔      | ✔              | –    | –     | ✔          | ✔              | –         |
| [BR 285 Traxx DE](https://wiki.simrail.eu/en/MQTT/Trains/TraxxDE)   | ✔            | ✔           | ✔           | ✔         | ✔    | ✔       | ✔          | ✔           | ✔        | ✔     | ✔      | ✔      | ✔              | –    | –     | ✔          | ✔              | –         |
| [ED250 Pendolino](https://wiki.simrail.eu/en/MQTT/Trains/Pendolino) | ✔            | ✔           | –           | ✔         | ✔    | ✔       | ✔          | ✔           | ✔        | ○     | ✔      | ✔      | ✔              | ✔    | –     | ✔          | ✔              | ✔         |
| [EN57 / EN71](https://wiki.simrail.eu/en/MQTT/Trains/Kibel)         | ✔            | ✔           | –           | ✔         | ✔    | –       | ✔          | ✔           | ✔        | ✔     | ✔      | ✔      | ✔              | –    | –     | ✔          | ✔              | ✔         |
| [EN76 / EN96 Elf](https://wiki.simrail.eu/en/MQTT/Trains/Elf)       | ✔            | ✔           | –           | ✔         | ✔    | ✔       | ✔          | ✔           | ✔        | ◌     | ✔      | ✔      | ✔              | –    | –     | ✔          | ✔              | ✔         |
| [36WEd Impuls 2](https://wiki.simrail.eu/en/MQTT/Trains/Impuls2)    | ✔            | ✔           | –           | ✔         | ✔    | ✔       | ✔          | ✔           | ✔        | –     | ✔      | ✔      | ✔              | ✔    | –     | ✔          | –              | ✔         |

Gaps that are not a choice of the desk but missing in the wiki:

- **Speed**: only the EU07 (`velocity`, `hasler_speed`) and ČD 163 (`speedometer`) have a speed output.
- **ETCS**: outputs exist only on the EU07, Dragon 2, ED250 and Impuls 2 pages; the `/fields` page says only "output only".
- **Radio**: `/fields` says the panel is "often universal" but the ET22, E186 and Impuls 2 pages list no radio input.
- **Local brake**: ED250, EN57, Elf and Impuls 2 pages have none.

## Open points of the task

| Point          | Wiki says                                     | Profile does                  |
| -------------- | --------------------------------------------- | ----------------------------- |
| BR 285 horn    | 1 low, 2 high, 3 both; no value for released  | sends 1 or 2, releases with 0 |
| ED250 horn     | 1 low, 2 high, 3 both; no value for released  | sends 1 or 2, releases with 0 |
| BR 285 sanding | -1 automatic, 1 manual; no value for released | sends 1, releases with 0      |
| ED250 sanding  | -1 disabled, 1 enabled                        | sends 1, releases with -1     |

The E186 page, same family as BR 285, does give 0 for released horn and 0 = neutral for sanding, so 0 is likely right. It
is a guess from a sibling page and not documented, so the test lists the three zero values as undocumented and fails when the wiki
documents them or a new one appears.

## What somebody has to try in the game

1. BR 285 and ED250: let go of the horn (0) and of the BR 285 sanding (0). Does the sound stop, does sanding stay off?
2. BR 285 sanding: does 1 behave as manual sanding without latching, and is -1 (automatic) worth a button?
3. ČD 163: the new Radiostop control. Does 1 then 0 raise a radiostop and does the lamp follow?
4. EP08 radio and radiostop fields: the wiki marks them "verify". Are they real? They are not in the profile.
5. Impuls 2 `half_train_off` and `mirrors_close`: the wiki marks them "verify". Not in the profile.
6. Elf: many inputs have no values on the wiki (`speed_ctrl_rq`, `cabin_light`, `dashboard_light`, the radio fields,
   `emergency_pantographs`). Read them with `request_topics` while using the cab and note the values.
7. Pantographs on the desk ("Pantographs up" / "Pantographs down"). Before Dec 24, 2026 "Panto Raise" wrote only the rear
   pantograph (EU07, EP08, ET22, Dragon 2, ED250, Elf: `pantograph_back_rq` = 1; ČD 163: `pantograph` = 2 "raise back";
   EN57: front only) while "Panto Lower" wrote -1 to both (ČD 163: 0 "lower pantographs"; EN57: `all_down_rq`). Lowering always
   worked; raising never touched the front one. Raise now writes 1 to both (ČD 163: 3 "raise both"; EN57 adds `pantograph_rear_up_rq`).
   Try: lower, then raise: are both pantographs up and does lower bring both down? Does a second raise do nothing harmful?
   If the game refuses both up (or it is unwanted), raise only the rear one again.
8. A speed output for every vehicle without one (see above): `request_topics` with the prefix `trainset` may show it.

## What the test cannot see

Checked by changing copies of the profiles (topic, value, direction, lamp, label) one mistake at a time:
the test caught every wrong topic, value out of range, input topic read by a lamp or gauge, output topic written by a
button, missing Polish text, and swapped forward / neutral / reverse values on the direction buttons.
It still misses:

- A label put on the wrong position of a lever (`stepLabels` reversed, `stepValues` rotated), unless the value falls outside the
  documented set. The labels of all 11 vehicles were compared with the wiki by reading on Dec 24, 2026: no mismatch found.
- A swapped value on any other pair (on and off of a switch, two cab positions, two lamps' topics).
- Another valid field of the same vehicle in place of the right one.
- The `inverted` flag, lamp thresholds, gauge ranges and zones, hardware indexes.
- Values the wiki gives in words only, such as "Any higher value".

Raise / lower pairs (pantographs) are checked: both buttons must act on the same topics, and each value must be the one the
wiki names "raise" or "lower". EN57 is the one exception, since the wiki has an "all pantographs lower" button.

## Not read

- The SimRail forum and Discord: reading them was not tried, since they need a sign-in tonight. Anything only said
  there is missing here.
- The game itself, so nothing above was run against SimRail.
- ED250 `disable_radiostop` is documented (-1 / 1) but left out on purpose: it switches a safety function off.
