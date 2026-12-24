# SimRail MQTT Reference

Source: the official SimRail wiki, [Introduction](https://wiki.simrail.eu/en/MQTT/Introduction)
and [Fields](https://wiki.simrail.eu/en/MQTT/fields), read on Dec 22, 2026.
The tables list field names and values only; the linked pages have the descriptions.
A blank value means the wiki gives no values.
`docs/simrail-mqtt-fields.json` holds the same tables as data; `src/lib/profiles.test.ts` checks every profile against it.

## Connection

- The player turns MQTT on in the game: Control options, External input. A change
  needs a session restart.
- The broker is part of the game, on fixed port 1883, with no authentication. It runs
  only during a session, not in the main menu or the depot, so a client must keep
  trying to connect.
- Any MQTT v3 client library should work.
- The broker caches states and resends to a known client ID after a reconnect.

## Payloads

| Direction         | Format                                                                 |
| ----------------- | ---------------------------------------------------------------------- |
| SimRail to client | First byte is the type: `0x01` float (5 bytes in total), `0x02` string |
| Client to SimRail | The raw value without a type byte, nearly always a float               |

The wiki does not give the byte order. The bridge written by a SimRail developer uses
[little-endian](https://github.com/Bartlomiej-Skwara/Simrail-MQTT-Arduino-Bridge/blob/HEAD/docs/TECHNICAL.md).

## Topics

- A topic is `{category}/{field}`. The wiki prints categories in mixed case; the game uses
  lowercase, e.g. `physics_input_general/main_brake` (seen in the bridge above).
- `physics_input_*` topics are written by the client, `physics_output_*` and `trainset/*` are read.
- `trainset/name` and `trainset/vehicle_designation` identify the vehicle.
- To discover topics, subscribe to `request_topics_response`, then publish to
  `request_topics` with payload `all` or a topic prefix. The answer is JSON with each
  topic, its type and last value. `all` can be large, so prefer a prefix.

## Differences between vehicles

The same field can mean different things, so mappings belong to a vehicle profile:

- `drive_handle` is a notch 0 to 43 on EU07/EP08, a continuous -1 to 1 on Dragon 2 and
  Impuls, 0 to 1 on ED250, and a set of positions (increase, hold, decrease) on Traxx and Elf.
- ČD 163, ET22 and EN57 use `main_controller` instead.
- `main_brake` has a different position list on almost every vehicle. On Elf it is the local brake.
- Neutral in `direction_rq` is 2 on most vehicles, but 0 on BR 285 and Elf.
- Released buttons are -1 on some vehicles and 0 on others.

## Radio

Radio panel (most vehicles) and radio box (EU07, EN57), in `Physics_Input_General`:

| Field                  | Panel                             | Box                               |
| ---------------------- | --------------------------------- | --------------------------------- |
| `radiostop_rq`         |                                   |                                   |
| `radio_enable_set`     | 0 = default; -1 = off; 1 = on     | -1 = off; 1 = on                  |
| `radio_selective_call` | 0 = default; 1 = ZEW 1; 3 = ZEW 3 | 0 = default; 1 = ZEW 1; 3 = ZEW 3 |
| `radio_channel_set`    | 0 = default; -1 = down; 1 = up    | channel 1 to 10                   |
| `radio_volume_set`     |                                   | 0 to 5                            |

Outputs: `radio_on_lamp` (`Physics_Output_General`), `radio_channel` (`Trainset`).

## ETCS

Output only: `is_ready` and `is_active` (1 = yes; -1 = no), `level`, `mode`. The wiki does
not name their category; find it with `request_topics`.

## EU07 / EP07 (4E)

Source: <https://wiki.simrail.eu/en/MQTT/Trains/4E>

### Physics_Input_EU07

| Field                              | Values                                 |
| ---------------------------------- | -------------------------------------- |
| `anti_slipping_brake_rq`           | -1 = button relased, 1 = button presed |
| `brake_regime`                     | 0 = G, 1 = P, 2 = R                    |
| `ca_lights_intensity`              | 0 - 1 = 0% - 100% of brightness        |
| `general_lights`                   | 0 = off; 1 = on                        |
| `compressor_rq`                    | -1 = disabled, 1 = enabled             |
| `converter_rq`                     | -1 = disabled, 1 = enabled             |
| `endsignal_individual_fl`          | -128 = disabled, 128 = enabled         |
| `endsignal_individual_fr`          | -2 = disabled, 2 = enabled             |
| `endsignal_individual_rl`          | -65536 = disabled, 65536 = enabled     |
| `endsignal_individual_rr`          | -1024 = disabled, 1024 = enabled       |
| `headlight_individual_fl`          | -128 = disabled, 128 = enabled         |
| `headlight_individual_fr`          | -2 = disabled, 2 = enabled             |
| `headlight_individual_ft`          | -16 = disabled, 16 = enabled           |
| `headlight_individual_rl`          | -65536 = disabled, 65536 = enabled     |
| `headlight_individual_rr`          | -1024 = disabled, 1024 = enabled       |
| `headlight_individual_rt`          | -8192 = disabled, 8192 = enabled       |
| `manual_brake_1`                   | 0 = Released                           |
| `heating_rq`                       | -1 = disabled, 1 = enabled             |
| `open_contactors_rq`               | -1 = button relased, 1 = button presed |
| `shp_lights_intensity`             | 0 - 1 = 0% - 100% of brightness        |
| `shunting_compensation_rq`         | -1 = disabled, 1 = enabled             |
| `signal_lights_intensity`          | 0 - 1 = 0% - 100% of brightness        |
| `unlock_and_release_rq`            | -1 = button relased, 1 = button presed |
| `unlock_overloaded_compressors_rq` | -1 = button relased, 1 = button presed |
| `unlock_overloaded_converters_rq`  | -1 = button relased, 1 = button presed |
| `unlock_overloaded_motors_rq`      | -1 = button relased, 1 = button presed |
| `wiper`                            | 0 = disabled, 1, 2, 3 = selected speed |
| `wiper2`                           | 0 = disabled, 1, 2, 3 = selected speed |

### Physics_Input_General

| Field                        | Values                                                                                                                               |
| ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `active_cab`                 | -1 = cabin B, 0 = disabled, 1 = cabin A                                                                                              |
| `battery_rq`                 | -1 = Disable; 1 = Activate                                                                                                           |
| `brake_releaser`             | 0 = disabled, 1 = release                                                                                                            |
| `cabin_light`                |                                                                                                                                      |
| `cabin_light_b`              |                                                                                                                                      |
| `direction_rq`               | -1 = reverse, 1 = forward, 2 = neutral                                                                                               |
| `drive_handle`               | 0-43, integers values (as float)                                                                                                     |
| `etcs_ack_button`            | -1 = button released, 1 = button pressed                                                                                             |
| `etcs_isolation_rq`          | -1 = unisolate, 1 = isolate                                                                                                          |
| `horn_signal`                | 1 = low tone; 2 = high tone; 0 = Default position*                                                                                   |
| `instrument_light`           | 0 = disabled, 1 = enabled                                                                                                            |
| `instrument_light_intensity` | 0 - 1 = 0% - 100% of brightness                                                                                                      |
| `local_brake`                | 0-1 = 0-100% of braking force                                                                                                        |
| `lights_power`               | 0 = disabled; 1 = Enabled                                                                                                            |
| `main_brake`                 | 0 = disabled; 1 = fill; 2 = driving; 3 = initial; 4...6 = full service (3.4bar); 7 = re-application (2.8 bar); 8 = emergency braking |
| `main_switch`                | -1 = disabled, 1 = enabled                                                                                                           |
| `pantograph_back_rq`         | -1 = lower, 1 = raise                                                                                                                |
| `pantograph_front_rq`        | -1 = lower, 1 = raise                                                                                                                |
| `sanding_button`             | 0 = disabled, 1 = enabled                                                                                                            |
| `secondary_handle`           | Int values as float: 0-6                                                                                                             |
| `security_system_button`     | -1 = button released, 1 = button pressed                                                                                             |
| `washer`                     | 0 = disabled, 1 = enabled                                                                                                            |

### Physics_Output_EU07

| Field                          | Values                                                                    |
| ------------------------------ | ------------------------------------------------------------------------- |
| `alerter_state`                | 0 = disabled; More than 0 = enabled (includes lights intensivity factor)  |
| `battery_current`              | A                                                                         |
| `battery_voltage`              | V                                                                         |
| `brake_cylinder1_pressure`     | bar                                                                       |
| `brake_cylinder2_pressure`     | bar                                                                       |
| `circuit_breaker_lamp`         | 0 = disabled, more than 0 = enabled (includes lights intensivity factor)  |
| `compressor1_status`           | 0 = disabled, 1 = enabled                                                 |
| `compressor2_status`           | 0 = disabled, 1 = enabled                                                 |
| `drive_direction`              | -1 = reverse, 1 = forward, 2 = neutral                                    |
| `ground_relay_lamp`            | 0 = disabled, more than 0 = enabled (includes lights intensivity factor)  |
| `hasler_coil_1_down`           | 0 = SHP blinking when driving in cabin B, 1 = driving in cabin B          |
| `hasler_coil_1_up`             | 0 = SHP blinking when driving in cabin A, 1 = driving in cabin A          |
| `hasler_coil_2_down`           | 0 = not braking, 1 = braking                                              |
| `hasler_coil_2_up`             | 0 = CA not blinking, 1 = CA blinking                                      |
| `hasler_coil_3`                | 0 = driving without power consumption, 1 = Driving with power consumption |
| `hasler_speed`                 | km/h                                                                      |
| `heating_lamp`                 | 0 = disabled, more than 0 = enabled (includes lights intensivity factor)  |
| `high_current_lamp`            | 0 = disabled, more than 0 = enabled (includes lights intensivity factor)  |
| `line_contactors_lamp`         | 0 = disabled, more than 0 = enabled (includes lights intensivity factor)  |
| `main_circuit_breaker_status`  | 0 = disabled, 0.75 = ready, 1 = enabled                                   |
| `motor12_current`              | A                                                                         |
| `motor34_current`              | A                                                                         |
| `odometer`                     | m                                                                         |
| `overload_compressors_lamp`    | 0 = disabled, more than 0 = enabled (includes lights intensivity factor)  |
| `overload_converters_lamp`     | 0 = disabled, more than 0 = enabled (includes lights intensivity factor)  |
| `overload_motors_lamp`         | 0 = disabled, more than 0 = enabled (includes lights intensivity factor)  |
| `pantograph_compressor_status` | 0 = disabled, 1 = enabled                                                 |
| `pipe_pressure`                | bar                                                                       |
| `resistors_lamp`               | 0 = disabled, more than 0 = enabled (includes lights intensivity factor)  |
| `shp_state`                    | 0 = disabled, more than 0 = enabled (includes lights intensivity factor)  |
| `slipping_lamp`                | 0 = disabled, more than 0 = enabled (includes lights intensivity factor)  |
| `supply_pressure`              | bar                                                                       |
| `supply_voltage`               | V                                                                         |
| `velocity`                     | km/h                                                                      |
| `ventilators_lamp`             | 0 = disabled, more than 0 = enabled (includes lights intensivity factor)  |

### Physics_Output_General

| Field                           | Values                                                                                                                                        |
| ------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| `actual_cabin`                  | 0 = Default cabin A; 1 = Cabin B                                                                                                              |
| `date_day`                      |                                                                                                                                               |
| `date_month`                    |                                                                                                                                               |
| `date_year`                     |                                                                                                                                               |
| `etcs_ack_light`                | 0 = No; 1 = Yes                                                                                                                               |
| `etcs_ack_requested`            | 0 = No; 1 = Yes                                                                                                                               |
| `etcs_level`                    | 0 = N0; 1 = N1; 2 = N2; 3 = N3; 4 = NTC; 5 = Unknown                                                                                          |
| `etcs_mode`                     | 0 = FS; 1 = LS; 2 = OS; 3 = SR; 4 = SH; 5 = UN; 6 = PS; 7 = SL; 8 = SB; 9 = TR; 10 = PT; 11 = SF; 12 = IS; 13 = NP; 14 = NL; 15 = SN; 16 = RV |
| `passengers_counter`            |                                                                                                                                               |
| `passengers_multipler`          |                                                                                                                                               |
| `security_system_ca_disabled`   | 0 = Not disabled; 1 = Disabled                                                                                                                |
| `security_system_etcs_disabled` | 0 = Not disabled; 1 = Disabled                                                                                                                |
| `security_system_shp_disabled`  | 0 = Not disabled; 1 = Disabled                                                                                                                |
| `security_system_sifa_disabled` | 0 = Not disabled; 1 = Disabled                                                                                                                |
| `time_hours`                    |                                                                                                                                               |
| `time_minutes`                  |                                                                                                                                               |
| `time_seconds`                  |                                                                                                                                               |
| `weather_humidity`              |                                                                                                                                               |
| `weather_temp`                  |                                                                                                                                               |

## EP08 (102E)

Source: <https://wiki.simrail.eu/en/MQTT/Trains/102E>

### Physics_Input_EU07

| Field                              | Values                                   |
| ---------------------------------- | ---------------------------------------- |
| `anti_slipping_brake_rq`           | -1 = button released; 1 = button pressed |
| `brake_regime`                     | 0 = G; 1 = P; 2 = R                      |
| `ca_lights_intensity`              | 0–1 = 0%–100% of brightness              |
| `compressor_rq`                    | -1 = disabled; 1 = enabled               |
| `converter_rq`                     | -1 = disabled; 1 = enabled               |
| `endsignal_individual_fl`          | -128 = disabled; 128 = enabled           |
| `endsignal_individual_fr`          | -2 = disabled; 2 = enabled               |
| `endsignal_individual_rl`          | -65536 = disabled; 65536 = enabled       |
| `endsignal_individual_rr`          | -1024 = disabled; 1024 = enabled         |
| `general_lights`                   | 0 = off; 1 = on                          |
| `headlight_individual_fl`          | -128 = disabled; 128 = enabled           |
| `headlight_individual_fr`          | -2 = disabled; 2 = enabled               |
| `headlight_individual_ft`          | -16 = disabled; 16 = enabled             |
| `headlight_individual_rl`          | -65536 = disabled; 65536 = enabled       |
| `headlight_individual_rr`          | -1024 = disabled; 1024 = enabled         |
| `headlight_individual_rt`          | -8192 = disabled; 8192 = enabled         |
| `heating_rq`                       | -1 = disabled; 1 = enabled               |
| `high_current_rq`                  | (unverified on the wiki)                 |
| `manual_brake_1`                   | 0 = released; 1 = engaged                |
| `open_contactors_rq`               | -1 = button released; 1 = button pressed |
| `shp_lights_intensity`             | 0–1 = 0%–100% of brightness              |
| `shunting_compensation_rq`         | -1 = disabled; 1 = enabled               |
| `signal_lights_intensity`          | 0–1 = 0%–100% of brightness              |
| `unlock_and_release_rq`            | -1 = button released; 1 = button pressed |
| `unlock_overloaded_compressors_rq` | -1 = button released; 1 = button pressed |
| `unlock_overloaded_converters_rq`  | -1 = button released; 1 = button pressed |
| `unlock_overloaded_motors_rq`      | -1 = button released; 1 = button pressed |
| `wiper`                            | 0 = disabled; 1, 2, 3 = selected speed   |
| `wiper2`                           | 0 = disabled; 1, 2, 3 = selected speed   |

### Physics_Input_General

| Field                        | Values                                                                                                                              |
| ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `active_cab`                 | -1 = cabin B; 0 = disabled; 1 = cabin A                                                                                             |
| `battery_rq`                 | -1 = disable; 1 = activate                                                                                                          |
| `cabin_light`                |                                                                                                                                     |
| `cabin_light_b`              |                                                                                                                                     |
| `direction_rq`               | -1 = reverse; 1 = forward; 2 = neutral                                                                                              |
| `drive_handle`               | 0–43 = integer values (as float)                                                                                                    |
| `horn_signal`                | 1 = low tone; 2 = high tone; 0 = default position                                                                                   |
| `instrument_light`           | 0 = disabled; 1 = enabled                                                                                                           |
| `instrument_light_intensity` | 0–1 = 0%–100% of brightness                                                                                                         |
| `lights_power`               | 0 = disabled; 1 = enabled                                                                                                           |
| `local_brake`                | 0–1 = 0%–100% of braking force                                                                                                      |
| `main_brake`                 | 0 = disabled; 1 = fill; 2 = driving; 3 = initial; 4–6 = full service (3.4 bar); 7 = re-application (2.8 bar); 8 = emergency braking |
| `main_switch`                | -1 = disabled; 1 = enabled                                                                                                          |
| `pantograph_back_rq`         | -1 = lower; 1 = raise                                                                                                               |
| `pantograph_front_rq`        | -1 = lower; 1 = raise                                                                                                               |
| `radio_channel_set`          | (unverified on the wiki)                                                                                                            |
| `radio_enable_set`           | (unverified on the wiki)                                                                                                            |
| `radio_selective_call`       | (unverified on the wiki)                                                                                                            |
| `radio_volume_set`           | (unverified on the wiki)                                                                                                            |
| `radiostop_rq`               | 0 = disabled; 1 = enabled (verify)                                                                                                  |
| `sanding_button`             | 0 = disabled; 1 = enabled                                                                                                           |
| `secondary_handle`           | Int values as float: 0–6                                                                                                            |
| `security_system_button`     | -1 = button released; 1 = button pressed                                                                                            |
| `washer`                     | 0 = disabled; 1 = enabled                                                                                                           |

### Physics_Output_General

| Field              | Values                                                               |
| ------------------ | -------------------------------------------------------------------- |
| `cab_light`        | 0–1 = 0%–100% of intensity (verify — not in the provided data table) |
| `instrument_light` | 0–1 = 0%–100% of intensity (verify — not in the provided data table) |
| `radio_on_lamp`    | 0 = disabled; 1 = enabled                                            |

### Physics_Output_EU07

| Field                       | Values                                                                 |
| --------------------------- | ---------------------------------------------------------------------- |
| `battery_current`           | A                                                                      |
| `battery_voltage`           | V                                                                      |
| `brake_cylinder1_pressure`  | bar                                                                    |
| `circuit_breaker_lamp`      | 0 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `ground_relay_lamp`         | 0 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `heating_lamp`              | 0 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `high_current_lamp`         | 0 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `line_contactors_lamp`      | 0 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `motor12_current`           | A                                                                      |
| `motor34_current`           | A                                                                      |
| `overload_compressors_lamp` | 0 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `overload_converters_lamp`  | 0 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `overload_motors_lamp`      | 0 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `pipe_pressure`             | bar                                                                    |
| `resistors_lamp`            | 0 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `slipping_lamp`             | 0 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `supply_pressure`           | bar                                                                    |
| `supply_voltage`            | V                                                                      |
| `ventilators_lamp`          | 0 = disabled; more than 0 = enabled (includes lights intensity factor) |

## ČD 163 (71E)

Source: <https://wiki.simrail.eu/en/MQTT/Trains/71E>

### Physics_Input_163

| Field                                | Values                                                                                                                                                                   |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `alerter_l`                          | -1 = released; 1 = pressed                                                                                                                                               |
| `alerter_r`                          | -1 = released; 1 = pressed                                                                                                                                               |
| `battery_breaker`                    | -1 = disabled; 1 = enabled                                                                                                                                               |
| `battery_switch`                     | 0 = disabled; 1 = enabled                                                                                                                                                |
| `cabin_activation`                   | 0 = deactivate; 1 = activate                                                                                                                                             |
| `cabin_light`                        | 0 = disabled; 1 = TL; 2 = PL                                                                                                                                             |
| `compressor1`                        | 0 = disabled; 1 = automatic; 2 = manual; -1 = small compressor                                                                                                           |
| `compressor2`                        | 0 = disabled; 1 = automatic; 2 = manual                                                                                                                                  |
| `control_mode`                       | 0 = manual; 1 = automatic; 2 = test                                                                                                                                      |
| `coupler_switch`                     | 0 = None; 1 = Front; 2 = Back                                                                                                                                            |
| `dashboard_light_l`                  | -1 = disabled; 1 = enabled                                                                                                                                               |
| `dashboard_light_r`                  | -1 = disabled; 1 = enabled                                                                                                                                               |
| `decrease_shunting_power_button`     | 0 = released; 1 = pressed                                                                                                                                                |
| `defrosting`                         | 0 = windscreen heating disabled; 1–3 = heating modes                                                                                                                     |
| `dim_headlights`                     | 0 = disabled; 1 = enabled                                                                                                                                                |
| `dim_top_headlights`                 | 0 = disabled; 1 = enabled                                                                                                                                                |
| `direction_controller`               | 1 = forward; 0 = neutral; -1 = reverse                                                                                                                                   |
| `disruption_of_protection`           | 0 = released; 1 = pressed                                                                                                                                                |
| `driving_mode`                       | 0 = parking; 1 = coast; 2 = drive; 3 = start                                                                                                                             |
| `driving_through_speed_limit_button` | 0 = released; 1 = pressed                                                                                                                                                |
| `ed_brake`                           | 0 = increase electrodynamic braking force (moves to 1 when released); 1 = maintain braking force; 2 = decrease electrodynamic braking force (moves to 1 when released)   |
| `emergency_drive`                    | 0 = drive; 1 = emergency drive; 2 = excitation current; 3 = rotor current; Bug: overlaps with 2 switches in the cabin                                                    |
| `frequency_switch`                   | 0 = 50 Hz; 1 = 75 Hz                                                                                                                                                     |
| `grounding_disconnector`             | 0 = disabled; 1 = front; 2 = back; 3 = both                                                                                                                              |
| `headlight_individual_fl`            | 0 = disabled; 1 = white; 2 = red                                                                                                                                         |
| `headlight_individual_fr`            | 0 = disabled; 1 = white; 2 = red                                                                                                                                         |
| `headlight_individual_rl`            | 0 = disabled; 1 = white; 2 = red                                                                                                                                         |
| `headlight_individual_rr`            | 0 = disabled; 1 = white; 2 = red                                                                                                                                         |
| `horn_l`                             | 0 = released; 1 = pressed                                                                                                                                                |
| `horn_pedal`                         | 0 = released; 1 = pressed                                                                                                                                                |
| `horn_r`                             | 0 = released; 1 = pressed                                                                                                                                                |
| `increase_shunting_power_button`     | 0 = released; 1 = pressed                                                                                                                                                |
| `init_main_switch_rq`                | 0 = default position; 1 = close main switch (returns to 0 after release)                                                                                                 |
| `instrument_light`                   | 0 = disabled; 1 = TL; 2 = PL                                                                                                                                             |
| `local_brake`                        | 0.0–1.0 where 0 = no braking, 1.0 = fully engaged local brake                                                                                                            |
| `main_brake`                         | 0 = fill; 1 = assimilation; 2 = disabled; 3 = release (moves to 4 when released); 4 = driving/maintaining; 5 = braking (moves to 4 when released); 6 = emergency braking |
| `main_controller`                    | 0 = quick power increase; 1 = increase power (moves to 2 when released); 2 = maintain power; 3 = decrease power (moves to 2 when released); 4 = quick power decrease     |
| `motors_disabled`                    | 0 = J; 1 = PM I; 2 = PM II                                                                                                                                               |
| `open_main_switch_rq`                | -1 = released; 1 = pressed                                                                                                                                               |
| `pantograph`                         | 0 = lower pantographs; 1 = raise front pantograph; 2 = raise back pantograph; 3 = raise both                                                                             |
| `pantograph_air_valve_back`          |                                                                                                                                                                          |
| `pantograph_air_valve_front`         |                                                                                                                                                                          |
| `power_supply_switch`                | -1 = disabled; 1 = enabled                                                                                                                                               |
| `power_supply_switch_breaker`        | 0 = off position; 1 = on position                                                                                                                                        |
| `radio_0`                            | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_1`                            | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_2`                            | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_3`                            | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_4`                            | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_5`                            | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_6`                            | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_7`                            | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_8`                            | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_9`                            | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_down`                         | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_enter`                        | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_f`                            | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_f1`                           | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_f2`                           | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_f3`                           | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_f4`                           | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_f5`                           | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_f6`                           | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_f7`                           | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_f8`                           | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_f9`                           | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_hash`                         | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_left`                         | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_null`                         | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_onoff`                        | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_radiostop`                    | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_right`                        | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_simplex`                      | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_system`                       | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_tab`                          | 0 = released; 1 = pressed                                                                                                                                                |
| `radio_up`                           | 0 = released; 1 = pressed                                                                                                                                                |
| `relative_power_switch`              | 1–12 = 12 positions                                                                                                                                                      |
| `release_brakes`                     | 0 = released; 1 = pressed (returns to 0 when released)                                                                                                                   |
| `sanding`                            | 0 = released; 1 = pressed (returns to 0 when released)                                                                                                                   |
| `sanding_pedal`                      | 0 = released; 1 = pressed                                                                                                                                                |
| `signal_lights_l`                    | 0 = disabled; 1 = white; 2 = red                                                                                                                                         |
| `signal_lights_r`                    | 0 = disabled; 1 = white; 2 = red                                                                                                                                         |
| `speed_ctrl_rq`                      | 0 = buttons released; -1 = decrease cruise speed by 5 km/h; 1 = increase cruise speed by 5 km/h; -30 = set limit to 0 km/h; 10–120 = set limit 10–120 km/h               |
| `train_heating`                      | 0 = disabled; 1 = enabled                                                                                                                                                |
| `train_type_switch`                  | 0 = passenger; 1 = freight                                                                                                                                               |

### Physics_Input_General

| Field                  | Values |
| ---------------------- | ------ |
| `radio_channel_change` |        |
| `radio_channel_set`    |        |

### Physics_Output_General

| Field           | Values                    |
| --------------- | ------------------------- |
| `radio_on_lamp` | 0 = disabled; 1 = enabled |

### Physics_Output_163

| Field                         | Values                    |
| ----------------------------- | ------------------------- |
| `battery_current`             |                           |
| `battery_voltage`             |                           |
| `brake_airflow_lamp`          | 0 = disabled; 1 = enabled |
| `brake_cutout_lamp`           | 0 = disabled; 1 = enabled |
| `brakecyl_pressure`           |                           |
| `ca_lamp`                     | 0 = disabled; 1 = enabled |
| `cab_light`                   | 0 = disabled; 1 = enabled |
| `dashboard_light_l`           | 0 = disabled; 1 = enabled |
| `dashboard_light_r`           | 0 = disabled; 1 = enabled |
| `ed_pressure`                 |                           |
| `excitation_current`          | A                         |
| `instrument_light`            | 0 = disabled; 1 = enabled |
| `lvz_blue_EM`                 |                           |
| `lvz_green_EM`                |                           |
| `lvz_kontrola_startu_EM`      |                           |
| `lvz_lower_yellow_EM`         |                           |
| `lvz_red_EM`                  |                           |
| `lvz_upper_yellow_EM`         |                           |
| `main_circuit_breaker_status` | 0 = open; 1 = closed      |
| `malfunction_lamp`            | 0 = disabled; 1 = enabled |
| `motor12_current`             |                           |
| `motor34_current`             |                           |
| `pipe_pressure`               |                           |
| `shp_lamp`                    | 0 = disabled; 1 = enabled |
| `speedometer`                 |                           |
| `supply_pressure`             |                           |
| `supply_voltage`              |                           |
| `traction_force_actual`       |                           |

## ET22 (201E)

Source: <https://wiki.simrail.eu/en/MQTT/Trains/201E>

### Physics_Input_ET22

| Field                           | Values                                                                                                                                   |
| ------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `active_cabin_rq`               | 1 = activate; 0 = deactivate                                                                                                             |
| `alerter_intensity`             | 0.6 = dimmed; 1 = disabled                                                                                                               |
| `anti_slipping_brake_rq`        | -1 = button released; 1 = button pressed                                                                                                 |
| `brake_regime`                  | 0 = G; 1 = P; 2 = R                                                                                                                      |
| `brake_release_button_rq`       | -1 = button released; 1 = button pressed                                                                                                 |
| `close_main_switch_rq`          | -1 = button released; 1 = button pressed                                                                                                 |
| `compressor_rq`                 | -1 = disabled; 1 = enabled                                                                                                               |
| `converter_rq`                  | -1 = disabled; 1 = enabled                                                                                                               |
| `dim_headlights`                | -1 = disabled; 1 = enabled                                                                                                               |
| `dim_right_headlight`           | -1 = disabled; 1 = enabled                                                                                                               |
| `direction_controller`          | 0 = forward II; 1 = forward I; 2 = neutral; 3 = reverse                                                                                  |
| `emergency_brake_button_rq`     | -4 = disabled; 4 = enabled                                                                                                               |
| `emergency_pantograph_lower_rq` | -1 = disabled; 1 = enabled                                                                                                               |
| `enable_main_switch_rq`         | -1 = disabled; 1 = enabled                                                                                                               |
| `endsignal_individual_fl`       | -128 = disabled; 128 = enabled                                                                                                           |
| `endsignal_individual_fr`       | -2 = disabled; 2 = enabled                                                                                                               |
| `endsignal_individual_rl`       | -65536 = disabled; 65536 = enabled                                                                                                       |
| `endsignal_individual_rr`       | -1024 = disabled; 1024 = enabled                                                                                                         |
| `headlight_individual_fl`       | -128 = disabled; 128 = enabled                                                                                                           |
| `headlight_individual_fr`       | -2 = disabled; 2 = enabled                                                                                                               |
| `headlight_individual_ft`       | -16 = disabled; 16 = enabled                                                                                                             |
| `headlight_individual_rl`       | -65536 = disabled; 65536 = enabled                                                                                                       |
| `headlight_individual_rr`       | -1024 = disabled; 1024 = enabled                                                                                                         |
| `headlight_individual_rt`       | -8192 = disabled; 8192 = enabled                                                                                                         |
| `heating_rq`                    | -1 = disabled; 1 = enabled                                                                                                               |
| `highcurrent_rq`                | -1 = disabled; 1 = enabled                                                                                                               |
| `instrument_light`              | -1 = disabled; 1 = enabled                                                                                                               |
| `instrument_light_1_intensity`  | 0 = disabled; 0.4 = enabled                                                                                                              |
| `instrument_light_2_intensity`  | 0 = disabled; 0.4 = enabled                                                                                                              |
| `local_brake`                   | 0–1 = 0%–100% of braking force                                                                                                           |
| `main_brake`                    | 0 = disabled; 1 = fill; 2 = running; 3 = initial; 3.5-5.5 = braking (range); 6 = full service; 7 = re-application; 8 = emergency braking |
| `main_controller`               | 0–48 = integers only                                                                                                                     |
| `manual_brake`                  | 0 - released; 1 - engaged                                                                                                                |
| `open_contactors_rq`            | -1 = button released; 1 = button pressed                                                                                                 |
| `pantograph_back_rq`            | -1 = lower; 1 = raise                                                                                                                    |
| `pantograph_front_rq_a`         | -1 = lower; 1 = raise                                                                                                                    |
| `sanding`                       | 0 = disabled; 1 = enabled                                                                                                                |
| `sanding_fuse`                  | -1 = disabled; 1 = enabled                                                                                                               |
| `security_system_button`        | -1 = button released; 1 = button pressed                                                                                                 |
| `shp_intensity`                 | 1 = disabled; 0.6 = enabled                                                                                                              |
| `shunting_handle`               | 0–6 = positions                                                                                                                          |
| `signal_lights_intensity_1`     | 0.0 = disabled; 0.4 = enabled                                                                                                            |
| `signal_lights_intensity_2`     | 0.0 = disabled; 0.4 = enabled                                                                                                            |
| `unlock_aux_relay_rq`           | -1 = button released; 1 = button pressed                                                                                                 |
| `unlock_compressors_rq`         | -1 = button released; 1 = button pressed                                                                                                 |
| `unlock_ground_relay_rq`        | -1 = button released; 1 = button pressed                                                                                                 |
| `warning_signal_rq`             | 0 = default position; 1 = low tone; 2 = high tone                                                                                        |
| `wiper_1`                       | 0 = disabled; 1 = enabled                                                                                                                |
| `wiper_1_speed`                 | 0-4 = 0%-100% of speed                                                                                                                   |
| `wiper_2`                       | 0 = disabled; 1 = enabled                                                                                                                |
| `wiper_2_speed`                 | 0-4 = 0%-100% of speed                                                                                                                   |

### Physics_Input_General

| Field        | Values                     |
| ------------ | -------------------------- |
| `battery_rq` | -1 = disabled; 1 = enabled |

### Physics_Output_ET22

| Field                       | Values                                                                  |
| --------------------------- | ----------------------------------------------------------------------- |
| `alerter`                   | -1 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `battery_current`           | A                                                                       |
| `battery_voltage`           | V                                                                       |
| `brake_cylinder1_pressure`  | bar                                                                     |
| `brake_cylinder2_pressure`  | bar                                                                     |
| `circuit_breaker_lamp`      | 0 = disabled; more than 0 = enabled (includes lights intensity factor)  |
| `ground_relay_aux_lamp`     | 0 = disabled; more than 0 = enabled (includes lights intensity factor)  |
| `ground_relay_lamp`         | 0 = disabled; more than 0 = enabled (includes lights intensity factor)  |
| `heating_lamp_a`            | 0 = disabled; more than 0 = enabled (includes lights intensity factor)  |
| `heating_lamp_b`            | 0 = disabled; more than 0 = enabled (includes lights intensity factor)  |
| `instrument_light_1`        | 0–1 = 0%–100% of brightness                                             |
| `instrument_light_2`        | 0–1 = 0%–100% of brightness                                             |
| `line_contactors_lamp`      | 0 = disabled; more than 0 = enabled (includes lights intensity factor)  |
| `motor13_current`           | A                                                                       |
| `motor25_current`           | A                                                                       |
| `motor46_current`           | A                                                                       |
| `overload_compressors_lamp` | 0 = disabled; more than 0 = enabled (includes lights intensity factor)  |
| `overload_converters_lamp`  | 0 = disabled; more than 0 = enabled (includes lights intensity factor)  |
| `overload_motors_lamp`      | 0 = disabled; more than 0 = enabled (includes lights intensity factor)  |
| `pipe_pressure`             | bar                                                                     |
| `resistors_lamp`            | 0 = disabled; more than 0 = enabled (includes lights intensity factor)  |
| `shp`                       | -1 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `slipping_lamp`             | 0 = disabled; more than 0 = enabled (includes lights intensity factor)  |
| `supply_pressure`           | bar                                                                     |
| `supply_voltage`            | V                                                                       |
| `ventilators_lamp`          | 0 = disabled; more than 0 = enabled (includes lights intensity factor)  |

### Physics_Output_General

| Field              | Values                     |
| ------------------ | -------------------------- |
| `instrument_light` | 0–1 = 0%–100% of intensity |

## ET25 Dragon 2 (E6ACTa)

Source: <https://wiki.simrail.eu/en/MQTT/Trains/Dragon2>

### Physics_Input_General

| Field                         | Values                                                                                                                        |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| `assimilation_button`         | 0 = button released; 1 = button pressed                                                                                       |
| `brake_releaser`              | 0 = disabled; 1 = release                                                                                                     |
| `cabin_light`                 | -1 = disabled; 1 = cabin backlight; 2 = desk backlight                                                                        |
| `cabin_light_b`               | -1 = disabled; 1 = enabled (verify)                                                                                           |
| `direction_rq`                | -1 = reverse; 2 = neutral; 1 = forward; 0 when buttons are released                                                           |
| `drive_handle`                | Range between -1 and 1                                                                                                        |
| `emergency_brake_button_flag` | -1 = disabled; 1 = enabled                                                                                                    |
| `emergency_pantographs`       | -1 = disabled; 1 = enabled                                                                                                    |
| `etcs_ack_button`             | 0 = button released; 1 = button pressed                                                                                       |
| `etcs_isolation_rq`           | -1 = unisolate; 1 = isolate                                                                                                   |
| `horn_signal`                 | 1 = low tone; 2 = high tone; 0 = default position                                                                             |
| `light_pos`                   | 0 = A1; 1 = LCZ; 2 = Tb1; 3 = Pc5; 4 = disabled; 5 = Pc1 (train drive); 6 = Pc2; 7 = Pc1 (dimmed light); 8 = Pc6              |
| `lights_power`                | -1 = fog lights; 0 = high beams; 1 = low beams                                                                                |
| `local_brake`                 | 0 = released (stable position); 1 = decrease brake force; 2 = mantain brake force; 3 = increase brake force; 4 = full braking |
| `main_brake`                  | 0 = high flow; 1 = decrease brake force; 2 = maintain brake force; 3 = increase brake force; 4 = emergency braking            |
| `main_switch`                 | -1 = disabled; 1 = enabled                                                                                                    |
| `pantograph_back_rq`          | -1 = lower; 1 = raise                                                                                                         |
| `pantograph_front_rq`         | -1 = lower; 1 = raise                                                                                                         |
| `sanding_button`              | 0 = disabled; 1 = enabled                                                                                                     |
| `security_system_button`      | 0 = released; 1 = pressed                                                                                                     |
| `speed_ctrl`                  | -1 = disabled; 0–120 = 0%–100% given force                                                                                    |
| `spring_brake_rq`             | -1 = release; 1 = apply brake                                                                                                 |
| `washer`                      | -1 = button released; 1 = button pressed                                                                                      |
| `wiper`                       | 0 = disabled; 1 = program 3; 2 = program 1; 3 = program 2                                                                     |

### Physics_Input_E6ACT

| Field                       | Values                                                     |
| --------------------------- | ---------------------------------------------------------- |
| `activation_handle`         | 0 = disabled; 2 = activates cabin A; 3 = activates cabin B |
| `dashboard_light_intensity` | 0.25–1 = 25%–100% of light intensity                       |
| `dashboard_light_secondary` | -1 = disabled; 1 = enabled                                 |

### Physics_Output_General

| Field              | Values                     |
| ------------------ | -------------------------- |
| `cab_light`        | 0–1 = 0%–100% of intensity |
| `dashboard_light`  | 0–1 = 0%–100% of intensity |
| `etcs_ack_light`   | 0 = No; 1 = Yes            |
| `instrument_light` | 0–1 = 0%–100% of intensity |

### Physics_Output_E6ACT

| Field                      | Values                                        |
| -------------------------- | --------------------------------------------- |
| `brake_cylinder1_pressure` | bar                                           |
| `brake_cylinder2_pressure` | bar                                           |
| `fire_suppression_lights`  | 0 = disabled; 1 = enabled                     |
| `pipe_pressure`            | bar                                           |
| `radiostop_active`         | 0 = disabled; 1 = enabled                     |
| `spring_brake_active`      | 0 = disabled; 0.5 = shutting off; 1 = enabled |
| `spring_brake_press`       | bar                                           |
| `supply_pressure`          | bar                                           |

## E186 / EU43 (Traxx MS)

Source: <https://wiki.simrail.eu/en/MQTT/Trains/Traxx>

### Physics_Input_TRAXX_E186

| Field                 | Values                                                                           |
| --------------------- | -------------------------------------------------------------------------------- |
| `activation_handle`   | 0 = disabled; 1 = cabin inactive; 2 = cabin A activation; 3 = cabin B activation |
| `ed_toggle_rq`        | 0 = released; 1 = pressed                                                        |
| `electric_bus_button` | 0 = button released; 1 = button pressed                                          |

### Physics_Input_General

| Field                         | Values                                                                                                                                                                                                                                                                                              |
| ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `assimilation_button`         | 0 = button released; 1 = button pressed                                                                                                                                                                                                                                                             |
| `brake_releaser`              | 0 = disabled; 1 = release                                                                                                                                                                                                                                                                           |
| `cabin_light`                 | -1 = disabled; 1 = cabin backlight; 2 = desk backlight                                                                                                                                                                                                                                              |
| `cabin_light_b`               | -1 = disabled; 1 = cabin backlight; 2 = desk backlight                                                                                                                                                                                                                                              |
| `direction_rq`                | -1 = reverse; 2 = neutral; 1 = forward; 0 = when released                                                                                                                                                                                                                                           |
| `drive_handle`                | 0 = increase ED braking power; 1 = maintain ED braking power; 2 = decrease ED braking power; 3 = neutral position (0); 4 = decrease power; 5 = maintain power; 6 = increase power; 7 = maximum power                                                                                                |
| `drive_handle_pressed`        |                                                                                                                                                                                                                                                                                                     |
| `emergency_brake_button_flag` | -1 = disabled; 1 = enabled                                                                                                                                                                                                                                                                          |
| `horn_signal`                 | 1 = low tone; 2 = high tone; 0 = neutral                                                                                                                                                                                                                                                            |
| `instrument_light`            | -1 = disabled; 1 = enabled                                                                                                                                                                                                                                                                          |
| `light_pos`                   | 0 = train drive; 1 = end of train marking; 2 = left track drive (I); 3 = normal drive (I); 4 = warning signal (NL); 5 = left track drive; 6 = warning flash (F, L); 7 = warning flash (B); 8 = warning signal (CH); 9 = shunting (NL); 10 = shunting (DK, F, L, S, N, H); 11 = shunting / stop (CH) |
| `lights_power`                | 1 = dimmed signal lights; 2 = signal lights; 3 = low beams; 4 = high beams                                                                                                                                                                                                                          |
| `local_brake`                 | 0 = release brake; 1 = decrease brake (unstable); 2 = maintain brake force; 3 = increase brake force; 4 = full braking                                                                                                                                                                              |
| `main_brake`                  | 0 = high-flow charge; 1 = driving; 2 = decrease brake force; 3 = maintain brake force; 4 = increase brake force; 5 = emergency braking                                                                                                                                                              |
| `main_switch`                 | -1 = disabled; 1 = enabled; 0 = neutral (default)                                                                                                                                                                                                                                                   |
| `pantograph_set_rq`           | -1 = lower; 1 = raise; 0 = neutral (default)                                                                                                                                                                                                                                                        |
| `sanding_button`              | -1 = automatic sanding; 1 = manual sanding; 0 = neutral (default)                                                                                                                                                                                                                                   |
| `security_system_button`      | 0 = released; 1 = pressed                                                                                                                                                                                                                                                                           |
| `speed_ctrl`                  | 0 = disabled; 1 = speed decrease; 2 = speed hold; 3 = speed increase; 4 = max speed                                                                                                                                                                                                                 |
| `spring_brake_rq`             | -1 = disable; 1 = enable; 0 = when released                                                                                                                                                                                                                                                         |
| `washer`                      | -1 = button released; 1 = button pressed; 0 = neutral (default)                                                                                                                                                                                                                                     |
| `wiper`                       | 0 = disabled; 1 = program 1; 2 = program 2; 3 = program 3                                                                                                                                                                                                                                           |

### Physics_Output_TRAXX_E186

| Field                      | Values                                        |
| -------------------------- | --------------------------------------------- |
| `brake_cylinder1_pressure` | bar                                           |
| `brake_cylinder2_pressure` | bar                                           |
| `desk_light`               | 0 = disabled; 1 = enabled                     |
| `direction_forward`        | 0 = disabled; 1 = enabled (verify)            |
| `direction_neutral`        | 0 = disabled; 1 = enabled (verify)            |
| `direction_reverse`        | 0 = disabled; 1 = enabled (verify)            |
| `instrument_light`         | 0 = disabled; 1 = enabled                     |
| `pipe_pressure`            | bar                                           |
| `spring_brake_active`      | 0 = disabled; 0.5 = shutting off; 1 = enabled |

### Physics_Output_General

| Field       | Values                     |
| ----------- | -------------------------- |
| `cab_light` | 0–1 = 0%–100% of intensity |

## BR 285 (Traxx DE)

Source: <https://wiki.simrail.eu/en/MQTT/Trains/TraxxDE>

### Physics_Input_TRAXX_E186

| Field                      | Values                                                                             |
| -------------------------- | ---------------------------------------------------------------------------------- |
| `activation_handle`        | 0 = disabled; 1 = cabin not active; 2 = cabin A activation; 3 = cabin B activation |
| `diesel_engine_disable_rq` | 1 = turn off engine; 0 = turn on engine                                            |
| `display1_c`               | 1 = pressed; 0 = released                                                          |
| `display1_display_aus`     | 1 = pressed; 0 = released                                                          |
| `display1_dot`             | 1 = pressed; 0 = released                                                          |
| `display1_down`            | 1 = pressed; 0 = released                                                          |
| `display1_enter`           | 1 = pressed; 0 = released                                                          |
| `display1_F0`              | 1 = pressed; 0 = released                                                          |
| `display1_F1`              | 1 = pressed; 0 = released                                                          |
| `display1_F2`              | 1 = pressed; 0 = released                                                          |
| `display1_F3`              | 1 = pressed; 0 = released                                                          |
| `display1_F4`              | 1 = pressed; 0 = released                                                          |
| `display1_F5`              | 1 = pressed; 0 = released                                                          |
| `display1_F6`              | 1 = pressed; 0 = released                                                          |
| `display1_F7`              | 1 = pressed; 0 = released                                                          |
| `display1_F8`              | 1 = pressed; 0 = released                                                          |
| `display1_F9`              | 1 = pressed; 0 = released                                                          |
| `display1_helligkeit`      | 1 = pressed; 0 = released                                                          |
| `display1_info`            | 1 = pressed; 0 = released                                                          |
| `display1_invers`          | 1 = pressed; 0 = released                                                          |
| `display1_lang`            | 1 = pressed; 0 = released                                                          |
| `display1_storung`         | 1 = pressed; 0 = released                                                          |
| `display1_ud`              | 1 = pressed; 0 = released                                                          |
| `display1_up`              | 1 = pressed; 0 = released                                                          |
| `display1_v0`              | 1 = pressed; 0 = released                                                          |
| `display1_v1`              | 1 = pressed; 0 = released                                                          |
| `ed_toggle_rq`             | 0 = disabled, 1 = enabled                                                          |
| `electric_bus_button`      | 0 = button released; 1 = button pressed                                            |
| `radio_backlight_switch`   | 0 = when released; 1 when pressed                                                  |

### Physics_Input_General

| Field                         | Values                                                                                                                                                                                                                                                                                              |
| ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `assimilation_button`         | -1 = button released; 1 = button pressed                                                                                                                                                                                                                                                            |
| `brake_releaser`              | 0 = disabled; 1 = release                                                                                                                                                                                                                                                                           |
| `cabin_light`                 | -1 = disabled; 1 = cabin backlight; 2 = desk backlight                                                                                                                                                                                                                                              |
| `cabin_light_b`               |                                                                                                                                                                                                                                                                                                     |
| `direction_rq`                | -1 = reverse; 0 = neutral; 1 = forward                                                                                                                                                                                                                                                              |
| `drive_handle`                | 0 = increase ED braking power; 1 = hold ED braking power; 2 = decrease ED braking power; 3 = neutral position (0); 4 = decrease power; 5 = hold power; 6 = increase power; 7 = maximum power                                                                                                        |
| `drive_handle_pressed`        | 0 = released; 1 = pressed                                                                                                                                                                                                                                                                           |
| `emergency_brake_button_flag` | -1 = disabled; 1 = enabled                                                                                                                                                                                                                                                                          |
| `horn_signal`                 | 1 = low tone; 2 = high tone; 3 = both tones                                                                                                                                                                                                                                                         |
| `instrument_light`            | 0 = disabled; 1 = enabled                                                                                                                                                                                                                                                                           |
| `light_pos`                   | 0 = train drive; 1 = end of train marking; 2 = left track drive (I); 3 = normal drive (I); 4 = warning signal (NL); 5 = left track drive; 6 = warning flash (F, L); 7 = warning flash (B); 8 = warning signal (CH); 9 = shunting (NL); 10 = shunting (DK, F, L, S, N, H); 11 = shunting / stop (CH) |
| `lights_power`                | 1 = dimmed signal lights; 2 = signal lights; 3 = low beams; 4 = high beams                                                                                                                                                                                                                          |
| `local_brake`                 | 0 = release brake; 1 = decrease brake (unstable); 2 = maintain brake force; 3 = increase brake force; 4 = full braking                                                                                                                                                                              |
| `main_brake`                  | 0 = filling with increased cross-section; 1 = driving; 2 = release; 3 = maintain brake force; 4 = braking; 5 = emergency braking                                                                                                                                                                    |
| `main_switch`                 | -1 = disabled; 1 = enabled                                                                                                                                                                                                                                                                          |
| `pantograph_set_rq`           | -1 = lower; 1 = raise                                                                                                                                                                                                                                                                               |
| `radio_channel_change`        | 0 when nothing pressed; 1 when switching one channel up (then return to 0); -1 when switching one channel down (then return to 0)                                                                                                                                                                   |
| `radio_channel_set`           | Values 1-10                                                                                                                                                                                                                                                                                         |
| `radio_selective_call`        | 1 = ZEW 1, 3 = ZEW 3                                                                                                                                                                                                                                                                                |
| `radio_volume_set`            |                                                                                                                                                                                                                                                                                                     |
| `radiostop_rq`                | 0 = disabled; 1 = enabled                                                                                                                                                                                                                                                                           |
| `sanding_button`              | -1 = automatic sanding; 1 = manual sanding                                                                                                                                                                                                                                                          |
| `security_system_button`      | -1 = disabled; 1 = enabled                                                                                                                                                                                                                                                                          |
| `speed_ctrl`                  | 0 = disabled; 1 = speed decrease; 2 = speed hold; 3 = speed increase; 4 = max speed                                                                                                                                                                                                                 |
| `spring_brake_rq`             | -1 = disabled; 1 = enabled                                                                                                                                                                                                                                                                          |
| `washer`                      | -1 = button released; 1 = button pressed                                                                                                                                                                                                                                                            |
| `wiper`                       | 0 = disabled; 1 = program 1; 2 = program 2; 3 = program 3                                                                                                                                                                                                                                           |

### Physics_Output_TRAXX_E186

| Field                      | Values                                        |
| -------------------------- | --------------------------------------------- |
| `battery_voltage`          | V                                             |
| `brake_cylinder1_pressure` | bar                                           |
| `brake_cylinder2_pressure` | bar                                           |
| `desk_light`               | 0 = disabled; 1 = enabled                     |
| `direction_forward`        | 1 = active; 0 = inactive)                     |
| `direction_neutral`        | 1 = active; 0 = inactive                      |
| `direction_reverse`        | 1 = active; 0 = inactive                      |
| `instrument_light`         | 0 = disabled; 1 = enabled                     |
| `pipe_pressure`            | bar                                           |
| `spring_brake_active`      | 0 = disabled; 0.5 = shutting off; 1 = enabled |

### Physics_Output_General

| Field       | Values                     |
| ----------- | -------------------------- |
| `cab_light` | 0–1 = 0%–100% of intensity |

## ED250 Pendolino

Source: <https://wiki.simrail.eu/en/MQTT/Trains/Pendolino>

### Physics_Input_ED250

| Field                          | Values                                                                                                     |
| ------------------------------ | ---------------------------------------------------------------------------------------------------------- |
| `air_recirculation`            | -1 = disabled; 1 = enabled                                                                                 |
| `alarm_rq`                     | -1 = disabled; 1 = enabled                                                                                 |
| `blind_control`                | -1 = close; 0 = neutral; 1 = open                                                                          |
| `booster`                      | -1 = disabled; 1 = enabled                                                                                 |
| `brake_distributor_insulation` | -1 = disabled; 1 = enabled                                                                                 |
| `brake_test`                   | 0 = disabled; 1 = pneumatic brake test; 2 = automatic brake test; 3 = electromagnetic brake test           |
| `bypass_mcb`                   | -1 = disabled; 1 = enabled                                                                                 |
| `bypass_tco`                   | -1 = disabled; 1 = enabled                                                                                 |
| `corridor_light`               | -1 = disabled; 1 = enabled                                                                                 |
| `coupler_cover_open`           | -2 = default position; 0 = close; 1 = open                                                                 |
| `decouple`                     | -1 = decouple rear; 1 = decouple front (direction depends on current cabin selected); 0 = default position |
| `disable_lzb`                  | -1 = disabled; 1 = enabled                                                                                 |
| `disable_mirel`                | -1 = disabled; 1 = enabled                                                                                 |
| `disable_nothalt`              | -1 = disabled; 1 = enabled                                                                                 |
| `disable_pzb`                  | -1 = disabled; 1 = enabled                                                                                 |
| `disable_radiostop`            | -1 = disabled; 1 = enabled                                                                                 |
| `disable_shp`                  | -1 = disabled; 1 = enabled                                                                                 |
| `disable_sifa`                 | -1 = disabled; 1 = enabled                                                                                 |
| `door_close`                   | 0 = button released; 1 = button pressed                                                                    |
| `door_open_left`               | 0 = button released; 1 = button pressed                                                                    |
| `door_open_right`              | 0 = button released; 1 = button pressed                                                                    |
| `ed_enable_rq`                 | -1 = disabled; 1 = enabled                                                                                 |
| `emergency_ventilation`        | -1 = disabled; 1 = enabled                                                                                 |
| `footrest_control`             | -1 = lower; 0 = neutral; 1 = raise                                                                         |
| `forbid_emergency_brake`       | -1 = disabled; 1 = enabled                                                                                 |
| `force_compressors`            | -1 = disabled; 1 = enabled                                                                                 |
| `headlight_battery_power`      | -1 = disabled; 1 = enabled                                                                                 |
| `heating_fan`                  | 0-3                                                                                                        |
| `heating_feet`                 | -1 = disable; 1 = first level; 2 = second level                                                            |
| `heating_temp`                 | 0.0–1.1 = 0%–100% of heating power                                                                         |
| `high_beam_headlights`         | -1 = disabled; 1 = enabled                                                                                 |
| `high_beam_headlights_impulse` | -1 = button released; 1 = button pressed                                                                   |
| `instrument_light_intensity`   | 0–1 = 0%–100% of light intensity                                                                           |
| `neutral_section`              | -1 = disabled; 1 = enabled                                                                                 |
| `override_hz_ril_a`            | -1 = disabled; 1 = enabled                                                                                 |
| `override_hz_ril_b`            | -1 = disabled; 1 = enabled                                                                                 |
| `parking`                      | 0 = button released; 1 = button pressed                                                                    |
| `pas_comp_light`               | -1 = turn off; 0 = default position; 1 = turn on                                                           |
| `dashboard_light_intensity`    | 0.05–1.0 = 0%–100% of light intensity                                                                      |
| `rear_light_pos`               | 0 = Pc5 AUT; 1 = Pc1; 2 = Tb1a; 3 = Pc2; 4 = SCZ; 5 = LCZ; 6 = Tb1b; 7 = Pc5                               |
| `reset_controller`             | 0 = button released; 1 = button pressed                                                                    |
| `reset_evc_teloc`              | 0 = button released; 1 = button pressed                                                                    |
| `shp_button`                   | -1 = button released; 1 = button pressed                                                                   |
| `spotlight_driver`             | -1 = disabled; 1 = enabled                                                                                 |
| `spotlight_helper`             | -1 = disabled; 1 = enabled                                                                                 |
| `test_dashboard_controls`      | -1 = button released; 1 = button pressed                                                                   |
| `test_lv_board_controls`       | 0 = button released; 1 = button pressed                                                                    |
| `test_sifa`                    | 0 = button released; 1 = button pressed                                                                    |
| `upper_headlight`              | -1 = disabled; 1 = enabled                                                                                 |
| `voltage_selector`             | 0 = 3kV DC (PL); 1 = 25kV AC (PL); 2 = 15kV AC; 3 = 25kV AC (CZ); 4 = 3kV AC (CZ)                          |
| `windscreen_heater`            | -1 = disabled; 1 = enabled                                                                                 |

### Physics_Input_General

| Field                    | Values                                                                                                                                       |
| ------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------- |
| `active_cab`             | 0 = default (neutral position); -2 = deactivate cabin; 1 = activate cabin A; -1 = activate cabin B                                           |
| `battery_rq`             | -1 = disabled; 1 = enabled; 0 = default (neutral)                                                                                            |
| `cabin_light`            | -1 = disabled; 1 = enabled                                                                                                                   |
| `dashboard_light`        | -1 = disabled; 1 = enabled                                                                                                                   |
| `direction_rq`           | -1 = reverse; 1 = forward; 2 = neutral                                                                                                       |
| `drive_handle`           | 0–1 = 0%–100% of power                                                                                                                       |
| `emergency_brake_button` | -1 = disabled; 1 = enabled                                                                                                                   |
| `etcs_isolation_rq`      | -1 = unisolate; 1 = isolate                                                                                                                  |
| `horn_signal`            | 1 = low tone; 2 = high tone; 3 = both tones                                                                                                  |
| `light_pos`              | 0 = Pc5 AUT; 1 = Pc1; 2 = Tb1a; 3 = Pc2; 4 = SCZ; 5 = LCZ; 6 = Tb1b; 7 = Pc5                                                                 |
| `lights_power`           | -1 = signal light; 1 = low beam headlights                                                                                                   |
| `main_brake`             | 0 = disabled; 1 = fill; 2 = running; 2.5-3.6 = electrodynamic brake; 4 = initial; 4.5-5.5 = braking; 6 = full braking; 7 = emergency braking |
| `main_switch`            | -1 = disable; 1 = enable                                                                                                                     |
| `pantograph_back_rq`     | -1 = lower; 1 = raise                                                                                                                        |
| `pantograph_front_rq`    | -1 = lower; 1 = raise                                                                                                                        |
| `sanding_button`         | -1 = disabled; 1 = enabled                                                                                                                   |
| `security_system_button` | -1 = disabled; 1 = enabled                                                                                                                   |
| `speed_ctrl`             | 0 = disabled; 1 = speed decrease; 2 = speed hold; 3 = speed increase                                                                         |
| `spring_brake_rq`        | -1 = disable; 1 = enable                                                                                                                     |
| `unlock_brake_pipe`      | -1 = button released; 1 = button pressed                                                                                                     |
| `washer`                 | -1 = button released; 1 = button pressed                                                                                                     |
| `wiper`                  | 0 = disabled; 1 = first position; 2 = second position                                                                                        |

### Physics_Output_General

| Field              | Values                     |
| ------------------ | -------------------------- |
| `cab_light`        | 0–1 = 0%–100% of intensity |
| `dashboard_light`  | 0–1 = 0%–100% of intensity |
| `instrument_light` | 0–1 = 0%–100% of intensity |

### Physics_Output_ED250

| Field                            | Values                                   |
| -------------------------------- | ---------------------------------------- |
| `abs_status`                     | 0 = disabled; 1 = enabled                |
| `air_recirculation`              | 0 = disabled; 1 = enabled                |
| `awaiting_configuration`         | 0 = disabled; 1 = enabled                |
| `axle_box_hot`                   | 0 = disabled; 1 = enabled                |
| `axle_box_overheat`              | 0 = disabled; 1 = enabled                |
| `axle_braking`                   | 0 = disabled; 1 = enabled                |
| `axle_locked`                    | 0 = disabled; 1 = enabled                |
| `axle_unsecured`                 | 0 = disabled; 1 = enabled                |
| `battery_status`                 | -1 = disabled; 1 = enabled               |
| `battery_voltage`                | V                                        |
| `bogie_transverse_vibrations`    | 0 = disabled; 1 = enabled                |
| `booster`                        | 0 = disabled; 1 = enabled                |
| `brake_cylinder1_pressure`       | bar                                      |
| `brake_cylinder2_pressure`       | bar                                      |
| `brake_handle_malfunction`       | 0 = disabled; 1 = enabled                |
| `brake_pipe_leak`                | 0 = disabled; 1 = enabled                |
| `brake_test_ok`                  | 0 = failure; 1 = success                 |
| `bwg_cutoff`                     | 0 = disabled; 1 = enabled                |
| `bypass_mcb`                     | 0 = disabled; 1 = enabled                |
| `bypass_tco`                     | 0 = disabled; 1 = enabled                |
| `coupler_cover_openedA`          | 0 = closed; 1 = opened                   |
| `coupler_cover_openedB`          | 0 = closed; 1 = opened                   |
| `coupler_cover_openingA`         | 0 = closed; 1 = opened                   |
| `coupler_cover_openingB`         | 0 = closed; 1 = opened                   |
| `decoupling`                     | 0 = disabled; 1 = decoupling             |
| `dmi_powered`                    | 0 = disabled; 1 = enabled                |
| `door`                           | 0 = closed; 1 = open                     |
| `door_left_allowed`              | 0 = not allowed; 1 = allowed             |
| `door_right_allowed`             | 0 = not allowed; 1 = allowed             |
| `ed_disabled`                    | 0 = not disabled; 1 = disabled           |
| `emergency_brake_disabled`       | 0 = disabled; 1 = enabled                |
| `emergency_brake_engaged`        | 0 = disabled; 1 = enabled                |
| `emergency_brake_neutralised`    | 0 = disabled; 1 = enabled                |
| `emergency_ventilation_on`       | 0 = disabled; 1 = enabled                |
| `etcs_disabled`                  | 0 = not disabled; 1 = disabled           |
| `fire_suppression_lights`        | 0 = disabled; 1 = enabled                |
| `heating_controller_malfunction` | 0 = disabled; 1 = enabled                |
| `heating_controller_ok`          | 0 = disabled; 1 = enabled                |
| `high_beam_headlights`           | 0 = disabled; 1 = enabled                |
| `lzb`                            | 0 = disabled; 1 = enabled                |
| `lzb_disabled`                   |                                          |
| `magnetic_brake_active`          | 0 = disabled; 1 = enabled                |
| `main_circuit_breaker_status`    | 0 = open; 1 = closed                     |
| `mirel_disabled`                 | 0 = not disabled; 1 = disabled           |
| `neutral_section`                | 0 = disabled; 1 = enabled                |
| `no_hv`                          | 0 = voltage is available; 1 = no voltage |
| `nothalt_active`                 | 0 = disabled; 1 = enabled                |
| `override_hz_ril`                | 0 = disabled; 1 = enabled                |
| `parking`                        | 0 = disabled; 1 = enabled                |
| `pipe_pressure`                  | bar                                      |
| `pneumatic_board_cutoff`         | 0 = disabled; 1 = enabled                |
| `pzb_disabled`                   |                                          |
| `radiostop_disabled`             | 0 = not disabled; 1 = disabled           |
| `shp`                            | -1 = disabled; more than 0 = enabled     |
| `shp_disabled`                   | 0 = not disabled; 1 = disabled           |
| `sifa`                           | 0 = disabled; 1 = enabled                |
| `sifa_disabled`                  | 0 = not disabled; 1 = disabled           |
| `sifa_valve_cutoff`              | 0 = disabled; 1 = enabled                |
| `spring_brake_active`            | 0 = disabled; 1 = enabled                |
| `supply_pressure`                | bar                                      |
| `traction_malfunction`           | 0 = disabled; 1 = enabled                |
| `transmission_overheat`          | 0 = disabled; 1 = enabled                |
| `units_coupled`                  | 0 = disabled; 1 = enabled                |
| `windscreen_heating`             | 0 = disabled; 1 = enabled                |

## EN57 / EN71

Source: <https://wiki.simrail.eu/en/MQTT/Trains/Kibel>

### Physics_Input_General

| Field          | Values                                   |
| -------------- | ---------------------------------------- |
| `lights_power` | -1 = disabled; 1 = enabled               |
| `washer`       | -1 = button released; 1 = button pressed |

### Physics_Input_EN57

| Field                         | Values                                                                                                                                        |
| ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| `active_cabin_rq`             | -1 = deactivated; 1 = activate                                                                                                                |
| `ca_intensity`                | 1 = disabled; 0.6 = enabled                                                                                                                   |
| `cabin_light`                 | -1 = disabled; 1 = enabled                                                                                                                    |
| `close_main_switch_rq`        | -1 = button released; 1 = button pressed                                                                                                      |
| `compressor_rq`               | -1 = disabled; 1 = enabled                                                                                                                    |
| `converter_rq`                | -1 = disabled; 1 = enabled                                                                                                                    |
| `destination_board_backlight` | -1 = disabled; 1 = enabled                                                                                                                    |
| `dim_right_headlight`         | -1 = disabled; 1 = enabled                                                                                                                    |
| `direction_controller`        | 0 = Forward II; 1 = Forward I; 2 = Neutral; 3 = disabled; 4 = reverse                                                                         |
| `door_left`                   | -1 = disabled; 1 = enabled                                                                                                                    |
| `door_right`                  | -1 = disabled; 1 = enabled                                                                                                                    |
| `door_signal`                 | -1 = button released; 1 = button pressed                                                                                                      |
| `endsignal_individual_fl`     | -128 = disabled; 128 = enabled                                                                                                                |
| `endsignal_individual_fr`     | -2 = disabled; 2 = enabled                                                                                                                    |
| `endsignal_individual_rl`     | -65536 = disabled; 65536 = enabled                                                                                                            |
| `endsignal_individual_rr`     | -1024 = disabled; 1024 = enabled                                                                                                              |
| `headlight_individual_fl`     | -128 = disabled; 128 = enabled                                                                                                                |
| `headlight_individual_fr`     | -2 = disabled; 2 = enabled                                                                                                                    |
| `headlight_individual_ft`     | -16 = disabled; 16 = enabled                                                                                                                  |
| `headlight_individual_rl`     | -65536 = disabled; 65536 = enabled                                                                                                            |
| `headlight_individual_rr`     | -1024 = disabled; 1024 = enabled                                                                                                              |
| `headlight_individual_rt`     | -8192 = disabled; 8192 = enabled                                                                                                              |
| `heating_rq`                  | -1 = disabled; 1 = enabled                                                                                                                    |
| `instrument_light`            | -1 = disabled; 1 = enabled                                                                                                                    |
| `lamp_test_1`                 | -1 = released; 1 = pressed                                                                                                                    |
| `lamp_test_2`                 | -1 = released; 1 = pressed                                                                                                                    |
| `main_brake`                  | 0 = Releasing ep; 1 = Driving ep; 2 = driving; 3 = braking ep; 4 = driving pn; 5 = maintain pn; 5.6 = braking pn; 6 = emergency; 7 = disabled |
| `main_controller`             | 0–6 = integers only                                                                                                                           |
| `manual_brake`                | 0 = enabled; 1 = disabled                                                                                                                     |
| `pantograph_all_down_rq`      | -1 = default state; 1 = lower                                                                                                                 |
| `pantograph_front_down_rq`    | -1 = default state; 1 = lower                                                                                                                 |
| `pantograph_front_up_rq`      | -1 = default state; 1 = raise                                                                                                                 |
| `pantograph_rear_up_rq`       | -1 = default state; 1 = raise                                                                                                                 |
| `passanger_light_disable_rq`  | -1 = button released; 1 = button pressed                                                                                                      |
| `passanger_light_enable_rq`   | -1 = button released; 1 = button pressed                                                                                                      |
| `security_system_button_a`    | -1 = button released; 1 = button pressed                                                                                                      |
| `security_system_button_b`    | -1 = button released; 1 = button pressed                                                                                                      |
| `shp_intensity`               | 1 = full; 0.6 = dimmed                                                                                                                        |
| `unlock_compressors_rq`       | -1 = button released; 1 = button pressed                                                                                                      |
| `unlock_converters_rq`        | -1 = button released; 1 = button pressed                                                                                                      |
| `unlock_fuses_rq`             | -1 = button released; 1 = button pressed (should return to -1 when released)                                                                  |
| `warning_signal_rq`           | -1 = relesede; 1 = pressed                                                                                                                    |
| `wiper_1`                     | 0–3 = 0%–100% of wiper speed                                                                                                                  |
| `wiper_2`                     | 0 = disabled; 1 = enabled                                                                                                                     |
| `wiper_second_speed`          | 0.25–2 = 0%–100% of wiper speed                                                                                                               |

### Physics_Output_General

| Field              | Values                                |
| ------------------ | ------------------------------------- |
| `instrument_light` | 0 = disabled; Anything else = enabled |

### Physics_Output_EN57

| Field                        | Values                                                                  |
| ---------------------------- | ----------------------------------------------------------------------- |
| `alerter`                    | -1 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `brake_cylinder1_pressure`   | bar                                                                     |
| `brake_cylinder2_pressure`   | bar                                                                     |
| `circuit_breaker_open_lamp`  | 0 = disabled; 1 = enabled                                               |
| `converter_not_working_lamp` | 0 = disabled; 1 = enabled                                               |
| `departure_signal_lamp`      | 0 = disabled; 1 = enabled                                               |
| `doors_left_lamp`            | 0 = disabled; 1 = enabled                                               |
| `doors_right_lamp`           | 0 = disabled; 1 = enabled                                               |
| `ep_brake_lamp`              | 0 = disabled; 1 = enabled                                               |
| `instrument_light`           | 0–1 = 0%–100% of brightness                                             |
| `locked_ovld_motors_lamp`    | 0 = disabled; 1 = enabled                                               |
| `pipe_pressure`              | bar                                                                     |
| `radio_lamp`                 | 0 = disabled; 1 = enabled                                               |
| `reserve_lamp_a`             | 0 = disabled; 1 = enabled                                               |
| `reserve_lamp_b`             | 0 = disabled; 1 = enabled                                               |
| `resistors_lamp_cab`         | 0 = disabled; 1 = enabled                                               |
| `shp`                        | -1 = disabled; more than 0 = enabled (includes lights intensity factor) |
| `supply_current`             | A                                                                       |
| `supply_pressure`            | bar                                                                     |
| `supply_voltage`             | V                                                                       |

## EN76 / EN96 Elf

Source: <https://wiki.simrail.eu/en/MQTT/Trains/Elf>

### Physics_Input_ELF_34WE

| Field                     | Values                                                                            |
| ------------------------- | --------------------------------------------------------------------------------- |
| `airtight_test_rq`        |                                                                                   |
| `dashboard_light_impulse` | -1 = Released; 1 = Pressed                                                        |
| `door_close`              | 0 = released; 1 = pressed; This button should return to 0                         |
| `door_open`               | 0 = released; 1 = pressed; This button should return to 0                         |
| `door_step_allow`         | 0 = released; 1 = pressed; This button should stay pressed unless pushed in again |
| `door_allow_switch`       | 0 = open left; 1 = Closed; 2 = open right; 3 = open both sides                    |
| `speed_ctrl_force`        |                                                                                   |
| `speed_ctrl_rq`           |                                                                                   |
| `warning_signal_handle`   | 0 = Both tones; 1 = High tone; 2 = Disabled; 3 = Low tone; 4 = Both tones         |

### Physics_Input_General

| Field                    | Values                                                                                                                                                                                                                 |
| ------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `active_cab`             | -3 = Multi multi traction; 0 = Inactive; 1 = Cabin active single traction; 2 = Activate of first cab in multiple traction                                                                                              |
| `assimilation_button`    |                                                                                                                                                                                                                        |
| `battery_rq`             | 0 = Disable; 1 = Activate                                                                                                                                                                                              |
| `battery_rq_off`         | 0 = Disable; 1 = Activate                                                                                                                                                                                              |
| `cabin_light`            |                                                                                                                                                                                                                        |
| `dashboard_light`        |                                                                                                                                                                                                                        |
| `direction_rq`           | -1 = reverse; 0 = neutral; 1 = forward                                                                                                                                                                                 |
| `drive_handle`           | 0 = Emergency braking; 1 = full braking; 2 = increase braking force; 3 = Maintain brake force / decrease power; 4 = Maintain brake force / decrease brake power; 5 = Increase power (should drop to 4 after releasing) |
| `emergency_brake_button` |                                                                                                                                                                                                                        |
| `emergency_pantographs`  |                                                                                                                                                                                                                        |
| `horn_signal`            | 0 = disabled; 1 = horn low; 2 = horn high; 4 = whistle; Bit sum to play multiple at the same time                                                                                                                      |
| `light_pos`              | 0 = turned off; 1 = Pc1 (normal drive); 2 = Pc2 (drive on left track); 3 = L (drive without cars); 4 = Tb1 (Shunting); 5 = A1 (Alarm)                                                                                  |
| `lights_power`           | 0 = far; 1 = near                                                                                                                                                                                                      |
| `main_brake`             | -1 = released; 1 = decrease brake force (should move to 2 when released); 2 = maintain brake force; 3 = increase braking force (should move to 2 when released); 4 = Full braking force                                |
| `main_switch`            | 0 = is a neutral position, however, every second press it should be; -1 = disabled and then; 1 = enabled                                                                                                               |
| `pantograph_back_rq`     | -1 = lower, 1 = raise                                                                                                                                                                                                  |
| `pantograph_front_rq`    | -1 = lower, 1 = raise                                                                                                                                                                                                  |
| `radio_channel_change`   |                                                                                                                                                                                                                        |
| `radio_channel_set`      |                                                                                                                                                                                                                        |
| `radio_enable_set`       |                                                                                                                                                                                                                        |
| `radio_selective_call`   |                                                                                                                                                                                                                        |
| `radio_volume_set`       |                                                                                                                                                                                                                        |
| `radiostop_rq`           |                                                                                                                                                                                                                        |
| `sanding_button`         | 0 = disabled, 1 = enabled                                                                                                                                                                                              |
| `security_system_button` | -1 = button released, 1 = button pressed                                                                                                                                                                               |
| `speed_ctrl`             | -2 - sets limit to 0; -1 - decreases limit by 5 km/h; 1 - increase limit by 5 km/h; Any higher value sets limit in km/h                                                                                                |
| `spring_brake_rq`        | 0 = default; 1 = activate; -1 = release                                                                                                                                                                                |
| `unlock_brake_pipe`      | 0 = default; 1 = unlock (should return to 0 when released)                                                                                                                                                             |
| `washer`                 | 0 = disabled, 1 = enabled                                                                                                                                                                                              |
| `wiper`                  | 0 = disabled; 1-4 = Modes from 1 to 4                                                                                                                                                                                  |

### Physics_Output_ELF_34WE

| Field                        | Values                                                                   |
| ---------------------------- | ------------------------------------------------------------------------ |
| `alerter_lit`                |                                                                          |
| `brake_cylinder1_pressure`   |                                                                          |
| `brake_cylinder2_pressure`   |                                                                          |
| `dashboard_lights_on`        |                                                                          |
| `door`                       |                                                                          |
| `door_step`                  |                                                                          |
| `main_circuit_breaker_ready` | 0 = disabled; More than 0 = enabled (includes lights intensivity factor) |
| `pipe_pressure`              |                                                                          |
| `shp`                        |                                                                          |
| `spring_brake_active`        |                                                                          |
| `supply_pressure`            |                                                                          |

### Physics_Output_General

| Field               | Values |
| ------------------- | ------ |
| `cab_light`         |        |
| `radio_on_lamp`     |        |
| `speed_ctrl_status` |        |

## 36WEd Impuls 2

Source: <https://wiki.simrail.eu/en/MQTT/Trains/Impuls2>

### Physics_Input_Impuls

| Field                    | Values                                                                                                                                                                                         |
| ------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `active_cab`             | 0 = deactivate cabin; 1 = activate cabin                                                                                                                                                       |
| `airtight_test_rq`       | 0 = disabled; 1 = enabled                                                                                                                                                                      |
| `battery`                | -1 = disable; 0 = default position; 1 = enable                                                                                                                                                 |
| `cablight`               | Range between 0 and 1                                                                                                                                                                          |
| `cablight_pow`           | Range between 0.25 and 1.0                                                                                                                                                                     |
| `dashboard_l_pow`        | Range 0.025–1.0                                                                                                                                                                                |
| `dashboard_light`        | 0 = disabled; 1 = enabled                                                                                                                                                                      |
| `dashboard_light_pow`    | Range between 0 and 1                                                                                                                                                                          |
| `dashboard_lights_l`     | 0 = disabled; 1 = enabled                                                                                                                                                                      |
| `dashboard_lights_l_pow` | Range 0.025–1.0                                                                                                                                                                                |
| `decouple`               | 0 = default; 1 = decouple                                                                                                                                                                      |
| `direction_rq`           | 1 = forward; 2 = neutral; -1 = backward; Note: should be set to 0 after the button returns to its original position                                                                            |
| `door_close`             | 1 = pressed; 0 = default position (returns to 0 when the button returns to its original position)                                                                                              |
| `door_left`              | 1 = pressed; 0 = default position (returns to 0 when the button returns to its original position)                                                                                              |
| `door_right`             | 1 = pressed; 0 = default position (returns to 0 when the button returns to its original position)                                                                                              |
| `drive_handle`           | From -1.001 (brake) to 1.0 (full acceleration), where 0 is neutral                                                                                                                             |
| `emergency_brake_bt`     | -1 = released; 1 = pressed                                                                                                                                                                     |
| `flash_alarm_bt`         | 0 = disabled; 1 = enabled                                                                                                                                                                      |
| `green_loop_override_rq` | 0 = disabled; 1 = enabled                                                                                                                                                                      |
| `horn`                   | 2 = high tone; 0 = neutral position; 1 = low tone                                                                                                                                              |
| `horn_l`                 | 2 = high tone; 0 = neutral position; 1 = low tone                                                                                                                                              |
| `horn_pedal`             | 0 = released; 1 = pressed                                                                                                                                                                      |
| `instrument_light_pow`   | Range between 0.25 and 1                                                                                                                                                                       |
| `light_pos`              | 0 = disabled; 1 = train front marking (dimmed); 2 = normal drive; 3 = shunting (end of the train); 4 = shunting; 5 = drive on left track; 6 = emergency stop; 7 = marking the end of the train |
| `main_brake`             | 0 = high flow charge; 1 = driving position; 2 = decrease brake force (unstable); 3 = maintain brake force; 4 = increase brake force (unstable); 5 = emergency braking                          |
| `main_switch`            | 1 = activate; 0 = default position                                                                                                                                                             |
| `pantograph_set`         | 0 = none; 1 = front; 2 = back; 3 = both                                                                                                                                                        |
| `pantograph_set_rq`      | 2 = raise; 1 = default (neutral); 0 = lower                                                                                                                                                    |
| `sanding_rq`             | 0 = default position (should return to this position); 1 = active                                                                                                                              |
| `security_system_button` | 1 = pressed; 0 = default position (returns to 0 when the button returns to its normal position)                                                                                                |
| `shp_isolation`          | 0 = enabled; 1 = disabled                                                                                                                                                                      |
| `shunting_mode_rq`       | 0 = disabled; 1 = enabled                                                                                                                                                                      |
| `signal_lamps_dim`       | 1 = disabled; 0.5 = dimmed                                                                                                                                                                     |
| `speed_ctrl_rq`          | 0 = released; 1 = pressed                                                                                                                                                                      |
| `springbrake_off`        | 1 = pressed; 0 = default position                                                                                                                                                              |
| `springbrake_on`         | 1 = pressed; 0 = default position                                                                                                                                                              |
| `unlock_brake_pipe`      | 1 = pressed; 0 = default position (returns to 0 when the button returns to its normal position)                                                                                                |
| `washer`                 | 1 = pressed; 0 = default position (returns to 0 when the button returns to its normal position)                                                                                                |
| `whistle`                | 0 = default; 1 = sound a whistle                                                                                                                                                               |
| `windscreen_heating`     | 0 = disabled; 1 = manual; 2 = automatic                                                                                                                                                        |
| `wiper`                  | 0 = disabled; 1 = mode 3; 2 = mode 1; 3 = mode 2                                                                                                                                               |

### Physics_Input_General

| Field               | Values                                   |
| ------------------- | ---------------------------------------- |
| `etcs_ack_button`   | -1 = button released; 1 = button pressed |
| `etcs_isolation_rq` | -1 = unisolate; 1 = isolate              |

### Physics_Output_Impuls

| Field                  | Values                                                                 |
| ---------------------- | ---------------------------------------------------------------------- |
| `alerter_lit`          |                                                                        |
| `battery_status`       |                                                                        |
| `battery_voltage`      | V                                                                      |
| `brakecyl_pressure`    | bar                                                                    |
| `brakepipelocked`      |                                                                        |
| `cabin_light_on`       |                                                                        |
| `charger_current`      | A                                                                      |
| `dashboard_light_l_on` | Range of values between 0.25 and 1.0 when turned on, 0 when turned off |
| `dashboard_light_on`   | Range of values between 0.25 and 1.0 when turned on, 0 when turned off |
| `direction_backward`   |                                                                        |
| `direction_forward`    |                                                                        |
| `direction_neutral`    |                                                                        |
| `door_left_allowed`    | 0 = not allowed; 1 = allowed                                           |
| `door_right_allowed`   | 0 = not allowed; 1 = allowed                                           |
| `green_loop_override`  | 0 = disabled; 1 = enabled                                              |
| `half_train_off`       | (unverified on the wiki)                                               |
| `instrument_light_on`  | Range of values between 0.25 and 1.0 when turned on, 0 when turned off |
| `mirrors_close`        | (unverified on the wiki)                                               |
| `pipe_pressure`        | bar                                                                    |
| `shp`                  |                                                                        |
| `shunting_mode`        | 0 = disabled; 1 = enabled                                              |
| `spring_brake_active`  |                                                                        |
| `supply_pressure`      | bar                                                                    |

### Physics_Output_General

| Field            | Values                    |
| ---------------- | ------------------------- |
| `etcs_ack_light` | 0 = No; 1 = Yes           |
| `radio_on_lamp`  | 0 = disabled; 1 = enabled |
