//! MQTT client of the game. Protocol notes: docs/8-simrail.mdx and docs/9-maszyna.mdx.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use rumqttc::{Client, Event, MqttOptions, Packet, QoS, SubscribeFilter};

use crate::events::{Event as Told, Held};
use crate::models::{
    AxisMapping, ButtonMapping, ButtonType, ControlRole, ControllerProfile, ControllerState, Game,
    KNOB_AXIS, ReportedLever, SimulatorState, now_ms, place_on_axis, same_value, to_game,
};
use crate::settings::BridgeMode;
use crate::state::{AppState, Bridge, Leaving, Rest, SentRelease};

// shortcut: the game must run on this PC, add a host setting when someone uses two machines
const HOST: &str = "127.0.0.1";
const TYPE_FLOAT: u8 = 0x01;
const TYPE_BOOLEAN: u8 = 0x03;
const TYPE_INTEGER: u8 = 0x04;

/// The broker exists only during a game session, so keep retrying.
const RETRY: Duration = Duration::from_secs(2);
/// A game that does not answer for this long is gone.
const KEEP_ALIVE: Duration = Duration::from_secs(5);
/// Time for the game to change the cab, or to settle after a connect, before it gets the levers again.
const RESEND: Duration = Duration::from_secs(1);

/// Stop the running client, then start a new one if the bridge is in MQTT mode.
/// Call after the bridge mode or the active profile changes, and `link_lost` before it.
pub fn restart(app: &Bridge) {
    let mut s = app.lock();

    let (client, leaving) = (s.mqtt_client.take(), s.mqtt_cancel.take());
    if let Some(leaving) = &leaving {
        leaving.now.store(true, Ordering::Relaxed);
    }
    if let Some((client, leaving)) = client.zip(leaving) {
        // When the queue is full, `run` does it as soon as there is room.
        leave(&client, &leaving);
    }
    s.mqtt_connected = false;
    keep_emergency_brakes(&mut s);
    s.last_buttons = None;
    s.switched_on.clear();
    s.drive_held.clear();
    s.given_power.clear();
    s.resend_levers = None;
    s.unheard.clear();
    s.reported_cab = None;
    s.simulator_state = SimulatorState::default();
    emit_connected(app, false);
    emit_state(app, &s.simulator_state);
    let previous = s.mqtt_thread.take();

    if s.bridge_mode != BridgeMode::Mqtt {
        return;
    }
    let mut options = MqttOptions::new("cab-bridge", HOST, s.game.port);
    options.set_keep_alive(KEEP_ALIVE);
    let (client, connection) = Client::new(options, 256);
    let cancel = Arc::new(Leaving {
        game: s.game.clone(),
        ..Leaving::default()
    });
    s.mqtt_client = Some(client.clone());
    s.mqtt_cancel = Some(Arc::clone(&cancel));

    let app = app.clone();
    let thread = std::thread::Builder::new()
        .name("mqtt-client".into())
        .spawn(move || {
            // The broker ends the old connection when the new one comes: first let it send the power off.
            if let Some(previous) = previous {
                // A thread that panicked is over too.
                drop(previous.join());
            }
            run(&app, &client, connection, &cancel);
        });
    match thread {
        Ok(thread) => s.mqtt_thread = Some(thread),
        Err(e) => {
            tracing::error!(cause = %e, "The connection to the game did not start");
            (s.mqtt_client, s.mqtt_cancel) = (None, None);
        }
    }
}

/// The game still has an emergency brake that was on. The driver may let go of it before the next connect. While a lever is
/// missing, the restart is how the driver gives up waiting for it.
fn keep_emergency_brakes(s: &mut AppState) {
    let mut levers = s.missing_levers.iter();
    let given_up = levers.any(|i| s.controller_state.axis(*i).is_none());
    let profile = s.active_profile.as_ref().filter(|_| !given_up);
    s.mqtt_sent
        .retain(|topic, sent| profile.is_some_and(|p| is_emergency(p, topic, *sent)));
    if s.mqtt_sent.is_empty() {
        s.missing_levers.clear();
    }
}

/// What the full queue refused, and what is still pressed on the screen, goes out with the end of this connection, because none
/// may follow to this game. Without a connection nobody knows which game comes next on the port.
pub(crate) fn leave_releases(s: &AppState) {
    if s.mqtt_connected
        && let Some(leaving) = &s.mqtt_cancel
    {
        let mut last = leaving.last();
        last.clone_from(&s.screen_releases);
        last.extend(s.unsent_releases.clone());
    }
}

/// Says the last words and goodbye. False while the queue is full.
fn leave(client: &Client, leaving: &Leaving) -> bool {
    let mut last = leaving.last();
    last.retain(|topic, value| !try_send(client, &leaving.game, topic, to_game(*value)));
    last.is_empty() && client.try_disconnect().is_ok()
}

fn run(app: &Bridge, client: &Client, mut connection: rumqttc::Connection, cancel: &Leaving) {
    let mut left = false;
    loop {
        // Longer than rumqttc takes to connect: this timeout would start the connecting over.
        let event = match connection.recv_timeout(Duration::from_secs(10)) {
            Ok(event) => event,
            Err(rumqttc::RecvTimeoutError::Timeout) if !cancel.now.load(Ordering::Relaxed) => {
                continue;
            }
            Err(_) => break,
        };

        let mut s = app.lock();
        // Checked under the lock: a newer client may own the state by now.
        if cancel.now.load(Ordering::Relaxed) {
            drop(s);
            // What waits is still sent, the disconnect is the last of it.
            if event.is_err() {
                break;
            }
            // `restart` could not ask for it when the queue was full.
            left = left || leave(client, cancel);
            continue;
        }

        match event {
            Ok(Event::Incoming(Packet::ConnAck(_))) => broker_connected(app, &mut s, client),
            Ok(Event::Incoming(Packet::Publish(message))) => {
                if heard(&mut s, message.topic, &message.payload) {
                    emit_state(app, &s.simulator_state);
                }
            }
            // At least every few seconds, also without a desk.
            Ok(event) => {
                if event == Event::Incoming(Packet::PingResp) {
                    game_answered(&mut s);
                }
                send_later(&mut s);
            }
            Err(e) => {
                if s.mqtt_connected {
                    tracing::warn!(cause = %e, "MQTT connection lost");
                    connection_lost(app, &mut s, &mut connection);
                }
                drop(s);
                std::thread::sleep(RETRY);
            }
        }
    }
}

/// Listens for what the profile asks for and starts with the levers.
fn broker_connected(app: &Bridge, s: &mut AppState, client: &Client) {
    tracing::info!(game = %s.game.id, "Connected to the MQTT broker of the game");
    let mut topics = s.active_profile.as_ref().map_or_default(subscriptions);
    if !s.game.cab_topic.is_empty() {
        let cab = SubscribeFilter::new(s.game.cab_topic.clone(), QoS::AtMostOnce);
        topics.push(cab);
    }
    if !topics.is_empty()
        && let Err(e) = client.try_subscribe_many(topics)
    {
        tracing::error!(cause = %e, "MQTT subscribe failed");
    }
    connected(s);
    emit_connected(app, true);
}

fn connection_lost(app: &Bridge, s: &mut AppState, connection: &mut rumqttc::Connection) {
    s.mqtt_connected = false;
    s.reported_cab = None;
    // What was sent since the connection broke would be the first the game hears after the next one.
    connection.eventloop.clean();
    emit_connected(app, false);
    s.simulator_state = SimulatorState::default();
    emit_state(app, &s.simulator_state);
}

/// Takes a message of the game. True when it changes what the desk shows.
fn heard(s: &mut AppState, topic: String, payload: &[u8]) -> bool {
    if !topic.is_empty() && topic == s.game.cab_topic {
        cab_reported(s, payload);
    }
    if payload.is_empty() {
        // The value is gone, as with a gauge that the new vehicle does not have.
        let lamp = s.simulator_state.lamps.remove(&topic).is_some();
        let gauge = s.simulator_state.gauges.remove(&topic).is_some();
        fit_levers(s);
        return gauge || lamp;
    }
    let Some(value) = decode(payload) else {
        return false;
    };
    reported(s, topic, value);
    fit_levers(s);
    true
}

/// The game told about the levers of its vehicle. One with another range, or one that is not there, has to go to zero before it
/// gives power.
fn fit_levers(s: &mut AppState) {
    let values = &s.simulator_state.gauges;
    let axes = s.active_profile.iter_mut().flat_map(|p| &mut p.axes);
    for axis in axes.filter(|a| a.reported.is_some()) {
        let before = running(axis);
        let another = axis.fit(values);
        if (another || !axis.is_there(values)) && axis.power_off().is_some() {
            s.drive_held.insert(axis.mqtt_topic.clone());
        }
        // A brake that was let go of stays at running, wherever that is now. Another value was meant as it is.
        let now = running(axis);
        if same_in_game(before, now) {
            continue;
        }
        let topic = &axis.mqtt_topic;
        if let Some(waiting) = s.unsent_releases.get_mut(topic)
            && same_in_game(*waiting, before)
        {
            *waiting = now;
        }
        if let Some(release) = s.sent_releases.get_mut(topic)
            && same_in_game(release.value, before)
        {
            release.value = now;
            // Later it may be the valve of another vehicle, whose brake stays as it is.
            if release.at.elapsed() < RESEND {
                s.unsent_releases.entry(topic.clone()).or_insert(now);
            }
        }
    }
}

/// Where a brake runs: as the game told it, else as in the profile.
fn running(axis: &AxisMapping) -> f64 {
    axis.service().map_or(axis.output_min, |s| s.running)
}

/// Before another vehicle is chosen: what the game told about the levers of this one is gone with it.
pub(crate) fn forget_levers(s: &mut AppState) {
    s.simulator_state.gauges.clear();
    fit_levers(s);
}

/// The game told which cab the driver is in, in its own words: only a change counts. The lamps and gauges stay, because the
/// game sends only what is different in the other cab.
fn cab_reported(s: &mut AppState, payload: &[u8]) {
    if s.reported_cab.as_deref() != Some(payload) {
        s.reported_cab = Some(payload.to_vec());
        cab_changed(s);
    }
}

/// The game told a value: for a gauge, and for a lamp that is lit above its threshold.
fn reported(s: &mut AppState, topic: String, value: f64) {
    let mut leds = s.active_profile.iter().flat_map(|p| &p.leds);
    if let Some(led) = leds.find(|led| led.mqtt_topic == topic) {
        let lit = value > led.threshold;
        s.simulator_state.lamps.insert(topic.clone(), lit);
    }
    s.simulator_state.gauges.insert(topic, value);
    s.simulator_state.timestamp = now_ms();
}

/// The game heard everything from before the ping that it answers. Twice the time, because a message may have waited in the queue.
fn game_answered(s: &mut AppState) {
    s.sent_releases
        .retain(|_, release| release.at.elapsed() < 2 * KEEP_ALIVE);
}

/// Nobody knows what the game has now. It gets power only after the lever was at zero.
pub(crate) fn connected(s: &mut AppState) {
    // What the last session told about its levers is gone.
    fit_levers(s);
    let profile = s.active_profile.as_ref();
    let buttons = profile.map_or_default(|p| &p.buttons[..]);
    let axes = profile.map_or_default(|p| &p.axes[..]);
    // A button held when the connection broke: publish() lets go of it, unless it is still held. What a lever gave is known as
    // long as the lever has no position: it may have braked.
    s.mqtt_sent.retain(|topic, sent| {
        let mut momentary = buttons
            .iter()
            .filter(|b| b.button_type == ButtonType::Momentary);
        axes.iter().any(|a| a.mqtt_topic == *topic)
            || momentary.any(|b| {
                b.topics().any(|t| t == topic)
                    && same_value(to_game(b.value_on).into(), (*sent).into())
            })
    });
    // A zero sent just before the connection broke may be lost, and without a desk no frame sends it again.
    for axis in axes {
        if let Some(sent) = s.mqtt_sent.get(&axis.mqtt_topic)
            && let Some(off) = axis.power_off()
            && (axis.has_power(*sent) || same_value(to_game(off).into(), (*sent).into()))
        {
            s.unsent_releases.insert(axis.mqtt_topic.clone(), off);
        }
    }
    // The same for what was let go of. One that was refused since then is newer.
    for (topic, release) in std::mem::take(&mut s.sent_releases) {
        s.unsent_releases.entry(topic).or_insert(release.value);
    }
    s.last_buttons = None;
    s.switched_on.clear();
    s.mqtt_connected = true;
    s.unheard = profile.map_or_default(unheard);
    cab_changed(s);
    send_later(s);
}

/// The levers and emergency brakes: a new session or another cab has to hear them again.
fn unheard(profile: &ControllerProfile) -> HashSet<String> {
    let levers = profile.axes.iter().map(|a| &a.mqtt_topic);
    let brakes = profile
        .buttons
        .iter()
        .flat_map(|b| b.topics().filter(|t| brakes(profile, b, t)));
    levers.chain(brakes).cloned().collect()
}

/// Whether the driver has to move a lever to zero before it gives power.
pub fn waits_for_zero(s: &AppState, controls: &ControllerState) -> bool {
    held(s, controls).is_some()
}

/// What the driver has to move to zero first.
pub fn held(s: &AppState, controls: &ControllerState) -> Option<Held> {
    let axes = s.active_profile.iter().flat_map(|p| &p.axes);
    let waiting =
        axes.filter(|a| s.drive_held.contains(&a.mqtt_topic) && controls.axis(a.index).is_some());
    let held = waiting.map(|a| {
        if a.index == KNOB_AXIS {
            Held::Knob
        } else {
            Held::Lever
        }
    });
    held.reduce(|a, b| if a == b { a } else { Held::Lever })
}

/// A lever that was held gives power again once it stands at zero. The game hears that zero in any case: there is one
/// that takes no power before it. Returns the topics whose zero has to go out now.
fn free_levers_at_zero(s: &mut AppState, controls: &ControllerState) -> Vec<String> {
    let mut freed = Vec::new();
    let Some(profile) = &s.active_profile else {
        return freed;
    };
    // A button can override the published value, but cannot move the physical lever.
    s.drive_held.retain(|topic| {
        let mut axes = profile.axes.iter();
        let axis = axes.find(|a| a.mqtt_topic == *topic);
        axis.is_some_and(|a| {
            // Without a game nothing is told, and nothing is sent. The next connect holds the lever again.
            let there = !s.mqtt_connected || a.is_there(&s.simulator_state.gauges);
            let held = !there || axis_value(a, controls).is_none_or(|value| a.has_power(value));
            // An emergency brake that is kept on this topic is no zero, and stays.
            if !held && emergency_sent(profile, topic, &s.mqtt_sent).is_none() {
                s.unheard.insert(topic.clone());
                freed.push(topic.clone());
            }
            held
        })
    });
    freed
}

/// After a restart the desk knows neither its levers nor the emergency brake at the end of one: until all are back, that brake
/// stays on. A driver who pulls it again also decides when to let go.
fn find_missing_levers(s: &mut AppState, controls: &ControllerState) {
    s.missing_levers.retain(|i| controls.axis(*i).is_none());
    let Some(profile) = &s.active_profile else {
        return;
    };
    // On some vehicles the end of the brake lever is the emergency brake.
    let at_its_end = |a: &AxisMapping| {
        axis_value(a, controls).is_some_and(|v| is_emergency(profile, &a.mqtt_topic, v))
    };
    let pulled = emergency(profile, controls.buttons) != 0 || profile.axes.iter().any(at_its_end);
    if pulled && !s.missing_levers.is_empty() {
        s.missing_levers.clear();
        // The driver may have released it in the game meanwhile.
        let kept = s.mqtt_sent.keys();
        let kept = kept.filter(|t| emergency_sent(profile, t, &s.mqtt_sent).is_some());
        s.unheard.extend(kept.cloned());
    }
}

/// A drive lever that disappeared (its type was changed, or it was reset) gives no power any more, and none when it is back
/// before it was at zero. Nobody knows where it was moved meanwhile.
fn hold_lost_levers(s: &mut AppState, controls: &ControllerState) {
    let mut stuck = false;
    for axis in s.active_profile.iter().flat_map(|p| &p.axes) {
        let gone = controls.axis(axis.index).is_none();
        let used = s.mqtt_sent.contains_key(&axis.mqtt_topic);
        if gone && used && axis.power_off().is_some() {
            let new = s.drive_held.insert(axis.mqtt_topic.clone());
            stuck |= new && axis.reported.is_some();
        }
    }
    // Its zero may not do before the shunt field is off, see `repeat_zeros`.
    if stuck {
        take_power_back(s);
    }
}

/// The zero of every lever that is held.
fn send_zeros(s: &mut AppState, controls: &ControllerState) {
    let (Some(profile), Some(client)) = (&s.active_profile, &s.mqtt_client) else {
        return;
    };
    for axis in &profile.axes {
        let braked = !s.missing_levers.is_empty()
            && emergency_sent(profile, &axis.mqtt_topic, &s.mqtt_sent).is_some();
        if braked || !s.drive_held.contains(&axis.mqtt_topic) {
            continue;
        }
        let sent = s.mqtt_sent.get(&axis.mqtt_topic);
        // The screen may have given power while the lever was away.
        let other =
            s.unheard.contains(&axis.mqtt_topic) || s.given_power.contains(&axis.mqtt_topic);
        // A lever without a position may have braked: its zero would let go of that.
        let again = other && controls.axis(axis.index).is_some();
        let Some(off) = axis.power_off() else {
            continue;
        };
        let powered = sent.is_some_and(|v| axis.has_power(*v));
        if !powered && (brakes_now(axis, controls) || !again && sent.is_some()) {
            continue;
        }
        if try_send(client, &s.game, &axis.mqtt_topic, to_game(off)) {
            s.unheard.remove(&axis.mqtt_topic);
            s.mqtt_sent.insert(axis.mqtt_topic.clone(), to_game(off));
            s.given_power.remove(&axis.mqtt_topic);
        } else if s.given_power.contains(&axis.mqtt_topic) {
            // At zero the lever is free, and its value is the one that the game had from it before.
            s.unsent_releases.insert(axis.mqtt_topic.clone(), off);
        }
    }
}

/// Whether a combined lever brakes. It can be held then only while the game has not told about it.
fn brakes_now(axis: &AxisMapping, controls: &ControllerState) -> bool {
    let off = axis.power_off().map(to_game);
    let value = axis_value(axis, controls);
    value.is_some_and(|v| !axis.has_power(v) && !same_value(v.into(), off.unwrap_or(v).into()))
}

/// Send the controls that changed since the last frame. After a connect only the levers and a held emergency brake are sent:
/// replaying every switch would operate the cab on its own.
pub fn publish(s: &mut AppState, controls: &ControllerState) {
    let freed = free_levers_at_zero(s, controls);
    find_missing_levers(s, controls);
    if !s.mqtt_connected {
        return;
    }
    // Before anything newer on the same topics.
    send_later(s);
    hold_lost_levers(s, controls);
    if s.resend_levers.is_some_and(|at| Instant::now() >= at) {
        s.resend_levers = None;
        s.unheard = s.active_profile.as_ref().map_or_default(unheard);
    }
    send_zeros(s, controls);
    let (Some(profile), Some(client)) = (&s.active_profile, &s.mqtt_client) else {
        return;
    };
    let mut cab = false;
    for mut output in outputs(profile, controls) {
        if !s.missing_levers.is_empty()
            && let Some(on) = emergency_sent(profile, &output.topic, &s.mqtt_sent)
        {
            (output.value, output.emergency) = (on, true);
            output.pressed |= s.from_button.contains(&output.topic);
        }
        let power = !output.is_axis && profile.has_power(&output.topic, output.value);
        // Without the lever a button on its topic can still be let go of.
        let waits = s.drive_held.contains(&output.topic) && (output.is_axis || power);
        let held = waits && !output.emergency;
        let unknown = drive_is_unknown(profile, controls, &output.topic);
        if held || power && (waits_for_zero(s, controls) || unknown && output.pressed) {
            continue;
        }
        let previous = s.mqtt_sent.get(&output.topic).copied();
        let gave = previous.is_some_and(|v| profile.has_power(&output.topic, v));
        if output.is_axis && unknown && !gave && profile.has_power(&output.topic, output.value) {
            // The lever of a cruise control: it has to be at its off once more.
            s.drive_held.insert(output.topic);
            continue;
        }
        let again = (output.is_axis || output.emergency) && s.unheard.contains(&output.topic);
        if previous == Some(output.value) && !again {
            remember(&mut s.from_button, &output.topic, output.pressed);
            continue;
        }
        // Only what the button did is undone. A switch on the same topic keeps its value, and a brake stays when the lever of
        // this topic is not there.
        let undo =
            s.from_button.contains(&output.topic) && (output.on.is_none() || previous == output.on);
        let gives = output.is_axis || output.pressed || output.emergency;
        let known = previous.is_some() || output.on.is_some();
        if known && !gives && !undo {
            continue;
        }
        let baseline = previous.is_none() && !output.is_axis && !output.emergency;
        if baseline || try_send(client, &s.game, &output.topic, output.value) {
            if !baseline && profile.is_cab(&output.topic) {
                cab = true;
            }
            if !baseline {
                s.unheard.remove(&output.topic);
                s.unsent_releases.remove(&output.topic);
                s.screen_releases.remove(&output.topic);
                s.sent_releases.remove(&output.topic);
                if !output.is_axis && !output.pressed && !output.emergency {
                    let release = SentRelease::now(output.value.into());
                    s.sent_releases.insert(output.topic.clone(), release);
                }
            }
            remember(&mut s.given_power, &output.topic, power);
            remember(&mut s.from_button, &output.topic, output.pressed);
            s.mqtt_sent.insert(output.topic, output.value);
        } else if freed.contains(&output.topic) {
            // The game never heard its zero: lost now, it would come back unknown.
            s.drive_held.insert(output.topic);
        }
    }
    if cab {
        cab_changed(s);
    }
    press_buttons(s, controls);
}

/// Lit buttons the desk itself knows, as bits: the game reports neither the cab nor the pantographs or the cruise control, so
/// their buttons show the last command. None without such buttons.
pub fn own_lamps(s: &AppState) -> Option<u64> {
    let mut buttons = unreported(s.active_profile.as_ref()?).peekable();
    buttons.peek()?;
    let lit = buttons.filter(|b| s.switched_on.contains(&b.mqtt_topic));
    let bits = lit.filter_map(|b| 1u64.checked_shl(b.index.into()));
    Some(bits.fold(0, |all, bit| all | bit))
}

/// Buttons that switch the cab, the pantographs or the cruise control by turns. Where a lever gives the cruise control, that one
/// decides.
pub fn unreported(profile: &ControllerProfile) -> impl Iterator<Item = &ButtonMapping> {
    let all = profile.buttons.iter();
    all.filter(|b| {
        let topic = &b.mqtt_topic;
        b.button_type == ButtonType::Switch
            && b.extra.state_topic.is_empty()
            && match b.role_on(topic) {
                Some(ControlRole::Cab | ControlRole::Pantographs) => true,
                Some(ControlRole::Cruise) => profile.axes.iter().all(|a| a.mqtt_topic != *topic),
                _ => false,
            }
    })
}

fn uses(button: &ButtonMapping, topic: &str) -> bool {
    button.extra.off_topic == topic || button.topics().any(|t| t == topic)
}

/// Something with such a button was switched on the screen: the button goes on from there. It is on while one of its topics is.
pub fn switched_on_screen(s: &mut AppState, topic: &str, value: f64) {
    let Some(profile) = &s.active_profile else {
        return;
    };
    let Some(b) = unreported(profile).find(|b| uses(b, topic)) else {
        return;
    };
    s.mqtt_sent.insert(topic.to_owned(), to_game(value));
    let is_on = |t: &String| {
        let sent = s.mqtt_sent.get(t);
        let off = to_game(b.value_off);
        sent.is_some_and(|v| {
            !same_value((*v).into(), off.into()) && Some(*v) != b.extra.rest.map(to_game)
        })
    };
    let on = if profile.power_off(topic).is_some() {
        // Every value above the lowest one, also one that the button does not have.
        profile.has_power(topic, to_game(value))
    } else if b.extra.off_topic.is_empty() {
        b.topics().any(is_on)
    } else {
        b.extra.off_topic != topic
    };
    if on {
        s.switched_on.insert(b.mqtt_topic.clone());
    } else {
        s.switched_on.remove(&b.mqtt_topic);
    }
}

/// The other cab does not know the levers yet: send them again soon. Power only after the lever was at zero.
fn cab_changed(s: &mut AppState) {
    take_power_back(s);
    s.resend_levers = Some(Instant::now() + RESEND);
    // The last publication can be a brake override. Only a fresh axis sample can unlock power.
    let axes = s.active_profile.iter().flat_map(|p| &p.axes);
    s.drive_held.extend(
        axes.filter(|a| a.power_off().is_some() && !a.mqtt_topic.is_empty())
            .map(|a| a.mqtt_topic.clone()),
    );
}

/// Switch off what gave power without a lever.
fn take_power_back(s: &mut AppState) {
    for topic in s.given_power.clone() {
        let profile = s.active_profile.as_ref();
        if let Some(off) = profile.and_then(|p| p.power_off(&topic)) {
            switch_off(s, &topic, off);
        } else {
            s.given_power.remove(&topic);
        }
    }
}

/// Takes the power of a lever or of a cruise control away, now or as soon as the game takes it.
fn switch_off(s: &mut AppState, topic: &str, off: f64) {
    if release(s, topic, off) {
        s.mqtt_sent.insert(topic.to_owned(), to_game(off));
        // The next press of its button switches it on.
        s.switched_on.remove(topic);
    }
}

/// Whether the game gets the same command for both values.
fn same_in_game(a: f64, b: f64) -> bool {
    same_value(to_game(a).into(), to_game(b).into())
}

/// What the game did not take before. Not only with a frame: the desk may be gone.
fn send_later(s: &mut AppState) {
    if !s.mqtt_connected {
        return;
    }
    let mut waiting: Vec<_> = std::mem::take(&mut s.unsent_releases).into_iter().collect();
    // The levers last: there is a vehicle whose controller stays while its shunt field is on.
    let is_lever = |t: &String| {
        let mut axes = s.active_profile.iter().flat_map(|p| &p.axes);
        axes.any(|a| a.mqtt_topic == *t)
    };
    waiting.sort_by_key(|(topic, _)| is_lever(topic));
    for (topic, value) in waiting {
        let profile = s.active_profile.as_ref();
        // It may come from another vehicle, whose zero can be power here. Only what a button here lets go with stays as it is.
        let let_go = profile.is_some_and(|p| {
            let mut buttons = p.buttons.iter();
            !p.has_power(&topic, to_game(value))
                && buttons.any(|b| {
                    b.topics().any(|t| *t == topic)
                        && (same_in_game(b.value_off, value)
                            || b.extra.rest.is_some_and(|rest| same_in_game(rest, value)))
                })
        });
        // What the screen did on the topic of a lever is not noted, or the lever would answer with its position.
        let lever = profile.is_some_and(|p| p.axes.iter().any(|a| a.mqtt_topic == topic));
        let noted = !lever || s.from_button.contains(&topic);
        if let Some(off) = profile.and_then(|p| p.power_off(&topic)) {
            switch_off(s, &topic, if let_go { value } else { off });
        } else if release(s, &topic, value)
            && noted
            && let Some(sent) = s.mqtt_sent.get_mut(&topic)
        {
            *sent = to_game(value);
        }
    }
}

#[must_use]
fn try_send(client: &Client, game: &Game, topic: &str, value: f32) -> bool {
    let kind: &[u8] = if game.typed_values {
        &[TYPE_FLOAT]
    } else {
        &[]
    };
    let payload = [kind, &value.to_le_bytes()].concat();
    let sent = client.try_publish(topic, QoS::AtMostOnce, false, payload);
    if let Err(e) = &sent {
        tracing::warn!(cause = %e, topic, "Could not send to the game");
    }
    sent.is_ok()
}

/// Send one value from the controller's screen. False when it did not go out. The buttons keep their own memory of sent values:
/// touching it would make a switch on the same topic send its position again.
pub fn send(s: &mut AppState, topic: &str, value: f64) -> bool {
    // MQTT forbids an empty topic: the broker would close the connection. It is a control without MQTT.
    let connected = s.mqtt_connected && !topic.is_empty();
    let client = s.mqtt_client.as_ref().filter(|_| connected);
    let sent = client.is_some_and(|c| try_send(c, &s.game, topic, to_game(value)));
    if sent {
        s.unheard.remove(topic);
        s.unsent_releases.remove(topic);
        s.screen_releases.remove(topic);
        s.sent_releases.remove(topic);
    }
    let profile = s.active_profile.as_ref();
    if sent && profile.is_some_and(|p| p.is_cab(topic)) {
        cab_changed(s);
    }
    sent
}

/// Lets go of something, or takes its power away. Without it the game goes on with it, so it goes out later when it cannot go out
/// now.
pub fn release(s: &mut AppState, topic: &str, value: f64) -> bool {
    let sent = give(s, topic, value);
    if sent {
        s.sent_releases
            .insert(topic.to_owned(), SentRelease::now(value));
    } else if !topic.is_empty() {
        // An empty topic is a control without MQTT.
        s.unsent_releases.insert(topic.to_owned(), value);
    }
    sent
}

/// Send what the driver chose on the desk's screen. No power while a lever still has to go to zero.
#[must_use]
pub fn send_from_screen(s: &mut AppState, topic: &str, value: f64) -> bool {
    !too_early(s, &s.controller_state, topic, value) && give(s, topic, value)
}

/// Lets go of a function of the screen, unless the game has a newer value on its topic, as from a brake lever.
pub fn release_from_screen(s: &mut AppState, topic: &str) {
    let Some(off) = s.screen_releases.remove(topic) else {
        return;
    };
    let profile = s.active_profile.as_ref();
    let noted = profile.is_some_and(|p| unreported(p).any(|b| uses(b, topic)));
    let power = profile.is_some_and(|p| p.power_off(topic).is_some());
    // A button that does the same has to send its press again. Other topics stay as they are: a lever would answer with its
    // position.
    if release(s, topic, off)
        && noted
        && let Some(sent) = s.mqtt_sent.get_mut(topic)
    {
        *sent = to_game(off);
        if power {
            switched_on_screen(s, topic, off);
        }
    }
}

/// Whether a value would give power while a lever still has to go to zero, or while nobody knows where the drive lever stands.
fn too_early(s: &AppState, controls: &ControllerState, topic: &str, value: f64) -> bool {
    let Some(profile) = &s.active_profile else {
        return false;
    };
    profile.has_power(topic, to_game(value))
        && (waits_for_zero(s, controls) || drive_is_unknown(profile, controls, topic))
}

/// Whether a drive lever has no position, for something that gives power beside it: a cruise control.
fn drive_is_unknown(profile: &ControllerProfile, controls: &ControllerState, topic: &str) -> bool {
    let drives = || profile.axes.iter().filter(|a| a.drives());
    drives().all(|a| a.mqtt_topic != topic) && drives().any(|a| controls.axis(a.index).is_none())
}

/// Send one value that does not come from a lever, and remember whether it gave power. To switch the power off is a release.
#[must_use]
fn give(s: &mut AppState, topic: &str, value: f64) -> bool {
    let profile = s.active_profile.as_ref();
    let power = profile.is_some_and(|p| p.has_power(topic, to_game(value)));
    let off = profile.and_then(|p| p.power_off(topic));
    let sent = send(s, topic, value);
    if sent {
        let gave = s.given_power.contains(topic);
        remember(&mut s.given_power, topic, power);
        if gave && !power {
            repeat_zeros(s);
        }
    } else if off.is_some_and(|off| same_in_game(off, value)) && !topic.is_empty() {
        s.unsent_releases.insert(topic.to_owned(), value);
    }
    sent
}

/// What gave power beside the levers is off. There is a vehicle whose controller could not go to zero before, so the levers that
/// stand there say it again. Only those of a profile for many vehicles, where the game tells about the lever.
fn repeat_zeros(s: &mut AppState) {
    let axes = s.active_profile.iter().flat_map(|p| &p.axes);
    let zeros = axes.filter(|a| a.drives() && a.reported.is_some());
    let zeros = zeros.filter_map(|a| {
        let off = a.power_off()?;
        let sent = s.mqtt_sent.get(&a.mqtt_topic)?;
        same_value(to_game(off).into(), (*sent).into()).then(|| (a.mqtt_topic.clone(), off))
    });
    for (lever, off) in zeros.collect::<Vec<_>>() {
        release(s, &lever, off);
    }
}

fn remember(given: &mut BTreeSet<String>, topic: &str, power: bool) {
    if power {
        given.insert(topic.to_owned());
    } else {
        given.remove(topic);
    }
}

/// Whether a button is an emergency brake on this topic. On some vehicles that is a position of a lever: there its value
/// decides, so that a button with power never counts as one.
fn brakes(profile: &ControllerProfile, button: &ButtonMapping, topic: &str) -> bool {
    let lever = profile.axes.iter().find(|a| a.mqtt_topic == topic);
    lever.map_or_else(
        || button.role_on(topic) == Some(ControlRole::EmergencyBrake),
        |a| !a.has_power(to_game(button.value_on)),
    )
}

/// The emergency brakes among these buttons.
pub fn emergency(profile: &ControllerProfile, buttons: u64) -> u64 {
    let all = profile.buttons.iter();
    let all = all.filter(|b| b.topics().any(|t| brakes(profile, b, t)));
    let mask = all.filter_map(|b| 1u64.checked_shl(b.index.into()));
    buttons & mask.fold(0, |all, bit| all | bit)
}

/// The value of an emergency brake, when the game has it on this topic.
fn emergency_sent(
    profile: &ControllerProfile,
    topic: &str,
    sent: &HashMap<String, f32>,
) -> Option<f32> {
    let sent = sent.get(topic).copied();
    sent.filter(|v| is_emergency(profile, topic, *v))
}

/// Whether a value on this topic is that of an emergency brake.
fn is_emergency(profile: &ControllerProfile, topic: &str, value: f32) -> bool {
    profile.buttons.iter().any(|b| {
        same_value(to_game(b.value_on).into(), value.into())
            && b.topics().any(|t| t == topic)
            && brakes(profile, b, topic)
    })
}

/// The controller went silent: take the power away and let go of the pressed buttons. Brakes stay as they are, the emergency
/// brake until all levers have a position again.
pub fn link_lost(s: &mut AppState) {
    // A lever with stored stops comes back where it is, not step by step from where it was: on that way it would seem to pass zero.
    s.stepped_last_step.clear();
    let profile = s.active_profile.as_ref();
    let mut sent = s.mqtt_sent.keys();
    if profile.is_some_and(|p| sent.any(|t| emergency_sent(p, t, &s.mqtt_sent).is_some())) {
        let levers = (0..KNOB_AXIS).filter(|i| s.controller_state.axis(*i).is_some());
        s.missing_levers.extend(levers);
    }
    take_power_back(s);
    let Some(profile) = &s.active_profile else {
        return;
    };
    let mut changes = Vec::new();
    for axis in profile.axes.iter().filter(|a| !a.mqtt_topic.is_empty()) {
        let Some(off) = axis.power_off() else {
            continue;
        };
        s.drive_held.insert(axis.mqtt_topic.clone());
        let sent = s.mqtt_sent.get(&axis.mqtt_topic);
        if sent.is_some_and(|v| axis.has_power(*v)) {
            changes.push((axis.mqtt_topic.clone(), off));
        }
    }
    for button in &profile.buttons {
        if button.button_type == ButtonType::Momentary {
            for topic in button.topics().filter(|t| !brakes(profile, button, t)) {
                // A switch on the same topic may have sent it, and keeps it.
                let pressed = s.from_button.contains(topic);
                if pressed && s.mqtt_sent.get(topic) == Some(&to_game(button.value_on)) {
                    changes.push((topic.clone(), button.value_off));
                }
            }
        }
    }
    for (topic, value) in changes {
        if release(s, &topic, value) {
            s.mqtt_sent.insert(topic, to_game(value));
        }
    }
    // Let go of the others too. One that is still held when the link is back does nothing.
    press_buttons(s, &ControllerState::default());
    s.last_buttons = None;
}

/// Gives the value of a button that is let go of. Not when it is power that was taken back, or that the button never gave.
fn give_rest(s: &mut AppState, topic: &str, value: f64) {
    let profile = s.active_profile.as_ref();
    let power = profile.is_some_and(|p| p.has_power(topic, to_game(value)));
    let has_it = s.given_power.contains(topic) && !s.unsent_releases.contains_key(topic);
    if (!power || has_it) && release(s, topic, value) {
        s.mqtt_sent.insert(topic.to_owned(), to_game(value));
    }
}

/// Gives the rest values of the buttons that are not pressed any more, also of those let go of while the game was not connected.
/// Returns their indexes.
fn let_go_of(s: &mut AppState, now: &ControllerState) -> Vec<u8> {
    let free = s.rests.extract_if(.., |i, _| !now.is_button_pressed(*i));
    let free: BTreeMap<u8, Rest> = free.collect();
    for rest in free.values() {
        for topic in &rest.topics {
            give_rest(s, topic, rest.value);
        }
    }
    free.into_keys().collect()
}

/// Buttons that act once: "Set" sends when it is pressed, "Switch" turns a function on and off.
fn press_buttons(s: &mut AppState, now: &ControllerState) {
    let free = let_go_of(s, now);
    let Some(buttons) = s.last_buttons.replace(now.buttons) else {
        return;
    };
    // The profile is copied only when a button moved.
    let Some(profile) = s.active_profile.as_ref().filter(|_| buttons != now.buttons) else {
        return;
    };
    let before = ControllerState {
        buttons,
        ..now.clone()
    };
    for b in profile.buttons.clone().iter().filter(|b| b.acts_once()) {
        let pressed = now.is_button_pressed(b.index);
        if pressed == before.is_button_pressed(b.index) || free.contains(&b.index) {
            continue;
        }
        let topic = &b.mqtt_topic;
        let on = if b.button_type == ButtonType::Set {
            true
        } else if !pressed {
            s.switched_on.contains(topic)
        } else {
            // Unknown counts as off, so a spring brake gets applied. Without a report from the game
            // only the last press is known.
            let state = s.simulator_state.gauges.get(&b.extra.state_topic);
            let is_on = if b.extra.state_topic.is_empty() {
                s.switched_on.contains(topic)
            } else {
                state.is_some_and(|v| *v > 0.5)
            };
            !is_on
        };
        let value = match (pressed, on) {
            (true, true) => Some(b.value_on),
            (true, false) => Some(b.value_off),
            (false, _) => b.extra.rest,
        };
        let Some(value) = value else { continue };
        let topics: Vec<&String> = if !on && !b.extra.off_topic.is_empty() {
            vec![&b.extra.off_topic]
        } else {
            b.topics().collect()
        };
        // Also of an "off" that only holds the speed.
        if pressed && topics.iter().any(|t| too_early(s, now, t, value)) {
            if !on {
                // It may hold less than the game has now.
                take_power_back(s);
            }
            continue;
        }
        let (mut any, mut all) = (false, true);
        for topic in topics.iter().copied() {
            if !pressed {
                give_rest(s, topic, value);
                continue;
            }
            let sent = give(s, topic, value);
            if sent {
                s.mqtt_sent.insert(topic.clone(), to_game(value));
            }
            any |= sent;
            all &= sent;
        }
        if pressed
            && any
            && let Some(value) = b.extra.rest
        {
            let topics = topics.into_iter().cloned().collect();
            s.rests.insert(b.index, Rest { topics, value });
        }
        // A press that the game did not get means the same the next time. It is on while one of its topics is.
        if pressed && on && any {
            s.switched_on.insert(topic.clone());
        } else if pressed && !on && all {
            s.switched_on.remove(topic);
        }
    }
}

struct Output {
    topic: String,
    value: f32,
    is_axis: bool,
    /// Whether a button gives the value.
    pressed: bool,
    emergency: bool,
    /// Value of the pressed button, on the topic of a lever that is not there.
    on: Option<f32>,
}

/// What an axis gives to the game. None for a lever that is not there.
fn axis_value(axis: &AxisMapping, controls: &ControllerState) -> Option<f32> {
    let place = place_on_axis(controls.axis(axis.index)?);
    Some(to_game(axis.output_value(place)))
}

/// One value per topic. Buttons that share a topic (horn low/high, a 3-position
/// switch) form one control: the pressed one wins, else the first one's off value.
fn outputs(profile: &ControllerProfile, controls: &ControllerState) -> Vec<Output> {
    let mut out: Vec<Output> = profile
        .axes
        .iter()
        .filter(|a| !a.mqtt_topic.is_empty())
        .filter_map(|a| {
            Some(Output {
                topic: a.mqtt_topic.clone(),
                value: axis_value(a, controls)?,
                is_axis: true,
                pressed: false,
                emergency: false,
                on: None,
            })
        })
        .collect();

    // Without a lever the button goes back to running, where the game says that is.
    let let_go = |b: &ButtonMapping, topic: &String| {
        let mut levers = profile.axes.iter().filter(|a| a.mqtt_topic == *topic);
        let service = levers.find_map(AxisMapping::service);
        service.map_or(b.value_off, |s| s.running)
    };
    let held: Vec<_> = profile.buttons.iter().filter(|b| !b.acts_once()).collect();
    for button in &held {
        for topic in button.topics().filter(|t| !t.is_empty()) {
            let pressed = held
                .iter()
                .find(|b| b.topics().any(|t| t == topic) && controls.is_button_pressed(b.index));
            match out.iter_mut().find(|o| &o.topic == topic) {
                // The emergency brake at the end of the drive lever is stronger than the brake lever.
                Some(lever) if lever.is_axis => {
                    if let Some(b) = pressed {
                        lever.value = to_game(b.value_on);
                        lever.pressed = true;
                        lever.emergency = brakes(profile, b, topic);
                    }
                }
                Some(_) => {}
                None => out.push(Output {
                    topic: topic.clone(),
                    value: to_game(pressed.map_or_else(|| let_go(button, topic), |b| b.value_on)),
                    is_axis: false,
                    pressed: pressed.is_some(),
                    emergency: pressed.is_some_and(|b| brakes(profile, b, topic)),
                    on: (profile.axes.iter().any(|a| &a.mqtt_topic == topic))
                        .then_some(to_game(button.value_on)),
                }),
            }
        }
    }
    out
}

fn subscriptions(profile: &ControllerProfile) -> Vec<SubscribeFilter> {
    let reported = profile.axes.iter().filter_map(|a| a.reported.as_ref());
    let reported = reported.flat_map(ReportedLever::topics);
    let highest = profile.screen_controls.iter();
    let highest = highest.filter_map(|c| c.highest.as_ref());
    let mut topics: Vec<&String> = profile
        .leds
        .iter()
        .map(|l| &l.mqtt_topic)
        .chain(profile.gauges.iter().map(|g| &g.mqtt_topic))
        .chain(profile.buttons.iter().map(|b| &b.extra.state_topic))
        .chain(reported)
        .chain(highest)
        .filter(|t| !t.is_empty())
        .collect();
    topics.sort();
    topics.dedup();
    topics
        .into_iter()
        .map(|t| SubscribeFilter::new(t.clone(), QoS::AtMostOnce))
        .collect()
}

/// A value of the game: the byte of its type, then the value in little-endian. `SimRail` has only floats and texts.
fn decode(payload: &[u8]) -> Option<f64> {
    match *payload {
        [TYPE_FLOAT, a, b, c, d] => Some(f32::from_le_bytes([a, b, c, d]).into()),
        [TYPE_INTEGER, a, b, c, d] => Some(i32::from_le_bytes([a, b, c, d]).into()),
        [TYPE_BOOLEAN, on] => Some(f64::from(u8::from(on != 0))),
        _ => None,
    }
}

fn emit_state(app: &Bridge, state: &SimulatorState) {
    let state = state.clone();
    app.emit(&Told::Simulator(state));
}

fn emit_connected(app: &Bridge, connected: bool) {
    app.emit(&Told::Mqtt(connected));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AXIS_MAX;
    use crate::models::controller_profile::tests::reported_levers;

    fn impuls() -> ControllerProfile {
        serde_json::from_str(include_str!("../../../../profiles/impuls2.json")).unwrap()
    }

    /// The rings of these buttons show what the desk sent last, so no lamp of the game may sit in them.
    #[test]
    fn no_lamp_of_the_game_sits_in_a_button_that_lights_by_itself() {
        for profile in desks() {
            for own in unreported(&profile) {
                let lamp = profile.leds.iter().find(|l| l.button == Some(own.index));
                assert!(lamp.is_none(), "{}: {lamp:?}", profile.name);
            }
        }
    }

    fn value(axis: i32, buttons: u64, field: &str) -> f32 {
        let controls = ControllerState {
            axes: vec![axis, 0, 0, 0],
            buttons,
            timestamp: 0,
        };
        let topic = format!("physics_input_impuls/{field}");
        let found = outputs(&impuls(), &controls);
        found.iter().find(|o| o.topic == topic).unwrap().value
    }

    #[test]
    fn lever_covers_brake_neutral_and_traction() {
        assert_eq!(value(0, 0, "drive_handle"), -1.0);
        // An inverted axis rests at 8191, a normal one at 8192.
        assert_eq!(value(8191, 0, "drive_handle"), 0.0);
        assert_eq!(value(8192, 0, "drive_handle"), 0.0);
        assert_eq!(value(16383, 0, "drive_handle"), 1.0);
    }

    #[test]
    fn buttons_on_one_topic_act_as_one_control() {
        assert_eq!(value(0, 0, "horn"), 0.0);
        assert_eq!(value(0, 1 << 3, "horn"), 1.0);
        assert_eq!(value(0, 1 << 4, "horn"), 2.0);
        assert_eq!(value(0, 0, "pantograph_set_rq"), 1.0);
        assert_eq!(value(0, 1 << 7, "pantograph_set_rq"), 2.0);
        assert_eq!(value(0, 1 << 8, "pantograph_set_rq"), 0.0);
    }

    #[test]
    fn decodes_numbers_and_switches_but_no_texts() {
        assert_eq!(decode(&[1, 0, 0, 0xA0, 0x40]), Some(5.0));
        assert_eq!(decode(&[3, 0]), Some(0.0));
        assert_eq!(decode(&[3, 1]), Some(1.0));
        assert_eq!(decode(&[4, 2, 1, 0, 0]), Some(258.0));
        assert_eq!(decode(&[4, 0xFF, 0xFF, 0xFF, 0xFF]), Some(-1.0));
        let others: [&[u8]; 8] = [
            b"\x02EN57",
            b"\x02A",
            &[1, 0, 0],
            &[3],
            &[3, 0, 0, 0, 0],
            &[4, 1],
            &[5, 0, 0, 0, 0],
            &[],
        ];
        for other in others {
            assert_eq!(decode(other), None, "{other:?}");
        }
    }

    /// `MaSzyna` tells its lamps as on or off.
    #[test]
    fn a_boolean_of_the_game_lights_a_lamp() {
        let (mut s, _connection) = playing("maszyna-eu07-desk");
        for on in [1, 0] {
            assert!(heard(&mut s, "state/shp".into(), &[TYPE_BOOLEAN, on]));
            assert_eq!(s.simulator_state.lamps["state/shp"], on == 1);
        }
    }

    fn desk() -> ControllerProfile {
        serde_json::from_str(include_str!("../../../../profiles/impuls2-desk.json")).unwrap()
    }

    #[test]
    fn light_switch_sends_one_value_per_position() {
        let at = |position: i32| {
            let controls = ControllerState {
                axes: vec![8192, -1, -1, -1, -1, -1, -1, -1, position * 16383 / 7],
                buttons: 0,
                timestamp: 0,
            };
            let found = outputs(&desk(), &controls);
            let light = found.iter().find(|o| o.topic.ends_with("/light_pos"));
            light.unwrap().value
        };
        let sent: Vec<f32> = (0..8).map(at).collect();
        assert_eq!(sent, [0., 1., 2., 3., 4., 5., 6., 7.]);
    }

    /// One profile fits a desk with and without the brake lever.
    #[test]
    fn a_missing_lever_is_not_sent() {
        let sent = |axes: Vec<i32>| {
            let controls = ControllerState {
                axes,
                ..Default::default()
            };
            let all = outputs(&desk(), &controls);
            all.into_iter()
                .find(|o| o.topic.ends_with("/main_brake"))
                .map(|o| o.value)
        };
        assert_eq!(sent(vec![8192, -1]), None);
        assert_eq!(sent(vec![8192]), None);
        assert_eq!(sent(vec![8192, 0]), Some(0.0));
        assert_eq!(sent(vec![8192, 16383]), Some(5.0));
    }

    #[test]
    fn every_lever_step_reaches_the_game() {
        // One step of the AS5600 on 80 degrees of travel is about 19 units.
        let sent: Vec<f64> = (0..=16383)
            .step_by(19)
            .map(|raw| desk().axes[0].output_value(f64::from(raw) / 16383.0))
            .collect();
        assert!(sent.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(desk().axes[0].output_value(8192.0 / 16383.0), 0.0);
    }

    /// The control module has a fixed bit for each button (`Buttons` in crates/firmware/src/buttons.rs).
    #[test]
    fn desk_buttons_keep_their_bits() {
        let fields = [
            (3, "/door_left"),
            (4, "/door_close"),
            (5, "/door_right"),
            (6, "/security_system_button"),
            (7, "/sanding_rq"),
            (8, "/horn"),
            (9, "/emergency_brake_bt"),
            (10, "/horn"),
            (11, "/etcs_ack_button"),
            // Three buttons on the first module on the right.
            (36, "/main_switch"),
            (37, "/pantograph_set_rq"),
            (38, "/active_cab"),
            // The back row of the control module.
            (60, "/springbrake_on"),
            (61, "/unlock_brake_pipe"),
            (62, "/speed_ctrl_rq"),
            (63, "/shunting_mode_rq"),
        ];
        for (index, field) in fields {
            let profile = desk();
            let button = profile.buttons.iter().find(|b| b.index == index);
            assert!(button.unwrap().mqtt_topic.ends_with(field));
        }
    }

    #[test]
    fn the_highest_value_of_a_choice_is_subscribed() {
        let (s, _connection) = playing("maszyna-eu07-desk");
        let topics = subscriptions(s.active_profile.as_ref().unwrap());
        let highest = |f: &SubscribeFilter| f.path == "lever/secondcontrollerset/high";
        assert!(topics.iter().any(highest));
    }

    #[test]
    fn bundled_topics_are_complete() {
        for p in [impuls()].into_iter().chain(desks()) {
            let result = crate::profile::validate(&p);
            assert!(result.errors.is_empty(), "{}: {:?}", p.name, result.errors);
            assert!(result.warnings.is_empty(), "{:?}", result.warnings);
            assert_ne!(subscriptions(&p).len(), 0);
        }
    }

    fn desks() -> Vec<ControllerProfile> {
        let all = crate::models::controller_profile::tests::BUNDLED.iter();
        let all = all.map(|json| serde_json::from_str::<ControllerProfile>(json).unwrap());
        all.filter(|p| p.name.ends_with("-desk")).collect()
    }

    fn playing(name: &str) -> (AppState, rumqttc::Connection) {
        let (client, connection) = Client::new(MqttOptions::new("test", HOST, 1), 256);
        let profile = desks().into_iter().find(|p| p.name == name);
        let mut s = AppState {
            mqtt_client: Some(client),
            mqtt_connected: true,
            ..Default::default()
        };
        s.simulator_state.gauges = profile.as_ref().map_or_default(reported_levers);
        s.active_profile = profile;
        fit_levers(&mut s);
        s.drive_held.clear();
        (s, connection)
    }

    fn frame(lever: i32, buttons: u64) -> ControllerState {
        ControllerState {
            axes: vec![lever, -1],
            buttons,
            timestamp: 0,
        }
    }

    #[test]
    fn emergency_without_a_lever_reaches_the_mqtt_queue() {
        for name in [
            "eu07-desk",
            "ep08-desk",
            "cd163-desk",
            "en57-desk",
            "elf-desk",
        ] {
            for held_at_start in [false, true] {
                let (mut s, mut connection) = playing(name);
                let profile = s.active_profile.as_ref().unwrap();
                let button = profile
                    .buttons
                    .iter()
                    .find(|b| b.index == 9)
                    .unwrap()
                    .clone();
                let lever = if name == "elf-desk" { -1 } else { 8192 };
                if !held_at_start {
                    publish(&mut s, &frame(lever, 0));
                }
                for mask in [1 << 9, 1 << 9, 0] {
                    publish(&mut s, &frame(lever, mask));
                }
                // Drain the client channel without a broker. A baseline in mqtt_sent is not a publish.
                connection.eventloop.clean();
                let values: Vec<_> = connection
                    .eventloop
                    .pending
                    .iter()
                    .filter_map(|r| {
                        if let rumqttc::Request::Publish(p) = r
                            && p.topic == button.mqtt_topic
                        {
                            Some(f32::from_le_bytes(p.payload[..].try_into().unwrap()))
                        } else {
                            None
                        }
                    })
                    .collect();
                assert_eq!(
                    values,
                    [to_game(button.value_on), to_game(button.value_off)],
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn changing_cab_while_braking_still_requires_neutral() {
        let (mut s, _connection) = playing("elf-desk");
        publish(&mut s, &frame(16383, 1 << 9));
        cab_changed(&mut s);
        publish(&mut s, &frame(16383, 0));
        assert!(waits_for_zero(&s, &frame(16383, 0)));
        assert_ne!(s.mqtt_sent["physics_input_general/drive_handle"], 5.0);
    }

    #[test]
    fn emergency_override_cannot_unlock_traction() {
        for reset in [link_lost, cab_changed, connected] {
            let (mut s, _connection) = playing("elf-desk");
            let topic = "physics_input_general/drive_handle";
            publish(&mut s, &frame(16383, 0));
            reset(&mut s);
            publish(&mut s, &frame(16383, 1 << 9));
            assert_eq!(s.mqtt_sent[topic], 0.0);
            publish(&mut s, &frame(16383, 0));
            assert!(s.drive_held.contains(topic));
            assert!(!s.active_profile.as_ref().unwrap().axes[0].has_power(s.mqtt_sent[topic]));
            publish(&mut s, &frame(8192, 0));
            publish(&mut s, &frame(16383, 0));
            assert_eq!(s.mqtt_sent[topic], 5.0);
        }
    }

    #[test]
    fn every_vehicle_loses_its_power_with_the_link() {
        assert_eq!(desks().len(), 13);
        for profile in desks() {
            let (mut s, _connection) = playing(&profile.name);
            let drive = &profile.axes[0];
            let sent = |s: &AppState| s.mqtt_sent[&drive.mqtt_topic];
            publish(&mut s, &frame(16383, 0));
            assert!(drive.has_power(sent(&s)), "{}", profile.name);
            link_lost(&mut s);
            let off = to_game(drive.power_off().unwrap());
            assert_eq!(sent(&s), off, "{}", profile.name);
            assert!(!drive.has_power(off), "{}", profile.name);
            // Still in power when the link is back: nothing until the lever was in the middle.
            publish(&mut s, &frame(16383, 0));
            assert_eq!(sent(&s), off, "{}", profile.name);
            publish(&mut s, &frame(8192, 0));
            assert!(!drive.has_power(sent(&s)), "{}", profile.name);
            publish(&mut s, &frame(16383, 0));
            assert!(drive.has_power(sent(&s)), "{}", profile.name);
        }
    }

    /// The drive lever and the knob of the shunt field. Without a knob that was used its axis has nothing.
    fn old(lever: i32, knob: i32) -> ControllerState {
        let mut frame = frame(lever, 0);
        frame.axes.resize(9, -1);
        frame.axes[8] = knob;
        frame
    }

    #[test]
    fn the_shunt_field_goes_off_with_the_link_and_waits_for_zero() {
        for name in ["eu07-desk", "ep08-desk", "et22-desk"] {
            let (mut s, _connection) = playing(name);
            let axes = s.active_profile.as_ref().unwrap().axes.clone();
            let [drive, field] = [&axes[0].mqtt_topic, &axes[2].mqtt_topic];
            let sent = |s: &AppState| [s.mqtt_sent[drive] > 0.0, s.mqtt_sent[field] > 0.0];
            publish(&mut s, &old(AXIS_MAX, AXIS_MAX));
            assert_eq!(s.mqtt_sent[field], 6.0);
            link_lost(&mut s);
            assert_eq!(held(&s, &old(AXIS_MAX, AXIS_MAX)), Some(Held::Lever));
            assert_eq!(sent(&s), [false; 2]);
            // Each of them stays off until it stood at its own zero.
            publish(&mut s, &old(AXIS_MAX, AXIS_MAX));
            assert_eq!(sent(&s), [false; 2]);
            publish(&mut s, &old(8192, AXIS_MAX));
            assert_eq!(held(&s, &old(8192, AXIS_MAX)), Some(Held::Knob));
            publish(&mut s, &old(AXIS_MAX, AXIS_MAX));
            assert_eq!(sent(&s), [true, false]);
            // The lever drives: it is not the one to move.
            assert_eq!(held(&s, &old(AXIS_MAX, AXIS_MAX)), Some(Held::Knob));
            publish(&mut s, &old(AXIS_MAX, 0));
            publish(&mut s, &old(AXIS_MAX, AXIS_MAX));
            assert_eq!(sent(&s), [true; 2]);
        }
    }

    #[test]
    fn the_shunt_field_of_the_screen_goes_off_with_the_link() {
        let (mut s, mut connection) = playing("eu07-desk");
        let field = "physics_input_general/secondary_handle";
        publish(&mut s, &old(AXIS_MAX, -1));
        s.controller_state = old(AXIS_MAX, -1);
        assert!(send_from_screen(&mut s, field, 2.0));
        link_lost(&mut s);
        assert_eq!(last_sent(&mut connection, field), Some(0.0));
        assert!(!send_from_screen(&mut s, field, 2.0));
    }

    /// The same as for a lever: a full queue puts the zero off, it does not drop it.
    #[test]
    fn a_refused_zero_of_the_shunt_field_goes_out_later() {
        let (mut s, _connection) = playing("et22-desk");
        let field = "physics_input_et22/shunting_handle";
        publish(&mut s, &old(AXIS_MAX, AXIS_MAX));
        fill(&s);
        publish(&mut s, &old(AXIS_MAX, 0));
        assert_eq!(s.mqtt_sent[field], 6.0);
        link_lost(&mut s);
        assert_eq!(s.unsent_releases.get(field), Some(&0.0));
    }

    #[test]
    fn a_lever_lost_in_the_frame_of_the_resend_loses_its_power() {
        for profile in desks() {
            let (mut s, _connection) = playing(&profile.name);
            let drive = &profile.axes[0];
            publish(&mut s, &frame(16383, 0));
            assert!(drive.has_power(s.mqtt_sent[&drive.mqtt_topic]));
            s.resend_levers = Some(Instant::now());
            publish(&mut s, &frame(-1, 0));
            let off = to_game(drive.power_off().unwrap());
            let sent = s.mqtt_sent.get(&drive.mqtt_topic);
            assert_eq!(sent, Some(&off), "{}", profile.name);
        }
    }

    #[test]
    fn a_lever_lost_at_zero_gives_no_power_before_it_was_there_again() {
        for profile in desks() {
            let (mut s, _connection) = playing(&profile.name);
            let drive = &profile.axes[0];
            let has_power = |s: &AppState| drive.has_power(s.mqtt_sent[&drive.mqtt_topic]);
            for lever in [8192, -1, 16383] {
                publish(&mut s, &frame(lever, 0));
                assert!(!has_power(&s), "{} at {lever}", profile.name);
            }
            publish(&mut s, &frame(8192, 0));
            publish(&mut s, &frame(16383, 0));
            assert!(has_power(&s), "{}", profile.name);
        }
    }

    /// The screen gave power meanwhile, and zero is where the desk asks the driver to move the lever to.
    #[test]
    fn a_cruise_lever_that_is_back_switches_off_what_the_screen_gave() {
        const CRUISE: &str = "physics_input_general/speed_ctrl";
        let (mut s, mut connection) = playing("dragon2-desk");
        let mut at = |s: &mut AppState, cruise: i32| {
            let controls = ControllerState {
                axes: vec![8192, 0, cruise],
                buttons: 0,
                timestamp: 0,
            };
            s.controller_state = controls.clone();
            publish(s, &controls);
            last_sent(&mut connection, CRUISE)
        };
        assert_eq!(at(&mut s, 0), Some(-1.0));
        assert_eq!(at(&mut s, -1), None);
        assert!(send_from_screen(&mut s, CRUISE, 60.0));
        assert_eq!(at(&mut s, -1), Some(60.0));
        assert_eq!(at(&mut s, 12000), Some(-1.0));
        // The game hears the zero of a lever that is free again in any case.
        assert_eq!(at(&mut s, 0), Some(-1.0));
        assert!(at(&mut s, 12000).unwrap() > 0.0);
    }

    /// Also when the queue has room again only after the lever reached its off.
    #[test]
    fn what_the_screen_gave_goes_off_later_when_the_queue_was_full() {
        const CRUISE: &str = "physics_input_general/speed_ctrl";
        let (mut s, mut connection) = playing("dragon2-desk");
        let at = |s: &mut AppState, cruise: i32| {
            let controls = ControllerState {
                axes: vec![8192, 0, cruise],
                buttons: 0,
                timestamp: 0,
            };
            s.controller_state = controls.clone();
            publish(s, &controls);
        };
        at(&mut s, 0);
        at(&mut s, -1);
        assert!(send_from_screen(&mut s, CRUISE, 60.0));
        fill(&s);
        at(&mut s, 12000);
        at(&mut s, 0);
        last_sent(&mut connection, CRUISE);
        at(&mut s, 0);
        assert_eq!(last_sent(&mut connection, CRUISE), Some(-1.0));
    }

    #[test]
    fn a_refused_first_value_of_a_brake_asks_for_no_zero() {
        let (mut s, _connection) = playing("eu07-desk");
        connected(&mut s);
        read(&mut s, 8192, -1, 0);
        fill(&s);
        read(&mut s, 8192, 12000, 0);
        assert!(!waits_for_zero(&s, &s.controller_state));
    }

    #[test]
    fn a_lever_whose_first_zero_was_refused_gives_no_power_when_it_is_back() {
        let (mut s, mut connection) = playing("impuls2-desk");
        let topic = "physics_input_impuls/drive_handle";
        connected(&mut s);
        fill(&s);
        read(&mut s, 8192, 0, 0);
        read(&mut s, -1, 0, 0);
        last_sent(&mut connection, topic);
        read(&mut s, 16383, 0, 0);
        assert_eq!(last_sent(&mut connection, topic), Some(0.0));
        read(&mut s, 8192, 0, 0);
        read(&mut s, 16383, 0, 0);
        assert_eq!(last_sent(&mut connection, topic), Some(1.0));
    }

    /// Its value without the button is the full brake of the lever, which is no power.
    #[test]
    fn the_emergency_brake_of_the_elf_can_be_released_without_the_drive_lever() {
        for reset in [|_: &mut AppState| {}, connected] {
            let (mut s, _connection) = playing("elf-desk");
            let (topic, on) = emergency_of(s.active_profile.as_ref().unwrap());
            publish(&mut s, &frame(8192, 0));
            reset(&mut s);
            publish(&mut s, &frame(-1, 1 << 9));
            assert_eq!(s.mqtt_sent[&topic], on);
            publish(&mut s, &frame(-1, 0));
            assert_eq!(s.mqtt_sent[&topic], 1.0);
        }
    }

    #[test]
    fn an_emergency_brake_on_the_lever_topic_stays_after_a_lost_link() {
        for (name, topic, value) in [
            ("elf-desk", "physics_input_general/drive_handle", 0.0),
            ("eu07-desk", "physics_input_general/main_brake", 8.0),
        ] {
            let (mut s, _connection) = playing(name);
            publish(&mut s, &frame(8192, 0));
            publish(&mut s, &frame(8192, 1 << 9));
            assert_eq!(s.mqtt_sent[topic], value);
            link_lost(&mut s);
            assert_eq!(s.mqtt_sent[topic], value);
        }
    }

    #[test]
    fn a_switch_follows_the_state_in_the_game() {
        let (mut s, _connection) = playing("impuls2-desk");
        let field = |s: &AppState, f: &str| {
            let topic = format!("physics_input_impuls/springbrake_{f}");
            s.mqtt_sent.get(&topic).copied()
        };
        let state = "physics_output_impuls/spring_brake_active".to_owned();
        // Held while connecting: not a press.
        publish(&mut s, &frame(8192, 1 << 60));
        publish(&mut s, &frame(8192, 0));
        assert_eq!((field(&s, "on"), field(&s, "off")), (None, Some(0.0)));
        // Unknown and "shutting off" both apply the brake.
        for known in [None, Some(0.5)] {
            known.map(|v| s.simulator_state.gauges.insert(state.clone(), v));
            publish(&mut s, &frame(8192, 1 << 60));
            assert_eq!((field(&s, "on"), field(&s, "off")), (Some(1.0), Some(0.0)));
            publish(&mut s, &frame(8192, 0));
            assert_eq!(field(&s, "on"), Some(0.0));
        }
        s.simulator_state.gauges.insert(state, 1.0);
        publish(&mut s, &frame(8192, 1 << 60));
        assert_eq!((field(&s, "on"), field(&s, "off")), (Some(0.0), Some(1.0)));
        publish(&mut s, &frame(8192, 0));
        assert_eq!(field(&s, "off"), Some(0.0));
    }

    #[test]
    fn a_set_button_sends_once_and_to_all_its_topics() {
        let (mut s, _connection) = playing("ed250-desk");
        let topic = |f: &str| format!("physics_input_general/{f}");
        publish(&mut s, &frame(8192, 0));
        assert!(!s.mqtt_sent.contains_key(&topic("direction_rq")));
        let lower = ButtonMapping {
            index: 40,
            name: "Panto Lower".into(),
            button_type: ButtonType::Set,
            mqtt_topic: topic("pantograph_front_rq"),
            value_off: 0.0,
            value_on: -1.0,
            extra: crate::models::ButtonExtra {
                also: vec![topic("pantograph_back_rq")],
                ..Default::default()
            },
        };
        s.active_profile.as_mut().unwrap().buttons.push(lower);
        publish(&mut s, &frame(8192, 1 | 1 << 40));
        publish(&mut s, &frame(8192, 0));
        assert_eq!(s.mqtt_sent[&topic("direction_rq")], 1.0);
        assert_eq!(s.mqtt_sent[&topic("pantograph_front_rq")], -1.0);
        assert_eq!(s.mqtt_sent[&topic("pantograph_back_rq")], -1.0);
        // The main switch has no rest value and starts from what the game reports.
        let breaker = "physics_output_ed250/main_circuit_breaker_status";
        s.simulator_state.gauges.insert(breaker.into(), 1.0);
        publish(&mut s, &frame(8192, 1 << 36));
        assert_eq!(s.mqtt_sent[&topic("main_switch")], -1.0);
    }

    #[test]
    fn labels_can_have_values_of_their_own() {
        let all = desks();
        let find = |name: &str| all.iter().find(|p| p.name == name).unwrap();
        let lights = find("dragon2-desk").axes.iter().find(|a| a.index == 8);
        assert_eq!(lights.unwrap().output_value(0.0), 4.0);
        let elf = &find("elf-desk").axes[0];
        assert_eq!(
            [0.0, 0.5, 1.0].map(|p| elf.output_value(p)),
            [1.0, 3.0, 5.0]
        );
        let eu07 = &find("eu07-desk").axes[0];
        assert_eq!(
            [0.0, 0.5, 1.0].map(|p| eu07.output_value(p)),
            [0.0, 0.0, 43.0]
        );
    }

    #[test]
    fn lost_link_takes_the_power_away_until_the_lever_was_at_zero() {
        let handle = "physics_input_impuls/drive_handle".to_owned();
        let horn = "physics_input_impuls/horn".to_owned();
        let stop = "physics_input_impuls/emergency_brake_bt".to_owned();
        let (client, _connection) = Client::new(MqttOptions::new("test", HOST, 1), 64);
        let mut s = AppState {
            active_profile: Some(desk()),
            mqtt_client: Some(client),
            mqtt_connected: true,
            ..Default::default()
        };
        let at = |lever: i32, buttons: u64| ControllerState {
            axes: vec![lever, -1],
            buttons,
            timestamp: 0,
        };
        publish(&mut s, &at(16383, 0));
        publish(&mut s, &at(16383, 1 << 8 | 1 << 9));
        assert_eq!((s.mqtt_sent[&handle], s.mqtt_sent[&horn]), (1.0, 1.0));

        link_lost(&mut s);
        assert_eq!((s.mqtt_sent[&handle], s.mqtt_sent[&horn]), (0.0, 0.0));
        assert_eq!(s.mqtt_sent[&stop], 1.0);

        // Back, with the lever still in power: nothing until it was at zero.
        publish(&mut s, &at(16383, 0));
        assert_eq!(s.mqtt_sent[&handle], 0.0);
        assert!(!s.drive_held.is_empty());
        publish(&mut s, &at(8192, 0));
        assert!(s.drive_held.is_empty());
        publish(&mut s, &at(16383, 0));
        assert_eq!(s.mqtt_sent[&handle], 1.0);

        // A braking lever keeps braking, and may brake at once when the link is back.
        publish(&mut s, &at(0, 0));
        link_lost(&mut s);
        assert_eq!(s.mqtt_sent[&handle], -1.0);
        publish(&mut s, &at(0, 0));
        assert!(s.drive_held.is_empty());
    }

    #[test]
    fn another_cab_gets_the_levers_again_but_no_power() {
        let topic = |f: &str| format!("physics_input_impuls/{f}");
        let (client, _connection) = Client::new(MqttOptions::new("test", HOST, 1), 64);
        let mut s = AppState {
            active_profile: Some(desk()),
            mqtt_client: Some(client),
            mqtt_connected: true,
            ..Default::default()
        };
        let at = |lever: i32| ControllerState {
            axes: vec![lever, 16383],
            ..Default::default()
        };
        publish(&mut s, &at(16383));
        send(&mut s, &topic("horn"), 1.0);
        assert!(s.resend_levers.is_none() && s.drive_held.is_empty());

        send(&mut s, &topic("active_cab"), 1.0);
        assert!(s.resend_levers.is_some_and(|t| t > Instant::now()));
        s.resend_levers = Some(Instant::now());
        publish(&mut s, &at(16383));
        assert!(s.resend_levers.is_none());
        assert_eq!(s.mqtt_sent.get(&topic("main_brake")), Some(&5.0));
        assert_eq!(s.mqtt_sent.get(&topic("drive_handle")), Some(&0.0));
        publish(&mut s, &at(8192));
        publish(&mut s, &at(16383));
        assert_eq!(s.mqtt_sent[&topic("drive_handle")], 1.0);
    }

    #[test]
    fn a_new_session_gets_power_only_after_zero() {
        for profile in desks() {
            let (mut s, _connection) = playing(&profile.name);
            let drive = &profile.axes[0];
            let off = to_game(drive.power_off().unwrap());
            connected(&mut s);
            assert!(s.resend_levers.is_some_and(|t| t > Instant::now()));
            for lever in [16383, -1, 16383] {
                // Sent once more after a second, still without power.
                s.resend_levers = Some(Instant::now());
                publish(&mut s, &frame(lever, 0));
                assert_eq!(s.mqtt_sent[&drive.mqtt_topic], off, "{}", profile.name);
            }
            assert!(waits_for_zero(&s, &frame(16383, 0)) && !waits_for_zero(&s, &frame(-1, 0)));
            publish(&mut s, &frame(8192, 0));
            publish(&mut s, &frame(16383, 0));
            assert!(drive.has_power(s.mqtt_sent[&drive.mqtt_topic]));
            // The lever disappears in power.
            publish(&mut s, &frame(-1, 0));
            assert_eq!(s.mqtt_sent[&drive.mqtt_topic], off, "{}", profile.name);
        }
    }

    #[test]
    fn an_emergency_brake_pressed_before_the_connection_counts() {
        let (mut s, _connection) = playing("impuls2-desk");
        let topic = |f: &str| format!("physics_input_impuls/{f}");
        publish(&mut s, &frame(8192, 1 << 8));
        assert_eq!(s.mqtt_sent[&topic("horn")], 1.0);
        connected(&mut s);
        // The horn was let go of meanwhile, the brake was pressed.
        assert_eq!(s.mqtt_sent[&topic("horn")], 1.0);
        assert!(!s.mqtt_sent.contains_key(&topic("sanding_rq")));
        publish(&mut s, &frame(8192, 1 << 9));
        assert_eq!(s.mqtt_sent[&topic("horn")], 0.0);
        let Some(client) = &s.mqtt_client else {
            panic!()
        };
        assert!(try_send(client, &s.game, "still/room", 0.0));
        assert_eq!(s.mqtt_sent[&topic("emergency_brake_bt")], 1.0);
    }

    /// The last value on its way to the game since the last look.
    fn last_sent(connection: &mut rumqttc::Connection, topic: &str) -> Option<f32> {
        connection.eventloop.clean();
        let sent = connection.eventloop.pending.drain(..);
        let values = sent.filter_map(|request| {
            let rumqttc::Request::Publish(p) = request else {
                return None;
            };
            let value = f32::from_le_bytes(p.payload[..].try_into().unwrap());
            (p.topic == topic).then_some(value)
        });
        values.last()
    }

    /// What the reader does with a frame.
    fn read(s: &mut AppState, drive: i32, brake: i32, buttons: u64) {
        let controls = ControllerState {
            axes: vec![drive, brake],
            buttons,
            timestamp: 0,
        };
        s.controller_state = controls.clone();
        publish(s, &controls);
    }

    fn fill(s: &AppState) {
        while try_send(s.mqtt_client.as_ref().unwrap(), &s.game, "full", 0.0) {}
    }

    /// The topic of the emergency brake of a desk and its value.
    fn emergency_of(profile: &ControllerProfile) -> (String, f32) {
        let button = profile.buttons.iter().find(|b| b.index == 9).unwrap();
        let mut topics = button.topics().filter(|t| brakes(profile, button, t));
        (topics.next().unwrap().clone(), to_game(button.value_on))
    }

    /// The Pico starts without its levers and without the emergency brake that a lever at its end gives.
    #[test]
    fn a_restarted_desk_keeps_the_emergency_brake_until_its_levers_are_back() {
        for profile in desks() {
            let name = &profile.name;
            let (topic, on) = emergency_of(&profile);
            // Pressed by a button, and by the end of the brake lever where that is the same value.
            for (brake, buttons) in [(0, 1 << 9), (16383, 1 << 9), (16383, 0)] {
                let (mut s, mut connection) = playing(name);
                read(&mut s, 8192, brake, buttons);
                if s.mqtt_sent.get(&topic) != Some(&on) {
                    continue;
                }
                last_sent(&mut connection, &topic);
                link_lost(&mut s);
                read(&mut s, -1, -1, 0);
                // It breaks once more, and one lever is back before the other.
                link_lost(&mut s);
                read(&mut s, 8192, -1, 0);
                assert_eq!(last_sent(&mut connection, &topic), None, "{name}");
                // Another session of the game gets it too.
                connected(&mut s);
                read(&mut s, 8192, -1, 0);
                assert_eq!(last_sent(&mut connection, &topic), Some(on), "{name}");
                read(&mut s, 8192, 0, 0);
                assert!(
                    last_sent(&mut connection, &topic)
                        .is_some_and(|v| !same_value(v.into(), on.into())),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn a_desk_that_comes_back_with_its_levers_can_release_the_brake_at_once() {
        let (mut s, _connection) = playing("impuls2-desk");
        let (topic, on) = emergency_of(s.active_profile.as_ref().unwrap());
        read(&mut s, 8192, 0, 1 << 9);
        link_lost(&mut s);
        read(&mut s, 8192, 0, 0);
        assert_ne!(s.mqtt_sent[&topic], on);
    }

    /// The zero of one vehicle can be power, or the emergency brake, in another.
    #[test]
    fn a_zero_that_waits_is_the_zero_of_the_vehicle_that_runs() {
        for (before, after) in [("elf-desk", "ed250-desk"), ("eu07-desk", "elf-desk")] {
            let (mut s, _connection) = playing(before);
            read(&mut s, 16383, 0, 0);
            s.mqtt_connected = false;
            link_lost(&mut s);
            assert!(!s.unsent_releases.is_empty());
            let (mut next, mut connection) = playing(after);
            next.unsent_releases = s.unsent_releases;
            let drive = next.active_profile.as_ref().unwrap().axes[0].clone();
            connected(&mut next);
            let off = Some(to_game(drive.power_off().unwrap()));
            assert_eq!(
                last_sent(&mut connection, &drive.mqtt_topic),
                off,
                "{after}"
            );
        }
    }

    /// The drive lever stays dead. On these vehicles the emergency brake is the last position of the brake lever. The driver may
    /// have released it in the game, so pulling it again reaches the game, once.
    #[test]
    fn a_brake_lever_pulled_to_its_end_works_again_without_the_others() {
        for name in ["eu07-desk", "ep08-desk", "cd163-desk", "en57-desk"] {
            let (mut s, mut connection) = playing(name);
            let (topic, on) = emergency_of(s.active_profile.as_ref().unwrap());
            read(&mut s, 8192, 0, 1 << 9);
            last_sent(&mut connection, &topic);
            link_lost(&mut s);
            for (brake, sent) in [(-1, None), (0, None), (16383, Some(on)), (16383, None)] {
                read(&mut s, -1, brake, 0);
                assert_eq!(
                    last_sent(&mut connection, &topic),
                    sent,
                    "{name} at {brake}"
                );
            }
            read(&mut s, -1, 0, 0);
            let released = last_sent(&mut connection, &topic).unwrap();
            assert!(!same_value(released.into(), on.into()), "{name}");
        }
    }

    /// Another desk with fewer levers, or a module that stays dead.
    #[test]
    fn a_lever_that_is_missing_without_an_emergency_brake_holds_nothing() {
        let (mut s, _connection) = playing("eu07-desk");
        let (topic, on) = emergency_of(s.active_profile.as_ref().unwrap());
        read(&mut s, 8192, 0, 0);
        link_lost(&mut s);
        read(&mut s, -1, 16383, 0);
        assert_eq!(s.mqtt_sent[&topic], on);
        read(&mut s, -1, 0, 0);
        assert_ne!(s.mqtt_sent[&topic], on);
    }

    /// The drive lever is back in power, on the topic of the emergency brake, and the brake lever is not.
    #[test]
    fn the_zero_of_the_elf_does_not_release_its_emergency_brake() {
        let (mut s, _connection) = playing("elf-desk");
        let (topic, on) = emergency_of(s.active_profile.as_ref().unwrap());
        read(&mut s, 8192, 0, 1 << 9);
        link_lost(&mut s);
        read(&mut s, 16383, -1, 0);
        connected(&mut s);
        read(&mut s, 16383, -1, 0);
        assert_eq!(s.mqtt_sent[&topic], on);
    }

    #[test]
    fn a_button_that_is_still_held_works_again_after_its_late_release() {
        const HORN: &str = "physics_input_impuls/horn";
        let (mut s, mut connection) = playing("impuls2-desk");
        read(&mut s, 8192, 0, 1 << 8);
        fill(&s);
        link_lost(&mut s);
        last_sent(&mut connection, HORN);
        read(&mut s, 8192, 0, 1 << 8);
        assert_eq!(last_sent(&mut connection, HORN), Some(1.0));
    }

    /// Also in the frame in which every lever goes out again.
    #[test]
    fn an_emergency_brake_without_its_lever_can_be_released_with_the_resend() {
        let (mut s, _connection) = playing("eu07-desk");
        let (topic, on) = emergency_of(s.active_profile.as_ref().unwrap());
        read(&mut s, 8192, -1, 1 << 9);
        assert_eq!(s.mqtt_sent[&topic], on);
        s.resend_levers = Some(Instant::now());
        read(&mut s, 8192, -1, 0);
        assert_ne!(s.mqtt_sent[&topic], on);
    }

    #[test]
    fn a_held_horn_is_not_pressed_again_in_a_new_session() {
        const HORN: &str = "physics_input_impuls/horn";
        let (mut s, mut connection) = playing("impuls2-desk");
        read(&mut s, 8192, 0, 1 << 8);
        connected(&mut s);
        last_sent(&mut connection, HORN);
        read(&mut s, 8192, 0, 1 << 8);
        s.resend_levers = Some(Instant::now());
        read(&mut s, 8192, 0, 1 << 8);
        assert_eq!(last_sent(&mut connection, HORN), None);
        read(&mut s, 8192, 0, 0);
        assert_eq!(last_sent(&mut connection, HORN), Some(0.0));
    }

    /// The module of a lever is dead for good.
    #[test]
    fn pulling_the_emergency_brake_again_makes_it_possible_to_release_it() {
        let (mut s, mut connection) = playing("impuls2-desk");
        let (topic, on) = emergency_of(s.active_profile.as_ref().unwrap());
        read(&mut s, 8192, 0, 1 << 9);
        link_lost(&mut s);
        read(&mut s, -1, 0, 0);
        assert_eq!(s.mqtt_sent[&topic], on);
        last_sent(&mut connection, &topic);
        read(&mut s, -1, 0, 1 << 9);
        assert_eq!(last_sent(&mut connection, &topic), Some(on));
        read(&mut s, -1, 0, 0);
        assert_ne!(s.mqtt_sent[&topic], on);
    }

    /// At once, after the game had its second to settle, and not in every frame.
    #[test]
    fn a_held_emergency_brake_reaches_a_new_session_and_another_cab() {
        for profile in desks() {
            let name = &profile.name;
            let (topic, on) = emergency_of(&profile);
            let (mut s, mut connection) = playing(name);
            read(&mut s, 8192, 0, 1 << 9);
            assert_eq!(last_sent(&mut connection, &topic), Some(on), "{name}");
            connected(&mut s);
            for again in [true, false] {
                read(&mut s, 8192, 0, 1 << 9);
                let sent = last_sent(&mut connection, &topic);
                assert_eq!(sent, again.then_some(on), "{name}");
            }
            s.resend_levers = Some(Instant::now());
            for again in [true, false] {
                read(&mut s, 8192, 0, 1 << 9);
                let sent = last_sent(&mut connection, &topic);
                assert_eq!(sent, again.then_some(on), "{name}");
            }
        }
    }

    #[test]
    fn a_lever_without_a_position_does_not_release_its_brake() {
        for profile in desks() {
            let name = &profile.name;
            let topic = &profile.axes[0].mqtt_topic;
            let (mut s, mut connection) = playing(name);
            read(&mut s, 0, 0, 0);
            let braking = last_sent(&mut connection, topic).unwrap();
            link_lost(&mut s);
            for session in [true, false] {
                if session {
                    connected(&mut s);
                } else {
                    s.resend_levers = Some(Instant::now());
                }
                read(&mut s, -1, -1, 0);
                let sent = last_sent(&mut connection, topic);
                assert!(
                    sent.is_none_or(|v| same_value(v.into(), braking.into())),
                    "{name}: {sent:?}"
                );
            }
            // The game hears it again from the lever itself.
            read(&mut s, 0, 0, 0);
            assert_eq!(last_sent(&mut connection, topic), Some(braking), "{name}");
        }
    }

    /// Without a desk no frame comes that could send it.
    #[test]
    fn a_power_off_that_did_not_reach_the_game_goes_out_without_a_desk() {
        for profile in desks() {
            let (name, drive) = (&profile.name, &profile.axes[0]);
            let topic = &drive.mqtt_topic;
            let off = Some(to_game(drive.power_off().unwrap()));
            let in_power = || {
                let (mut s, mut connection) = playing(name);
                read(&mut s, 16383, 0, 0);
                assert!(last_sent(&mut connection, topic).is_some_and(|v| drive.has_power(v)));
                (s, connection)
            };

            // The queue is full.
            let (mut s, mut connection) = in_power();
            fill(&s);
            link_lost(&mut s);
            assert_eq!(last_sent(&mut connection, topic), None, "{name}");
            send_later(&mut s);
            assert_eq!(last_sent(&mut connection, topic), off, "{name}");
            send_later(&mut s);
            assert_eq!(last_sent(&mut connection, topic), None, "{name}");

            // The connection is away, or it breaks right after the zero.
            for away in [true, false] {
                let (mut s, mut connection) = in_power();
                s.mqtt_connected = !away;
                link_lost(&mut s);
                last_sent(&mut connection, topic);
                connected(&mut s);
                assert_eq!(last_sent(&mut connection, topic), off, "{name}");
            }
        }
    }

    /// The game hung, so nobody knows whether it heard the last release. It keeps its state.
    #[test]
    fn a_release_lost_with_the_connection_goes_out_after_the_next_connect() {
        for bit in [8, 9] {
            let (mut s, mut connection) = playing("impuls2-desk");
            let buttons = &s.active_profile.as_ref().unwrap().buttons;
            let button = buttons.iter().find(|b| b.index == bit).unwrap().clone();
            let (topic, off) = (&button.mqtt_topic, Some(to_game(button.value_off)));
            read(&mut s, 8192, 0, 0);
            // Nobody pressed it, so there is nothing to let go of.
            connected(&mut s);
            assert_eq!(last_sent(&mut connection, topic), None);
            read(&mut s, 8192, 0, 0);
            read(&mut s, 8192, 0, 1 << bit);
            read(&mut s, 8192, 0, 0);
            assert_eq!(last_sent(&mut connection, topic), off);
            // Also when the next connection breaks at once.
            for _ in 0..2 {
                connected(&mut s);
                assert_eq!(last_sent(&mut connection, topic), off);
            }
            // Without a break it goes out only once.
            send_later(&mut s);
            read(&mut s, 8192, 0, 0);
            assert_eq!(last_sent(&mut connection, topic), None);
            // A newer press counts more.
            read(&mut s, 8192, 0, 1 << bit);
            last_sent(&mut connection, topic);
            connected(&mut s);
            assert_ne!(last_sent(&mut connection, topic), off);
        }
    }

    /// The driver may have pulled the emergency brake in the game since then.
    #[test]
    fn a_release_that_the_game_answered_is_not_repeated() {
        let (mut s, mut connection) = playing("impuls2-desk");
        let (topic, _) = emergency_of(s.active_profile.as_ref().unwrap());
        for buttons in [0, 1 << 9, 0] {
            read(&mut s, 8192, 0, buttons);
        }
        // The ping that is answered now may have gone out before it.
        game_answered(&mut s);
        assert!(s.sent_releases.contains_key(&topic));
        let long_ago = Instant::now().checked_sub(2 * KEEP_ALIVE).unwrap();
        s.sent_releases.get_mut(&topic).unwrap().at = long_ago;
        game_answered(&mut s);
        last_sent(&mut connection, &topic);
        connected(&mut s);
        read(&mut s, 8192, 0, 0);
        assert_eq!(last_sent(&mut connection, &topic), None);
    }

    #[test]
    fn a_switch_press_that_the_queue_refused_counts_as_never_done() {
        for (name, index) in [("traxx-e186-desk", 62), ("eu07-desk", 36)] {
            let (mut s, mut connection) = playing(name);
            let buttons = &s.active_profile.as_ref().unwrap().buttons;
            let b = buttons.iter().find(|b| b.index == index).unwrap().clone();
            let topic = &b.mqtt_topic;
            let cruise = b.role_on(topic) == Some(ControlRole::Cruise);
            let press = |s: &mut AppState| {
                read(s, 8192, 0, 1 << index);
                read(s, 8192, 0, 0);
            };
            read(&mut s, 8192, 0, 0);
            for value in [b.value_on, b.value_off] {
                fill(&s);
                press(&mut s);
                assert_eq!(last_sent(&mut connection, topic), None, "{name}");
                if cruise && same_value(value, b.value_off) {
                    // It would go on giving power.
                    read(&mut s, 8192, 0, 0);
                } else {
                    press(&mut s);
                }
                let sent = last_sent(&mut connection, topic);
                assert_eq!(sent, Some(to_game(value)), "{name}");
            }
            // Off for both, so the next one is on.
            press(&mut s);
            let sent = last_sent(&mut connection, topic);
            assert_eq!(sent, Some(to_game(b.value_on)), "{name}");
        }
    }

    /// One of the two pantographs went up, so the next press is for down.
    #[test]
    fn a_switch_is_on_while_one_of_its_topics_is() {
        let (client, mut connection) = Client::new(MqttOptions::new("test", HOST, 1), 1);
        let (mut s, _connection) = playing("eu07-desk");
        read(&mut s, 8192, 0, 0);
        s.mqtt_client = Some(client);
        // Up, and then down.
        for _ in 0..2 {
            read(&mut s, 8192, 0, 1 << 37);
            assert_eq!(own_lamps(&s), Some(1 << 37));
            last_sent(&mut connection, "");
            read(&mut s, 8192, 0, 0);
        }
    }

    /// Button 62 sends the "on" of a switch for as long as it is held, and then `off`.
    fn put_beside(s: &mut AppState, switch: u8, off: f64) {
        let buttons = &mut s.active_profile.as_mut().unwrap().buttons;
        let switch = buttons.iter().find(|b| b.index == switch).unwrap();
        let beside = ButtonMapping {
            index: 62,
            button_type: ButtonType::Momentary,
            value_off: off,
            extra: crate::models::ButtonExtra::default(),
            ..switch.clone()
        };
        buttons.push(beside);
    }

    /// The screen did the same before, and the pantographs may be down again since.
    #[test]
    fn a_button_does_again_what_the_screen_did() {
        let (mut s, mut connection) = playing("impuls2-desk");
        let topic = "physics_input_impuls/pantograph_set_rq";
        put_beside(&mut s, 37, 1.0);
        read(&mut s, 8192, 0, 0);
        assert!(send_from_screen(&mut s, topic, 2.0));
        switched_on_screen(&mut s, topic, 2.0);
        s.screen_releases.insert(topic.into(), 1.0);
        release_from_screen(&mut s, topic);
        last_sent(&mut connection, topic);
        read(&mut s, 8192, 0, 1 << 62);
        assert_eq!(last_sent(&mut connection, topic), Some(2.0));
    }

    /// "Local brake +" of the Elf has the topic of its brake lever, which stands at release.
    #[test]
    fn a_lever_does_not_answer_the_end_of_a_press_on_the_screen() {
        let topic = "physics_input_general/main_brake";
        for full in [false, true] {
            let (mut s, mut connection) = playing("elf-desk");
            read(&mut s, 8192, 0, 0);
            assert_eq!(last_sent(&mut connection, topic), Some(-1.0));
            assert!(send_from_screen(&mut s, topic, 3.0));
            s.screen_releases.insert(topic.into(), 2.0);
            if full {
                fill(&s);
            }
            release_from_screen(&mut s, topic);
            if full {
                last_sent(&mut connection, topic);
                read(&mut s, 8192, 0, 0);
            }
            assert_eq!(last_sent(&mut connection, topic), Some(2.0), "{full}");
            read(&mut s, 8192, 0, 0);
            assert_eq!(last_sent(&mut connection, topic), None, "{full}");
        }
    }

    #[test]
    fn a_lost_link_does_not_switch_off_what_no_button_holds() {
        let (mut s, mut connection) = playing("impuls2-desk");
        let topic = "physics_input_impuls/active_cab";
        put_beside(&mut s, 38, 0.0);
        read(&mut s, 8192, 0, 0);
        read(&mut s, 8192, 0, 1 << 38);
        read(&mut s, 8192, 0, 0);
        assert_eq!(last_sent(&mut connection, topic), Some(1.0));
        link_lost(&mut s);
        assert_eq!(last_sent(&mut connection, topic), None);
        read(&mut s, 8192, 0, 1 << 62);
        link_lost(&mut s);
        assert_eq!(last_sent(&mut connection, topic), Some(0.0));
    }

    /// "Raise panto" on another button has the same topic, and lets go with 1.
    #[test]
    fn a_button_that_nobody_pressed_does_not_end_the_press_of_a_switch() {
        let (mut s, mut connection) = playing("impuls2-desk");
        let topic = "physics_input_impuls/pantograph_set_rq";
        put_beside(&mut s, 37, 1.0);
        read(&mut s, 8192, 0, 0);
        for (pressed, sent) in [(37, 2.0), (37, 0.0), (62, 2.0)] {
            read(&mut s, 8192, 0, 1 << pressed);
            assert_eq!(last_sent(&mut connection, topic), Some(sent));
            read(&mut s, 8192, 0, 1 << pressed);
            assert_eq!(last_sent(&mut connection, topic), None, "still held");
            read(&mut s, 8192, 0, 0);
            assert_eq!(last_sent(&mut connection, topic), Some(1.0));
            read(&mut s, 8192, 0, 0);
            assert_eq!(last_sent(&mut connection, topic), None, "only once");
        }
    }

    /// The game only hung and keeps what it has.
    #[test]
    fn a_switch_let_go_of_during_a_break_gets_its_rest_after_it() {
        for (index, field) in [(60, "springbrake_on"), (37, "pantograph_set_rq")] {
            let topic = format!("physics_input_impuls/{field}");
            let rest = Some(if index == 60 { 0.0 } else { 1.0 });
            // Without a break, let go of during it, and held until after it.
            for (broken, held) in [(false, false), (true, false), (true, true)] {
                let (mut s, mut connection) = playing("impuls2-desk");
                read(&mut s, 8192, 0, 0);
                read(&mut s, 8192, 0, 1 << index);
                assert_ne!(last_sent(&mut connection, &topic), rest);
                if broken {
                    s.mqtt_connected = false;
                    read(&mut s, 8192, 0, if held { 1 << index } else { 0 });
                    connected(&mut s);
                    read(&mut s, 8192, 0, if held { 1 << index } else { 0 });
                }
                if held {
                    assert_eq!(last_sent(&mut connection, &topic), None, "still held");
                }
                read(&mut s, 8192, 0, 0);
                assert_eq!(last_sent(&mut connection, &topic), rest, "{field}");
                read(&mut s, 8192, 0, 0);
                assert_eq!(last_sent(&mut connection, &topic), None, "only once");
            }
        }
    }

    /// For a cruise control everything above its lowest value is power.
    #[test]
    fn a_rest_value_gives_no_power_after_a_break() {
        enum Break {
            None,
            Game,
            Desk,
            /// The lever was never at zero.
            Held,
        }
        for (break_, expected) in [
            (Break::None, Some(0.0)),
            (Break::Game, Some(-1.0)),
            (Break::Desk, Some(-1.0)),
            (Break::Held, None),
        ] {
            let (mut s, mut connection) = playing("impuls2-desk");
            let profile = s.active_profile.as_mut().unwrap();
            let button = profile.buttons.iter_mut().find(|b| b.index == 37).unwrap();
            (button.mqtt_topic, button.extra.role) = (CRUISE.into(), Some(ControlRole::Cruise));
            (button.value_on, button.value_off) = (1.0, -1.0);
            button.extra.rest = Some(0.0);
            let lever = if matches!(break_, Break::Held) {
                link_lost(&mut s);
                16383
            } else {
                8192
            };
            read(&mut s, lever, 0, 0);
            read(&mut s, lever, 0, 1 << 37);
            let sent = last_sent(&mut connection, CRUISE);
            assert_eq!(sent, (lever == 8192).then_some(1.0));
            match break_ {
                Break::None | Break::Held => {}
                Break::Game => {
                    s.mqtt_connected = false;
                    read(&mut s, 16383, 0, 0);
                    connected(&mut s);
                }
                Break::Desk => {
                    link_lost(&mut s);
                    read(&mut s, 16383, 0, 1 << 37);
                }
            }
            read(
                &mut s,
                if matches!(break_, Break::None) {
                    8192
                } else {
                    16383
                },
                0,
                0,
            );
            assert_eq!(last_sent(&mut connection, CRUISE), expected);
        }
    }

    /// Nobody else tells this game about them. Without a connection the next one on the port may be another game.
    #[test]
    fn refused_releases_leave_with_the_connection() {
        for (known, mode, left) in [
            (true, BridgeMode::Disabled, true),
            (false, BridgeMode::Disabled, false),
            (true, BridgeMode::Mqtt, false),
        ] {
            let (mut s, _connection) = playing("impuls2-desk");
            s.settings_dir =
                std::env::temp_dir().join(format!("cabbridge-leave-{}", std::process::id()));
            let settings = s.settings_dir.clone();
            fill(&s);
            let leaving = Arc::new(Leaving::default());
            (s.mqtt_cancel, s.mqtt_connected) = (Some(Arc::clone(&leaving)), known);
            s.unsent_releases.insert("a/horn".into(), 0.0);
            s.game.port = 1;
            let app = Bridge::new(s);
            crate::commands::bridge::set_bridge_mode(mode, &app);
            assert_eq!(leaving.last().contains_key("a/horn"), left, "{mode:?}");
            // The game may hang until after the end of the connection, and the sending may be switched on again.
            let s = app.lock();
            assert!(s.unsent_releases.contains_key("a/horn") && !s.mqtt_connected);
            drop(s);
            crate::commands::bridge::set_bridge_mode(BridgeMode::Disabled, &app);
            drop(std::fs::remove_dir_all(settings));
        }
    }

    fn vehicle_chosen_again(mut s: AppState) -> Bridge {
        link_lost(&mut s);
        s.mqtt_connected = false;
        s.bridge_mode = BridgeMode::Disabled;
        let app = Bridge::new(s);
        restart(&app);
        app
    }

    #[test]
    fn the_emergency_brake_can_be_released_after_choosing_the_vehicle_again() {
        for profile in desks() {
            let name = &profile.name;
            let (topic, on) = emergency_of(&profile);
            // Let go of before the game is connected again, or after it.
            for before in [true, false] {
                let (mut s, _connection) = playing(name);
                read(&mut s, 8192, 0, 1 << 9);
                let app = vehicle_chosen_again(s);
                let (next, mut connection) = playing(name);
                let mut s = app.lock();
                s.mqtt_client = next.mqtt_client;
                read(&mut s, 8192, 0, if before { 0 } else { 1 << 9 });
                connected(&mut s);
                if !before {
                    read(&mut s, 8192, 0, 1 << 9);
                    assert_eq!(last_sent(&mut connection, &topic), Some(on), "{name}");
                }
                read(&mut s, 8192, 0, 0);
                let sent = last_sent(&mut connection, &topic);
                assert!(
                    sent.is_some_and(|v| !same_value(v.into(), on.into())),
                    "{name}: {sent:?}"
                );
            }
        }
    }

    /// The Pico restarts while the vehicle is chosen again: the brake stays until the levers are back.
    #[test]
    fn choosing_the_vehicle_again_does_not_release_the_brake_of_a_silent_desk() {
        let (mut s, _connection) = playing("impuls2-desk");
        let (topic, on) = emergency_of(s.active_profile.as_ref().unwrap());
        read(&mut s, 8192, 0, 1 << 9);
        link_lost(&mut s);
        let app = vehicle_chosen_again(s);
        let (next, mut connection) = playing("impuls2-desk");
        let mut s = app.lock();
        s.mqtt_client = next.mqtt_client;
        connected(&mut s);
        read(&mut s, -1, -1, 0);
        assert_eq!(last_sent(&mut connection, &topic), Some(on));
        read(&mut s, 8192, 0, 0);
        assert!(
            last_sent(&mut connection, &topic).is_some_and(|v| !same_value(v.into(), on.into()))
        );
    }

    /// That is how the driver gives up waiting for a dead lever, after releasing the brake in the game.
    #[test]
    fn choosing_the_vehicle_again_ends_the_wait_for_a_dead_lever() {
        let (mut s, _connection) = playing("impuls2-desk");
        let (topic, _) = emergency_of(s.active_profile.as_ref().unwrap());
        read(&mut s, 8192, 0, 1 << 9);
        link_lost(&mut s);
        read(&mut s, -1, 0, 0);
        let app = vehicle_chosen_again(s);
        let (next, mut connection) = playing("impuls2-desk");
        let mut s = app.lock();
        s.mqtt_client = next.mqtt_client;
        connected(&mut s);
        read(&mut s, -1, 0, 0);
        assert_eq!(last_sent(&mut connection, &topic), None);
    }

    /// The same when the end of the lever was the brake: what was kept for it is no release.
    #[test]
    fn a_brake_kept_for_a_dead_lever_does_not_come_back_with_the_vehicle() {
        for name in ["eu07-desk", "ep08-desk", "cd163-desk", "en57-desk"] {
            let (mut s, mut connection) = playing(name);
            let (topic, on) = emergency_of(s.active_profile.as_ref().unwrap());
            read(&mut s, 8192, 16383, 0);
            link_lost(&mut s);
            read(&mut s, 8192, -1, 0);
            last_sent(&mut connection, &topic);
            connected(&mut s);
            read(&mut s, 8192, -1, 0);
            assert_eq!(last_sent(&mut connection, &topic), Some(on), "{name}");
            let app = vehicle_chosen_again(s);
            let (next, mut connection) = playing(name);
            let mut s = app.lock();
            s.mqtt_client = next.mqtt_client;
            connected(&mut s);
            read(&mut s, 8192, -1, 0);
            assert_eq!(last_sent(&mut connection, &topic), None, "{name}");
        }
    }

    /// Let go of means full brake there, and the zero of the lever would be neutral.
    #[test]
    fn a_repeated_release_on_the_topic_of_the_drive_lever_keeps_its_value() {
        let (mut s, mut connection) = playing("elf-desk");
        let (topic, _) = emergency_of(s.active_profile.as_ref().unwrap());
        for buttons in [0, 1 << 9, 0] {
            read(&mut s, -1, 0, buttons);
        }
        assert_eq!(last_sent(&mut connection, &topic), Some(1.0));
        connected(&mut s);
        read(&mut s, -1, 0, 0);
        assert_eq!(last_sent(&mut connection, &topic), Some(1.0));
    }

    /// What was sent has the precision of the game, the profile has more.
    #[test]
    fn a_repeated_release_is_found_in_the_profile_despite_the_rounding() {
        let (mut s, mut connection) = playing("impuls2-desk");
        let profile = s.active_profile.as_mut().unwrap();
        let topic = profile.axes[0].mqtt_topic.clone();
        let horn = profile.buttons.iter_mut().find(|b| b.index == 8).unwrap();
        (horn.mqtt_topic, horn.value_on, horn.value_off) = (topic.clone(), -0.5, -0.1);
        for buttons in [0, 1 << 8, 0] {
            read(&mut s, -1, 0, buttons);
        }
        assert_eq!(last_sent(&mut connection, &topic), Some(-0.1));
        connected(&mut s);
        assert_eq!(last_sent(&mut connection, &topic), Some(-0.1));
    }

    /// A switch lets go with a value of its own.
    #[test]
    fn the_repeated_rest_of_a_switch_on_the_topic_of_the_drive_lever_keeps_its_value() {
        let (mut s, mut connection) = playing("impuls2-desk");
        let profile = s.active_profile.as_mut().unwrap();
        let topic = profile.axes[0].mqtt_topic.clone();
        let switch = profile.buttons.iter_mut().find(|b| b.index == 37).unwrap();
        switch.mqtt_topic.clone_from(&topic);
        (switch.value_on, switch.value_off, switch.extra.rest) = (-1.0, 0.0, Some(-0.5));
        for buttons in [0, 1 << 37, 0] {
            read(&mut s, -1, 0, buttons);
        }
        assert_eq!(last_sent(&mut connection, &topic), Some(-0.5));
        connected(&mut s);
        assert_eq!(last_sent(&mut connection, &topic), Some(-0.5));
    }

    /// The lever counts its zero up from its lowest value, and the sum is not exactly the number in the profile.
    #[test]
    fn a_refused_power_off_goes_out_later_despite_the_rounding() {
        let (mut s, mut connection) = playing("impuls2-desk");
        let lever = &mut s.active_profile.as_mut().unwrap().axes[0];
        (lever.output_min, lever.output_max, lever.neutral) = (0.14, 2.14, Some(1.0));
        lever.step_labels = ["Brake", "Off", "Power"].map(String::from).into();
        assert_ne!(lever.power_off(), Some(1.14));
        let topic = lever.mqtt_topic.clone();
        read(&mut s, -1, 0, 0);
        fill(&s);
        assert!(!send_from_screen(&mut s, &topic, 1.14));
        last_sent(&mut connection, &topic);
        send_later(&mut s);
        assert_eq!(last_sent(&mut connection, &topic), Some(1.14));
    }

    /// Its zero would let go of the brake that the lost lever gave.
    #[test]
    fn a_refused_brake_from_the_screen_does_not_become_neutral() {
        let (mut s, mut connection) = playing("impuls2-desk");
        let topic = s.active_profile.as_ref().unwrap().axes[0]
            .mqtt_topic
            .clone();
        read(&mut s, 4096, 0, 0);
        read(&mut s, -1, 0, 0);
        fill(&s);
        assert!(!send_from_screen(&mut s, &topic, -1.0));
        last_sent(&mut connection, &topic);
        send_later(&mut s);
        connected(&mut s);
        read(&mut s, -1, 0, 0);
        assert_eq!(last_sent(&mut connection, &topic), None);
    }

    /// Nobody pressed the button: the brake came from the lever.
    #[test]
    fn a_brake_lever_lost_at_its_end_keeps_the_emergency_brake() {
        for name in ["eu07-desk", "ep08-desk", "cd163-desk", "en57-desk"] {
            let (mut s, mut connection) = playing(name);
            let (topic, on) = emergency_of(s.active_profile.as_ref().unwrap());
            read(&mut s, 8192, 16383, 0);
            assert_eq!(last_sent(&mut connection, &topic), Some(on), "{name}");
            read(&mut s, 8192, -1, 0);
            read(&mut s, 8192, -1, 0);
            assert_eq!(last_sent(&mut connection, &topic), None, "{name}");
            // The button can still release it.
            read(&mut s, 8192, -1, 1 << 9);
            read(&mut s, 8192, -1, 0);
            let sent = last_sent(&mut connection, &topic);
            assert!(
                sent.is_some_and(|v| !same_value(v.into(), on.into())),
                "{name}: {sent:?}"
            );
        }
    }

    /// `restart` cannot ask for the disconnect then, and the next client waits for the end of this one.
    #[test]
    fn a_client_with_a_full_queue_still_disconnects() {
        use std::io::{Read, Write};

        const DISCONNECT: [u8; 2] = [0xE0, 0];
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (client, connection) = Client::new(MqttOptions::new("test", HOST, port), 4);
        while try_send(&client, &Game::default(), "last", 0.0) {}
        assert!(client.try_disconnect().is_err());
        let cancel = Leaving {
            game: serde_json::from_str(include_str!("../../../../profiles/games/maszyna.json"))
                .unwrap(),
            ..Leaving::default()
        };
        cancel.now.store(true, Ordering::Relaxed);
        cancel.last().insert("release".into(), 0.0);
        let app = Bridge::new(AppState::default());
        std::thread::spawn(move || run(&app, &client, connection, &cancel));

        let (mut socket, _) = listener.accept().unwrap();
        // Long enough for every computer. Only a failure waits for it.
        let patience = Some(Duration::from_secs(20));
        socket.set_read_timeout(patience).unwrap();
        let (mut all, mut buf) = (Vec::new(), [0u8; 1024]);
        while !all.ends_with(&DISCONNECT) {
            let n = socket.read(&mut buf).unwrap();
            assert!(n > 0 && !buf[..n].starts_with(&[0xC0]), "no disconnect");
            if all.is_empty() {
                socket.write_all(&[0x20, 2, 0, 0]).unwrap(); // CONNACK
            }
            all.extend_from_slice(&buf[..n]);
        }
        let sent = all.windows(4).filter(|w| w == b"last").count();
        assert_eq!(sent, 4, "what waited goes out before it");
        // In the way in which the old game reads it.
        let release = b"release\x01\0\0\0\0";
        let count = all.windows(release.len()).filter(|w| w == release).count();
        assert_eq!(count, 1, "and so does what the queue refused");
    }

    #[test]
    fn a_cruise_control_that_was_refused_its_off_gets_it_later() {
        let (mut s, mut connection) = playing("traxx-e186-desk");
        let profile = s.active_profile.clone().unwrap();
        let button = profile.buttons.iter().find(|b| {
            b.topics()
                .any(|t| b.role_on(t) == Some(ControlRole::Cruise))
        });
        let topic = button.unwrap().mqtt_topic.clone();
        let on = profile.power_off(&topic).unwrap() + 1.0;
        read(&mut s, 8192, 0, 0);
        assert!(give(&mut s, &topic, on));
        last_sent(&mut connection, &topic);
        fill(&s);
        cab_changed(&mut s);
        assert!(s.given_power.contains(&topic));
        assert_eq!(last_sent(&mut connection, &topic), None);
        read(&mut s, 8192, 0, 0);
        assert_eq!(last_sent(&mut connection, &topic), Some(to_game(on - 1.0)));
        assert!(s.given_power.is_empty());
    }

    #[test]
    fn a_brake_lever_that_disappears_does_not_release_the_brake() {
        let (mut s, _connection) = playing("eu07-desk");
        let brake = "physics_input_general/main_brake";
        let at = |lever: i32, buttons: u64| ControllerState {
            axes: vec![8192, lever],
            buttons,
            timestamp: 0,
        };
        publish(&mut s, &at(12000, 0));
        let braking = s.mqtt_sent[brake];
        publish(&mut s, &at(-1, 0));
        assert_eq!(s.mqtt_sent[brake], braking);
        // The emergency brake works without the lever and can be released.
        publish(&mut s, &at(-1, 1 << 9));
        assert_eq!(s.mqtt_sent[brake], 8.0);
        publish(&mut s, &at(-1, 0));
        assert_ne!(s.mqtt_sent[brake], 8.0);
    }

    #[test]
    fn a_value_that_was_not_sent_is_not_remembered() {
        let (mut s, connection) = playing("impuls2-desk");
        publish(&mut s, &frame(16383, 0));
        drop(connection);
        link_lost(&mut s);
        assert_eq!(s.mqtt_sent["physics_input_impuls/drive_handle"], 1.0);
    }

    #[test]
    fn cab_and_pantographs_switch_by_turns_and_agree_with_the_screen() {
        for name in desks().into_iter().map(|p| p.name) {
            for index in [37, 38] {
                let (mut s, _connection) = playing(&name);
                let all = &s.active_profile.as_ref().unwrap().buttons;
                let b = all.iter().find(|b| b.index == index).unwrap().clone();
                // MaSzyna tells them, and has commands that switch by turns.
                if !b.extra.state_topic.is_empty() || b.button_type == ButtonType::Momentary {
                    assert!(name.starts_with("maszyna"), "{name}");
                    continue;
                }
                let off_topics = if b.extra.off_topic.is_empty() {
                    b.topics().cloned().collect()
                } else {
                    vec![b.extra.off_topic.clone()]
                };
                let lit = |s: &AppState| own_lamps(s).unwrap() >> index & 1 == 1;
                publish(&mut s, &frame(8192, 0));
                for round in 0..2 {
                    assert!(!lit(&s), "{name} {index}");
                    publish(&mut s, &frame(8192, 1 << index));
                    for t in b.topics() {
                        assert_eq!(s.mqtt_sent[t], to_game(b.value_on), "{name} {t}");
                    }
                    publish(&mut s, &frame(8192, 0));
                    assert!(lit(&s), "{name} {index} {round}");
                    publish(&mut s, &frame(8192, 1 << index));
                    for t in &off_topics {
                        assert_eq!(s.mqtt_sent[t], to_game(b.value_off), "{name} {t}");
                    }
                    publish(&mut s, &frame(8192, 0));
                }
                switched_on_screen(&mut s, &b.mqtt_topic, b.value_on);
                assert!(lit(&s), "{name} {index}");
                for t in &off_topics {
                    switched_on_screen(&mut s, t, b.value_off);
                }
                assert!(!lit(&s), "{name} {index}");
            }
        }
    }

    #[test]
    fn one_pantograph_left_up_keeps_the_button_on() {
        let (mut s, _connection) = playing("ed250-desk");
        publish(&mut s, &frame(8192, 0));
        publish(&mut s, &frame(8192, 1 << 37));
        switched_on_screen(&mut s, "physics_input_general/pantograph_front_rq", -1.0);
        assert_eq!(own_lamps(&s), Some(1 << 37));
        publish(&mut s, &frame(8192, 0));
        publish(&mut s, &frame(8192, 1 << 37));
        assert_eq!(
            s.mqtt_sent["physics_input_general/pantograph_back_rq"],
            -1.0
        );
    }

    /// Only this one is sent late after a gap (serial/reader.rs).
    #[test]
    fn one_button_is_the_emergency_brake() {
        for profile in desks() {
            assert_eq!(emergency(&profile, u64::MAX), 1 << 9, "{}", profile.name);
        }
        // A button that gives power on the topic of the lever is none, and is let go of with the link.
        let (mut s, _connection) = playing("eu07-desk");
        let profile = s.active_profile.as_mut().unwrap();
        let drive = profile.axes[0].mqtt_topic.clone();
        let horn = profile.buttons.iter_mut().find(|b| b.index == 8).unwrap();
        (horn.mqtt_topic, horn.value_on, horn.value_off) = (drive.clone(), 43.0, 0.0);
        assert_eq!(emergency(profile, u64::MAX), 1 << 9);
        publish(&mut s, &frame(-1, 0));
        publish(&mut s, &frame(-1, 1 << 8));
        assert_eq!(s.mqtt_sent[&drive], 43.0);
        link_lost(&mut s);
        assert_eq!(s.mqtt_sent[&drive], 0.0);
    }

    /// The older panel has no brake lever: there only the name of the topic says what the button does.
    #[test]
    fn every_emergency_button_is_known_as_a_brake() {
        let all = crate::models::controller_profile::tests::BUNDLED.iter();
        for json in all {
            let profile: ControllerProfile = serde_json::from_str(json).unwrap();
            let named = profile
                .buttons
                .iter()
                .filter(|b| b.name == "Emergency Stop");
            let bits = named.fold(0, |all, b| all | 1u64 << b.index);
            assert_eq!(emergency(&profile, u64::MAX), bits, "{}", profile.name);
        }
    }

    /// Dragon 2 with the lever `drive`, and the cruise control only on the screen.
    fn cruising(drive: i32) -> ControllerState {
        frame(drive, 0)
    }
    const CRUISE: &str = "physics_input_general/speed_ctrl";

    #[test]
    fn the_screen_gives_no_power_before_the_lever_was_at_zero() {
        let (mut s, _connection) = playing("dragon2-desk");
        connected(&mut s);
        s.controller_state = cruising(16383);
        publish(&mut s, &cruising(16383));
        assert!(!send_from_screen(&mut s, CRUISE, 60.0));
        // Off is no power.
        assert!(send_from_screen(&mut s, CRUISE, -1.0));
        s.controller_state = cruising(8192);
        publish(&mut s, &cruising(8192));
        assert!(send_from_screen(&mut s, CRUISE, 60.0));
    }

    #[test]
    fn a_lost_link_takes_back_the_power_from_the_screen() {
        let (mut s, _connection) = playing("dragon2-desk");
        s.controller_state = cruising(8192);
        publish(&mut s, &cruising(8192));
        assert!(send_from_screen(&mut s, CRUISE, 60.0));
        // There is no lever for it, and that alone does not switch it off.
        publish(&mut s, &cruising(8192));
        assert!(s.given_power.contains(CRUISE));
        assert_eq!(s.mqtt_sent.get(CRUISE), None);
        link_lost(&mut s);
        assert_eq!(s.mqtt_sent.get(CRUISE), Some(&-1.0));
        assert!(s.given_power.is_empty());
    }

    /// The vehicles whose cruise control has no lever on the desk: the topic, off, and a value with power.
    const WITHOUT_LEVER: [(&str, f32, f64); 4] = [
        ("elf-desk", -2.0, 80.0),
        ("br285-desk", 0.0, 4.0),
        ("traxx-e186-desk", 0.0, 4.0),
        ("ed250-desk", 0.0, 3.0),
    ];

    #[test]
    fn a_cruise_control_without_a_lever_waits_for_the_drive_lever() {
        for (name, off, power) in WITHOUT_LEVER {
            let (mut s, _connection) = playing(name);
            connected(&mut s);
            s.controller_state = frame(16383, 0);
            publish(&mut s, &frame(16383, 0));
            assert!(!send_from_screen(&mut s, CRUISE, power), "{name}");
            assert!(send_from_screen(&mut s, CRUISE, off.into()), "{name}");
            s.controller_state = frame(8192, 0);
            publish(&mut s, &frame(8192, 0));
            assert!(send_from_screen(&mut s, CRUISE, power), "{name}");
        }
    }

    #[test]
    fn there_is_no_cruise_control_without_the_position_of_the_drive_lever() {
        for (name, off, power) in WITHOUT_LEVER {
            let (mut s, _connection) = playing(name);
            for (lever, gives) in [(-1, false), (8192, true), (-1, false)] {
                s.controller_state = frame(lever, 0);
                publish(&mut s, &frame(lever, 0));
                assert_eq!(send_from_screen(&mut s, CRUISE, power), gives, "{name}");
                assert!(send_from_screen(&mut s, CRUISE, off.into()), "{name}");
            }
            publish(&mut s, &frame(-1, 1 << 62));
            assert!(s.given_power.is_empty(), "{name}: the button");
        }
    }

    /// A button whose "off" holds the speed: that is power too.
    #[test]
    fn an_off_with_power_waits_for_the_drive_lever() {
        let (mut s, _connection) = playing("traxx-e186-desk");
        let profile = s.active_profile.as_mut().unwrap();
        let button = profile.buttons.iter_mut().find(|b| b.index == 62).unwrap();
        (button.value_off, button.value_on) = (2.0, 3.0);
        s.switched_on.insert(CRUISE.into());
        for (lever, sent) in [(-1, None), (8192, Some(&2.0))] {
            publish(&mut s, &frame(lever, 0));
            publish(&mut s, &frame(lever, 1 << 62));
            assert_eq!(s.mqtt_sent.get(CRUISE), sent, "{lever}");
        }
        // It runs, and the sensor of the lever fails: then off is really off.
        publish(&mut s, &frame(8192, 0));
        publish(&mut s, &frame(8192, 1 << 62));
        assert_eq!(s.mqtt_sent.get(CRUISE), Some(&3.0));
        publish(&mut s, &frame(-1, 0));
        publish(&mut s, &frame(-1, 1 << 62));
        assert_eq!(s.mqtt_sent.get(CRUISE), Some(&0.0));
        assert!(s.given_power.is_empty());
    }

    /// A button that acts while it is held takes another way than a switch.
    #[test]
    fn a_held_cruise_button_waits_for_the_position_of_the_drive_lever() {
        let (mut s, mut connection) = playing("traxx-e186-desk");
        let profile = s.active_profile.as_mut().unwrap();
        let button = profile.buttons.iter_mut().find(|b| b.index == 62).unwrap();
        button.button_type = ButtonType::Momentary;
        for (lever, pressed, off) in [(-1, None, None), (8192, Some(2.0), Some(0.0))] {
            publish(&mut s, &frame(lever, 0));
            last_sent(&mut connection, CRUISE);
            publish(&mut s, &frame(lever, 1 << 62));
            assert_eq!(last_sent(&mut connection, CRUISE), pressed, "{lever}");
            publish(&mut s, &frame(lever, 0));
            assert_eq!(last_sent(&mut connection, CRUISE), off, "{lever}");
        }
    }

    /// The Dragon 2 has a lever for it. What it gives already goes on, also less or more of it.
    #[test]
    fn the_cruise_lever_waits_for_the_position_of_the_drive_lever() {
        let (mut s, mut connection) = playing("dragon2-desk");
        let mut at = |drive: i32, cruise: i32| {
            let controls = ControllerState {
                axes: vec![drive, 0, cruise],
                ..Default::default()
            };
            publish(&mut s, &controls);
            last_sent(&mut connection, CRUISE)
        };
        assert_eq!(at(-1, 0), Some(-1.0));
        assert_eq!(at(-1, 12000), None);
        // The drive lever is back, and nothing starts by itself.
        assert_eq!(at(8192, 12000), None);
        // Its off goes out once more, as with every lever that was held.
        assert_eq!(at(8192, 0), Some(-1.0));
        let given = at(8192, 12000).unwrap();
        let less = at(-1, 10000).unwrap();
        assert!(0.0 < less && less < given);
    }

    #[test]
    fn a_lost_link_and_another_cab_switch_a_cruise_control_without_a_lever_off() {
        for (name, off, power) in WITHOUT_LEVER {
            let changes: [fn(&mut AppState); 3] = [link_lost, cab_changed, connected];
            for change in changes {
                let (mut s, mut connection) = playing(name);
                s.controller_state = frame(8192, 0);
                publish(&mut s, &frame(8192, 0));
                assert!(send_from_screen(&mut s, CRUISE, power));
                assert_eq!(
                    last_sent(&mut connection, CRUISE),
                    Some(to_game(power)),
                    "{name}"
                );
                change(&mut s);
                assert_eq!(last_sent(&mut connection, CRUISE), Some(off), "{name}");
                // Only once, and not when it was off already. The game answered meanwhile.
                s.sent_releases.clear();
                change(&mut s);
                assert_eq!(last_sent(&mut connection, CRUISE), None, "{name}");
            }
        }
    }

    /// The game cannot hear "off" while it is away, so it hears it first when it is back.
    #[test]
    fn a_cruise_control_that_could_not_be_switched_off_is_with_the_next_connection() {
        let (mut s, _connection) = playing("elf-desk");
        s.controller_state = frame(8192, 0);
        publish(&mut s, &frame(8192, 0));
        assert!(send_from_screen(&mut s, CRUISE, 80.0));
        s.mqtt_connected = false;
        link_lost(&mut s);
        assert_eq!(s.mqtt_sent.get(CRUISE), None);
        connected(&mut s);
        assert_eq!(s.mqtt_sent.get(CRUISE), Some(&-2.0));
        assert!(s.given_power.is_empty());
    }

    /// TEMPOMAT, the button that switches it on and off by turns.
    #[test]
    fn the_cruise_button_goes_on_from_the_screen() {
        for (name, off, power) in &WITHOUT_LEVER[1..] {
            let (mut s, mut connection) = playing(name);
            let at = |buttons| frame(8192, buttons);
            let press = |s: &mut AppState| {
                publish(s, &at(1 << 62));
                publish(s, &at(0));
            };
            s.controller_state = at(0);
            publish(&mut s, &at(0));
            let lit = |s: &AppState| own_lamps(s).unwrap() >> 62 & 1 == 1;
            assert!(!lit(&s), "{name}");
            assert!(send_from_screen(&mut s, CRUISE, *power));
            switched_on_screen(&mut s, CRUISE, *power);
            assert!(lit(&s), "{name}");
            last_sent(&mut connection, CRUISE);
            press(&mut s);
            assert_eq!(last_sent(&mut connection, CRUISE), Some(*off), "{name}");
            assert!(!lit(&s), "{name}");
            // And off on the screen means on for the next press.
            press(&mut s);
            assert!(lit(&s), "{name}");
            assert!(send_from_screen(&mut s, CRUISE, (*off).into()));
            switched_on_screen(&mut s, CRUISE, (*off).into());
            assert!(!lit(&s), "{name}");
            press(&mut s);
            assert!(lit(&s), "{name}");
            link_lost(&mut s);
            assert!(!lit(&s), "{name}: its power is gone");
        }
    }

    /// What the lever gives would come right after the "off" of the screen, and without a lever "on" would last one frame.
    #[test]
    fn a_lever_for_the_cruise_control_shares_nothing_with_a_button() {
        for (lever, chosen) in [(Some(12288), -1.0), (None, 60.0)] {
            let (mut s, mut connection) = playing("dragon2-desk");
            let profile = s.active_profile.as_mut().unwrap();
            let button = serde_json::json!({"index": 62, "name": "Cruise", "type": "Switch",
                "mqttTopic": CRUISE, "valueOff": -1.0, "valueOn": 60.0});
            profile
                .buttons
                .push(serde_json::from_value(button).unwrap());
            let all = ControllerState {
                axes: vec![8192, 0, lever.unwrap_or(-1)],
                ..Default::default()
            };
            s.controller_state = all.clone();
            publish(&mut s, &all);
            last_sent(&mut connection, CRUISE);
            assert!(send_from_screen(&mut s, CRUISE, chosen));
            switched_on_screen(&mut s, CRUISE, chosen);
            publish(&mut s, &all);
            publish(&mut s, &all);
            assert_eq!(last_sent(&mut connection, CRUISE), Some(to_game(chosen)));
        }
    }

    /// An own function on the screen that springs back to "off".
    #[test]
    fn the_cruise_button_switches_on_again_after_a_function_that_springs_back() {
        let (mut s, _connection) = playing("traxx-e186-desk");
        s.controller_state = frame(8192, 0);
        publish(&mut s, &frame(8192, 0));
        assert!(send_from_screen(&mut s, CRUISE, 3.0));
        switched_on_screen(&mut s, CRUISE, 3.0);
        s.screen_releases.insert(CRUISE.into(), 0.0);
        release_from_screen(&mut s, CRUISE);
        assert_eq!(own_lamps(&s).unwrap() >> 62 & 1, 0);
        publish(&mut s, &frame(8192, 1 << 62));
        assert_eq!(s.mqtt_sent.get(CRUISE), Some(&2.0));
    }

    /// Its "off" holds the speed, which is power: the "off" of the screen is another one.
    #[test]
    fn a_button_without_a_real_off_is_off_after_the_screen() {
        let (mut s, _connection) = playing("traxx-e186-desk");
        let profile = s.active_profile.as_mut().unwrap();
        let button = profile.buttons.iter_mut().find(|b| b.index == 62).unwrap();
        (button.value_off, button.value_on) = (2.0, 3.0);
        for (value, on) in [(2.0, true), (0.0, false)] {
            switched_on_screen(&mut s, CRUISE, value);
            assert_eq!(s.switched_on.contains(CRUISE), on, "{value}");
        }
    }

    #[test]
    fn the_cruise_button_waits_for_the_drive_lever_too() {
        for (name, off, _) in &WITHOUT_LEVER[1..] {
            let (mut s, _connection) = playing(name);
            connected(&mut s);
            let press = |s: &mut AppState, lever| {
                publish(s, &frame(lever, 0));
                publish(s, &frame(lever, 1 << 62));
                publish(s, &frame(lever, 0));
                s.mqtt_sent.get(CRUISE).copied()
            };
            // Nothing goes out, and the next press still means "on".
            assert_eq!(press(&mut s, 16383), None, "{name}");
            assert_eq!(press(&mut s, 8192), Some(2.0), "{name}");
            link_lost(&mut s);
            assert_eq!(s.mqtt_sent.get(CRUISE), Some(off), "{name}");
            assert_eq!(press(&mut s, 16383), Some(*off), "{name}");
            assert_eq!(press(&mut s, 8192), Some(2.0), "{name}");
        }
    }

    #[test]
    fn the_screen_works_the_brakes_while_the_power_is_held() {
        let (mut s, _connection) = playing("elf-desk");
        connected(&mut s);
        s.controller_state = frame(16383, 0);
        publish(&mut s, &frame(16383, 0));
        assert!(waits_for_zero(&s, &s.controller_state));
        assert!(send_from_screen(
            &mut s,
            "physics_input_general/main_brake",
            4.0
        ));
        link_lost(&mut s);
        assert_eq!(s.mqtt_sent.get("physics_input_general/main_brake"), None);
    }

    #[test]
    fn a_game_that_reports_another_cab_takes_the_power_until_zero() {
        let (mut s, _connection) = playing("impuls2-desk");
        s.game.cab_topic = "vehicle/session".into();
        let tell = |s: &mut AppState, payload: &[u8]| {
            heard(s, "vehicle/session".into(), payload);
            publish(s, &frame(16383, 0));
            s.mqtt_sent["physics_input_impuls/drive_handle"]
        };
        let drive = |s: &mut AppState| {
            publish(s, &frame(8192, 0));
            publish(s, &frame(16383, 0));
        };
        // Any other value counts, also a smaller one, a text and none at all.
        for payload in [&b"\x01\0\0\x80\x3f"[..], b"\x01\0\0\0\0", b"EU07", b""] {
            drive(&mut s);
            assert_eq!(tell(&mut s, payload), 0.0, "{payload:?}");
            drive(&mut s);
            assert_eq!(tell(&mut s, payload), 1.0, "the same again: {payload:?}");
        }
    }

    /// The value of a topic, as the game writes it.
    fn told(s: &mut AppState, topic: &str, value: f32) {
        let payload = [&[TYPE_FLOAT][..], &value.to_le_bytes()].concat();
        heard(s, topic.into(), &payload);
    }

    const CONTROLLER: &str = "command/mastercontrollerset";
    const HIGH: &str = "lever/mastercontrollerset/high";

    #[test]
    fn a_lever_takes_the_range_that_the_game_reports() {
        let (mut s, _connection) = playing("maszyna-eu07-desk");
        s.simulator_state.gauges.clear();
        connected(&mut s);
        let drive = |s: &mut AppState, lever| {
            publish(s, &frame(lever, 0));
            s.mqtt_sent[CONTROLLER]
        };
        // It was at zero, but the game did not say yet which lever that is.
        for lever in [16383, 8192, 16383] {
            assert_eq!(drive(&mut s, lever), 0.0);
        }
        told(&mut s, HIGH, 28.0);
        assert_eq!(drive(&mut s, 16383), 0.0, "in power when the game told");
        assert_eq!([8192, 16383].map(|l| drive(&mut s, l)), [0.0, 28.0]);
        // Fewer positions than the profile has steps, and no lever stands between two of them.
        for lever in (8192..16383).step_by(97) {
            assert_eq!(drive(&mut s, lever).fract(), 0.0, "{lever}");
        }
        // Another vehicle. The same again changes nothing.
        told(&mut s, HIGH, 43.0);
        assert_eq!(drive(&mut s, 16383), 0.0);
        assert_eq!([8192, 16383].map(|l| drive(&mut s, l)), [0.0, 43.0]);
        told(&mut s, HIGH, 43.0);
        assert_eq!(drive(&mut s, 16383), 43.0);
        // The engine room has no controller.
        heard(&mut s, HIGH.into(), b"");
        assert_eq!([16383, 8192, 16383].map(|l| drive(&mut s, l)), [0.0; 3]);
        // A range of nothing is none.
        told(&mut s, HIGH, 0.0);
        assert_eq!([8192, 16383].map(|l| drive(&mut s, l)), [0.0; 2]);
    }

    /// The Elf has the controller too, but its last position "without power" holds the power that it had. Only 0 takes it off.
    #[test]
    fn a_lost_lever_takes_the_power_off_where_the_position_without_power_holds_it() {
        let (mut s, mut connection) = playing("maszyna-eu07-desk");
        told(&mut s, HIGH, 5.0);
        told(&mut s, "lever/mastercontrollerset/nopower", 4.0);
        publish(&mut s, &frame(8192, 0));
        publish(&mut s, &frame(16383, 0));
        assert_eq!(last_sent(&mut connection, CONTROLLER), Some(5.0));
        link_lost(&mut s);
        assert_eq!(last_sent(&mut connection, CONTROLLER), Some(0.0));
    }

    /// The topics of the controller and its shunt field with what they got, in order.
    fn drive_messages(connection: &mut rumqttc::Connection) -> Vec<(String, f32)> {
        connection.eventloop.clean();
        let all = std::mem::take(&mut connection.eventloop.pending);
        let all = all.into_iter().filter_map(|request| {
            let rumqttc::Request::Publish(p) = request else {
                return None;
            };
            let value = p.payload.last_chunk().map(|b| f32::from_le_bytes(*b))?;
            p.topic
                .contains("controllerset")
                .then_some((p.topic, value))
        });
        all.collect()
    }

    /// The ET22 does not let its controller move down while the shunt field is on.
    #[test]
    fn the_shunt_field_goes_off_before_the_controller() {
        type Off = fn(&mut AppState);
        const FIELD: &str = "command/secondcontrollerset";
        let zeros = [(FIELD.to_owned(), 0.0), (CONTROLLER.to_owned(), 0.0)];
        // The link lost in power and after the lever was pulled back, the field switched off after that, and the lever lost.
        let choose: Off = |s| assert!(send_from_screen(s, FIELD, 0.0));
        let fault: Off = |s| publish(s, &frame(-1, 0));
        for (lever, off) in [
            (16383, link_lost as Off),
            (8192, link_lost),
            (8192, choose),
            (16383, fault),
            (8192, fault),
        ] {
            let (mut s, mut connection) = playing("maszyna-eu07-desk");
            s.controller_state = frame(16383, 0);
            publish(&mut s, &frame(8192, 0));
            publish(&mut s, &frame(16383, 0));
            assert!(send_from_screen(&mut s, FIELD, 1.0));
            publish(&mut s, &frame(lever, 0));
            drive_messages(&mut connection);
            off(&mut s);
            assert_eq!(drive_messages(&mut connection), zeros, "{lever}");
        }

        // The queue is full just then.
        let (mut s, mut connection) = playing("maszyna-eu07-desk");
        s.controller_state = frame(16383, 0);
        publish(&mut s, &frame(8192, 0));
        publish(&mut s, &frame(16383, 0));
        assert!(send_from_screen(&mut s, FIELD, 1.0));
        fill(&s);
        link_lost(&mut s);
        drive_messages(&mut connection);
        send_later(&mut s);
        assert_eq!(drive_messages(&mut connection)[..2], zeros);
    }

    /// There is a game that takes no power before it heard a zero in this cab, and forgets what it refused.
    #[test]
    fn the_zero_goes_out_before_the_power_in_another_cab() {
        for lever in [8192, 16383] {
            let (mut s, mut connection) = playing("maszyna-eu07-desk");
            publish(&mut s, &frame(8192, 0));
            publish(&mut s, &frame(lever, 0));
            s.game.cab_topic = "vehicle/session".into();
            told(&mut s, "vehicle/session", 2.0);
            last_sent(&mut connection, CONTROLLER);
            publish(&mut s, &frame(lever, 0));
            // Through zero and on, faster than the levers are sent again.
            publish(&mut s, &frame(8192, 0));
            assert_eq!(last_sent(&mut connection, CONTROLLER), Some(0.0));
            publish(&mut s, &frame(16383, 0));
            assert_eq!(last_sent(&mut connection, CONTROLLER), Some(43.0));
        }
    }

    /// `MaSzyna` leaves a value without its type out, `SimRail` takes only the bare one.
    #[test]
    fn each_game_gets_its_values_as_it_reads_them() {
        for (vehicle, game, expected) in [
            (
                "maszyna-eu07-desk",
                include_str!("../../../../profiles/games/maszyna.json"),
                &b"\x01\0\0\x80\x3f"[..],
            ),
            (
                "impuls2-desk",
                include_str!("../../../../profiles/games/simrail.json"),
                b"\0\0\x80\x3f",
            ),
        ] {
            let (mut s, mut connection) = playing(vehicle);
            s.game = serde_json::from_str(game).unwrap();
            connection.eventloop.clean();
            connection.eventloop.pending.clear();
            assert!(send(&mut s, "a/button", 1.0));
            connection.eventloop.clean();
            let sent = connection.eventloop.pending.pop_front();
            let Some(rumqttc::Request::Publish(p)) = sent else {
                panic!("{sent:?}");
            };
            assert_eq!(p.payload[..], *expected, "{vehicle}");
        }
    }

    /// The way to the game is full just when the lever stands at zero.
    #[test]
    fn a_zero_that_did_not_go_out_gives_no_power() {
        let (mut s, mut connection) = playing("maszyna-eu07-desk");
        connected(&mut s);
        let client = s.mqtt_client.clone().unwrap();
        while try_send(&client, &s.game, "full", 0.0) {}
        publish(&mut s, &frame(8192, 0));
        last_sent(&mut connection, CONTROLLER);
        for lever in [16383, 16383, 8192] {
            publish(&mut s, &frame(lever, 0));
            assert_ne!(last_sent(&mut connection, CONTROLLER), Some(43.0));
        }
        publish(&mut s, &frame(16383, 0));
        assert_eq!(last_sent(&mut connection, CONTROLLER), Some(43.0));
    }

    /// A release that finds the queue full goes out later, from a button and from the screen. A newer press counts more.
    #[test]
    fn a_release_that_did_not_go_out_is_sent_later() {
        const CLOSE: &str = "command/linebreakerclose";
        let pressed = frame(8192, 1 << 36);
        let free = frame(8192, 0);
        for from_screen in [false, true] {
            let (mut s, mut connection) = playing("maszyna-unit-desk");
            publish(&mut s, &free);
            publish(&mut s, &pressed);
            assert_eq!(last_sent(&mut connection, CLOSE), Some(1.0));
            let client = s.mqtt_client.clone().unwrap();
            while try_send(&client, &s.game, "full", 0.0) {}
            if from_screen {
                release(&mut s, CLOSE, 0.0);
            } else {
                publish(&mut s, &free);
            }
            assert_eq!(last_sent(&mut connection, CLOSE), None);
            let now = if from_screen { &pressed } else { &free };
            publish(&mut s, now);
            assert_eq!(last_sent(&mut connection, CLOSE), Some(0.0));
            publish(&mut s, now);
            assert_eq!(last_sent(&mut connection, CLOSE), None);
        }

        let (mut s, mut connection) = playing("maszyna-unit-desk");
        s.unsent_releases.insert(CLOSE.into(), 0.0);
        assert!(send(&mut s, CLOSE, 1.0));
        publish(&mut s, &free);
        assert_eq!(last_sent(&mut connection, CLOSE), Some(1.0));
    }

    /// Full braking is not the emergency brake, only the button is.
    #[test]
    fn a_lever_stops_before_the_emergency_brake_that_the_game_reports() {
        const JOINT: &str = "command/jointcontrollerset";
        const END: &str = "lever/jointcontrollerset/emergency";
        let (mut s, _connection) = playing("maszyna-unit-desk");
        let lowest = |s: &mut AppState| {
            publish(s, &frame(8192, 0));
            assert_eq!(s.mqtt_sent[JOINT], 0.5);
            publish(s, &frame(0, 0));
            s.mqtt_sent[JOINT]
        };
        connected(&mut s);
        told(&mut s, END, -10.0);
        assert_eq!(lowest(&mut s), 0.05);
        publish(&mut s, &frame(0, 1 << 9));
        assert_eq!(s.mqtt_sent["command/trainbrakeset"], 1.0);
        // Another vehicle without such an end, then one with the emergency brake at the other end.
        heard(&mut s, END.into(), b"");
        assert_eq!(lowest(&mut s), 0.0);
        told(&mut s, END, 10.0);
        assert_eq!(lowest(&mut s), 0.0);
    }

    /// The game tells about its levers a moment after the connect. Until then the lever is held, but it does not let go of the
    /// brake that the game may still have.
    #[test]
    fn a_braking_lever_sends_no_neutral_before_the_game_told_about_it() {
        const JOINT: &str = "command/jointcontrollerset";
        let (mut s, mut connection) = playing("maszyna-unit-desk");
        let told = s.simulator_state.gauges.clone();
        publish(&mut s, &frame(0, 0));
        let braking = last_sent(&mut connection, JOINT);
        s.simulator_state.gauges.clear();
        connected(&mut s);
        fit_levers(&mut s);
        publish(&mut s, &frame(0, 0));
        s.resend_levers = Some(Instant::now());
        publish(&mut s, &frame(0, 0));
        assert_eq!(last_sent(&mut connection, JOINT), None);
        s.simulator_state.gauges = told;
        fit_levers(&mut s);
        publish(&mut s, &frame(0, 0));
        assert_eq!(last_sent(&mut connection, JOINT), braking);
    }

    /// The positions of three valves of the game: Elf, Impuls and EN57.
    #[test]
    fn the_brake_lever_follows_the_valve_and_brakes_in_emergency_only_at_its_end() {
        const BRAKE: &str = "command/trainbrakeset";
        let (mut s, _connection) = playing("maszyna-unit-desk");
        for (high, full, running_value, full_value) in [
            (3.0, 2.0, 0.25, 0.75),
            (4.0, 3.0, 0.2, 0.8),
            (10.0, 9.0, 0.091, 0.909),
        ] {
            told(&mut s, "lever/trainbrakeset/high", high);
            told(&mut s, "lever/trainbrakeset/full", full);
            // The rests of S10, and the way from the fifth to the last.
            for (place, value) in [
                (0.0, running_value),
                (0.2, running_value),
                (0.8, full_value),
                (0.89, full_value),
                (0.9, 1.0),
                (1.0, 1.0),
            ] {
                read(&mut s, 8192, crate::models::axis_at(place), 0);
                assert_eq!(s.mqtt_sent[BRAKE], value, "{high} at {place}");
            }
            // Without the lever the emergency brake goes back to running too.
            read(&mut s, 8192, -1, 1 << 9);
            assert_eq!(s.mqtt_sent[BRAKE], 1.0);
            read(&mut s, 8192, -1, 0);
            assert!((s.mqtt_sent[BRAKE] - running_value).abs() < 0.001, "{high}");
        }
        // Positions that make no sense, or none in the next vehicle: the values of the profile count again, not those of the last
        // vehicle.
        let profile_counts = |s: &mut AppState| {
            for (place, value) in [(0.2, 0.25), (0.8, 0.75)] {
                read(s, 8192, crate::models::axis_at(place), 0);
                assert_eq!(s.mqtt_sent[BRAKE], value, "{place}");
            }
            read(s, 8192, -1, 1 << 9);
            read(s, 8192, -1, 0);
            assert_eq!(s.mqtt_sent[BRAKE], 0.25);
        };
        told(&mut s, "lever/trainbrakeset/full", -5.0);
        profile_counts(&mut s);
        told(&mut s, "lever/trainbrakeset/full", 9.0);
        read(&mut s, 8192, crate::models::axis_at(0.8), 0);
        assert_eq!(s.mqtt_sent[BRAKE], 0.909);
        heard(&mut s, "lever/trainbrakeset/full".into(), b"");
        profile_counts(&mut s);
        // Nor those of the last session, before the new one told anything.
        told(&mut s, "lever/trainbrakeset/full", 9.0);
        s.simulator_state.gauges.clear();
        connected(&mut s);
        profile_counts(&mut s);
        // A profile may leave all of it to the game.
        for axis in &mut s.active_profile.as_mut().unwrap().axes {
            axis.service_end = None;
        }
        for (position, value) in [
            ("low", -1.0),
            ("high", 4.0),
            ("running", 0.0),
            ("full", 3.0),
        ] {
            told(&mut s, &format!("lever/trainbrakeset/{position}"), value);
        }
        read(&mut s, 8192, crate::models::axis_at(0.85), 0);
        assert_eq!(s.mqtt_sent[BRAKE], 0.8);
    }

    /// Without a brake lever nothing else would correct the position. Later it would let go of the brake of another vehicle.
    #[test]
    fn a_brake_let_go_of_before_the_valve_is_known_goes_to_its_running_position() {
        const BRAKE: &str = "command/trainbrakeset";
        for late in [false, true] {
            let (mut s, mut connection) = playing("maszyna-unit-desk");
            read(&mut s, 8192, -1, 1 << 9);
            s.simulator_state.gauges.clear();
            connected(&mut s);
            read(&mut s, 8192, -1, 0);
            assert_eq!(last_sent(&mut connection, BRAKE), Some(0.25));
            // No test waits, and none depends on how fast the computer is.
            let now = Instant::now();
            s.sent_releases.get_mut(BRAKE).unwrap().at = if late {
                now.checked_sub(RESEND).unwrap()
            } else {
                now + Duration::from_mins(1)
            };
            for (position, value) in [
                ("low", -1.0),
                ("high", 4.0),
                ("running", 0.0),
                ("full", 3.0),
            ] {
                told(&mut s, &format!("lever/trainbrakeset/{position}"), value);
            }
            read(&mut s, 8192, -1, 0);
            let sent = last_sent(&mut connection, BRAKE);
            assert_eq!(sent, (!late).then_some(0.2));
            read(&mut s, 8192, -1, 0);
            assert_eq!(last_sent(&mut connection, BRAKE), None);
            // The emergency brake still works, and counts more than the release.
            read(&mut s, 8192, -1, 1 << 9);
            assert_eq!(last_sent(&mut connection, BRAKE), Some(1.0));
        }
    }

    /// Tells the valve of a brake that goes from -1 to 4.
    fn tell_valve(s: &mut AppState, running: f32) {
        let positions = [("low", -1.0), ("high", 4.0), ("full", 3.0)];
        for (position, value) in positions.into_iter().chain([("running", running)]) {
            told(s, &format!("lever/trainbrakeset/{position}"), value);
        }
    }

    /// Only the running position follows the valve, also when the valve changes. A function with a value of its own keeps it.
    #[test]
    fn the_valve_corrects_no_release_but_the_running_position() {
        const BRAKE: &str = "command/trainbrakeset";
        for (off, corrected) in [(0.25, [Some(0.2), Some(0.4)]), (0.6, [None, None])] {
            let (mut s, mut connection) = playing("maszyna-unit-desk");
            read(&mut s, 8192, -1, 0);
            forget_levers(&mut s);
            assert!(release(&mut s, BRAKE, off));
            last_sent(&mut connection, BRAKE);
            for (running, expected) in [0.0, 1.0].into_iter().zip(corrected) {
                // No test depends on how fast the computer is.
                s.sent_releases.get_mut(BRAKE).unwrap().at =
                    Instant::now() + Duration::from_mins(1);
                tell_valve(&mut s, running);
                read(&mut s, 8192, -1, 0);
                assert_eq!(last_sent(&mut connection, BRAKE), expected);
            }
        }
    }

    /// The valve of the last session is forgotten, but what it was let go of to still means running: after a new connection,
    /// after a new choice of the vehicle, and while the queue is full.
    #[test]
    fn a_brake_let_go_of_runs_with_the_valve_of_the_next_session() {
        const BRAKE: &str = "command/trainbrakeset";
        for (chosen_again, full) in [(false, false), (true, false), (false, true)] {
            let (mut s, mut connection) = playing("maszyna-unit-desk");
            read(&mut s, 8192, -1, 0);
            tell_valve(&mut s, 0.0);
            assert!(release(&mut s, BRAKE, 0.2));
            // Too old for a correction at once, but the game may not have heard it.
            s.sent_releases.get_mut(BRAKE).unwrap().at =
                Instant::now().checked_sub(RESEND).unwrap();
            last_sent(&mut connection, BRAKE);

            if chosen_again {
                forget_levers(&mut s);
                let another = s.active_profile.as_mut().unwrap();
                another.axes.iter_mut().for_each(|a| a.valve_service = None);
            }
            s.simulator_state.gauges.clear();
            if full {
                fill(&s);
            }
            connected(&mut s);
            if let Some(release) = s.sent_releases.get_mut(BRAKE) {
                release.at = Instant::now() + Duration::from_mins(1);
            }
            tell_valve(&mut s, 1.0);
            last_sent(&mut connection, "");
            send_later(&mut s);
            assert_eq!(last_sent(&mut connection, BRAKE), Some(0.4));
        }
    }

    /// Both sides of the lever have a scale of their own in the game.
    #[test]
    fn full_braking_does_not_depend_on_the_positions_for_power() {
        const JOINT: &str = "command/jointcontrollerset";
        let (mut s, _connection) = playing("maszyna-unit-desk");
        told(&mut s, "lever/jointcontrollerset/emergency", -10.0);
        for high in [5.0, 10.0, 20.0] {
            told(&mut s, "lever/jointcontrollerset/high", high);
            publish(&mut s, &frame(8192, 0));
            publish(&mut s, &frame(0, 0));
            assert_eq!(s.mqtt_sent[JOINT], 0.05, "{high}");
        }
    }

    #[test]
    fn a_lever_at_zero_is_not_asked_to_go_there_without_a_game() {
        let (mut s, _connection) = playing("maszyna-unit-desk");
        s.mqtt_connected = false;
        s.simulator_state.gauges.clear();
        link_lost(&mut s);
        publish(&mut s, &frame(16383, 0));
        assert!(waits_for_zero(&s, &frame(16383, 0)));
        publish(&mut s, &frame(8192, 0));
        assert!(!waits_for_zero(&s, &frame(8192, 0)));
        // The game holds it again.
        connected(&mut s);
        publish(&mut s, &frame(16383, 0));
        assert_eq!(s.mqtt_sent["command/jointcontrollerset"], 0.5);
    }

    /// The driver sits in another vehicle than the chosen one. The brake button works also there.
    #[test]
    fn a_vehicle_without_the_lever_gets_no_power_but_the_emergency_brake() {
        let (mut s, _connection) = playing("maszyna-unit-desk");
        s.simulator_state.gauges.clear();
        connected(&mut s);
        told(&mut s, HIGH, 43.0);
        publish(&mut s, &frame(8192, 0));
        publish(&mut s, &frame(16383, 0));
        assert_eq!(s.mqtt_sent["command/jointcontrollerset"], 0.5);
        publish(&mut s, &frame(16383, 1 << 9));
        assert_eq!(s.mqtt_sent["command/trainbrakeset"], 1.0);
    }

    #[test]
    fn values_that_are_gone_are_not_shown_any_more() {
        let (mut s, _connection) = playing("impuls2-desk");
        s.game.cab_topic = "vehicle/session".into();
        let shp = "physics_output_impuls/shp";
        let on = b"\x01\0\0\x80\x3f";
        let lit = |s: &AppState| s.simulator_state.lamps.get(shp).copied();
        assert!(heard(&mut s, shp.into(), on));
        // MaSzyna sends a lamp that is lit in the other cab too only once.
        heard(&mut s, "vehicle/session".into(), b"1");
        heard(&mut s, "vehicle/session".into(), b"2");
        assert_eq!(lit(&s), Some(true));
        assert!(heard(&mut s, shp.into(), b""));
        assert_eq!(lit(&s), None);
    }

    /// What every desk needs to stop, whatever the vehicle calls it.
    #[test]
    fn every_desk_can_brake() {
        for p in desks() {
            let button = |i: u8| p.buttons.iter().find(|b| b.index == i).unwrap();
            let stop = button(9);
            let lever = p.axes.iter().find(|a| a.mqtt_topic == stop.mqtt_topic);
            // Elf brakes with the lowest position of its drive lever.
            let on_drive_lever = lever.is_some_and(|a| a.power_off().is_some());
            assert!(!stop.mqtt_topic.is_empty(), "{}", p.name);
            assert_ne!(
                stop.value_on < stop.value_off,
                !on_drive_lever,
                "{}",
                p.name
            );
            let ack = button(6);
            assert!(ack.value_on > ack.value_off, "{}", p.name);
            if let Some(brake) = p.axes.iter().find(|a| a.index == 1) {
                assert!(
                    brake.output_value(0.0) < brake.output_value(1.0),
                    "{}",
                    p.name
                );
            }
        }
    }

    #[test]
    fn stored_stops_reach_every_step() {
        for profile in desks() {
            for axis in profile.axes.iter().filter(|a| a.step_labels.len() > 1) {
                for (step, label) in axis.step_labels.iter().enumerate() {
                    let raw = (axis.place_of(step) * 16383.0).round() / 16383.0;
                    let shown = axis.compute_display_output(raw);
                    assert_eq!(&shown, label, "{} {}", profile.name, axis.name);
                }
            }
        }
    }

    /// Against a minimal broker: a connect sends the lever but no switch.
    #[test]
    fn connect_sends_levers_and_switches_only_on_change() {
        use std::io::{Read, Write};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (client, mut connection) = Client::new(MqttOptions::new("test", HOST, port), 64);
        std::thread::spawn(move || while connection.recv().is_ok_and(|e| e.is_ok()) {});

        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        let mut received = move || {
            let (mut all, mut buf) = (Vec::new(), [0u8; 1024]);
            while let Ok(n @ 1..) = socket.read(&mut buf) {
                all.extend_from_slice(&buf[..n]);
                if all.starts_with(&[0x10]) {
                    socket.write_all(&[0x20, 2, 0, 0]).unwrap(); // CONNACK
                    all.clear();
                }
            }
            String::from_utf8_lossy(&all).into_owned()
        };
        received();

        let mut s = AppState {
            active_profile: Some(impuls()),
            mqtt_client: Some(client),
            mqtt_connected: true,
            ..Default::default()
        };
        let mut controls = ControllerState {
            axes: vec![8192],
            ..Default::default()
        };
        publish(&mut s, &controls);
        let first = received();
        assert!(first.contains("physics_input_impuls/drive_handle"));
        assert!(!first.contains("horn"));

        controls.buttons = 1 << 3;
        publish(&mut s, &controls);
        let second = received();
        assert!(second.contains("physics_input_impuls/horn"));
        assert!(!second.contains("drive_handle"));
    }
}
