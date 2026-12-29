//! The test on the real lever. This drives a motor in a person's hand.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dragon_bridge::commands::controller::{CurveCommand, CurveRequest, set_curve};
use dragon_bridge::models::AXIS_CENTER;
use dragon_bridge::state::Bridge;
use dragon_bridge_ui as kit;
use egui::RichText;

use crate::controller::{LeverStatus, version_parts};
use crate::feels;
use crate::haptics_controls as controls;
use crate::i18n::tr;
use crate::live::View;
use crate::widgets;
use dragon_bridge_ui::Palette;

/// The first firmware with force curves.
const CURVES_SINCE: [u32; 3] = [3, 3, 0];
/// The desk ends a trial after 5 s. Until then, and a bit longer, leaving sends a stop.
const TRIAL: Duration = Duration::from_secs(7);

pub type Sender = Arc<dyn Fn(&Bridge, &CurveRequest) -> dragon_bridge::error::Result + Send + Sync>;

/// What the desk and the curve allow now.
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    pub available: bool,
    pub active: bool,
    pub trial: bool,
    pub gate: Gate,
}

/// Whether a curve may be written now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    Open,
    /// With the reason as a text of the catalogue, when the driver can do something about it.
    Closed(Option<&'static str>),
}

impl Default for Gate {
    fn default() -> Self {
        Self::Closed(None)
    }
}

/// `lever` is None for a desk without this lever.
pub fn state(v: &View, lever: Option<usize>, base: u8, valid: bool) -> State {
    let on_lever = v.live.as_ref().zip(lever);
    let active = on_lever.is_some_and(|(live, i)| live.has_custom_curve(i));
    let trial = on_lever.is_some_and(|(live, i)| live.has_trial(i));
    let mut state = State {
        active,
        trial,
        ..State::default()
    };
    let (Some(config), Some((live, i))) = (&v.config, on_lever) else {
        return state;
    };
    state.available = config.is_desk()
        && config.revision.is_some()
        && live.revision == config.revision
        && version_parts(&config.version) >= CURVES_SINCE;
    let (lever, sensor) = (config.levers.get(i), live.levers.get(i));
    let healthy = state.available
        && config.gamepad.unwrap_or(0) == 0
        && live.is_idle()
        && live.power_board
        && live.is_supplied()
        && sensor.is_some_and(|s| {
            s.status == LeverStatus::Ready
                && s.is_driven()
                && s.temperature.is_some_and(|t| t < 60.0)
        });
    let at_rest = lever.zip(sensor).is_some_and(|(l, s)| {
        let rest = if l.brake || base == feels::DRAGON_CRUISE {
            0
        } else {
            AXIS_CENTER
        };
        s.value == Some(rest)
    });
    let matching = lever.is_some_and(|l| l.feel == Some(base));
    let ready = valid && healthy && at_rest && matching && live.trial_mask == 0;
    state.gate = if ready {
        Gate::Open
    } else if !state.available || trial {
        Gate::Closed(None)
    } else {
        Gate::Closed(Some(if !valid {
            /* tr */
            "Correct the graph before testing."
        } else if !matching {
            /* tr */
            "First select the matching factory profile and calibrate the lever."
        } else if !healthy {
            /* tr */
            "Close the game, disable gamepad mode and check the drive."
        } else {
            /* tr */
            "Move the lever to neutral, OFF or released."
        }))
    };
    state
}

/// What the owner asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Trial,
    Apply,
}

/// Stopping is never held back by a write that is still on its way.
pub fn stop_button(ui: &mut egui::Ui, active: bool) -> bool {
    let mut text = tr("Stop and restore preset").to_owned();
    if active {
        text += " · Esc";
    }
    let kind = if active {
        kit::Button::Danger
    } else {
        kit::Button::Normal
    };
    controls::button(ui, None, &text, kind, active).clicked()
}

/// The part of the page about the lever on the desk.
pub fn show(ui: &mut egui::Ui, device: &Device, s: State) -> Option<Action> {
    let p = Palette::get();
    ui.separator();
    widgets::subtitle(ui, tr("Physical lever"));
    if s.active {
        widgets::note(
            ui,
            tr(
                "The desk keeps its last applied curve. Changes in this window only affect the preview.",
            ),
        );
    }
    let status = if !s.available {
        /* tr */
        "Preview only · connect a desk with firmware 3.3"
    } else if s.trial {
        /* tr */
        "Test active · max 5 s"
    } else if s.active {
        /* tr */
        "Custom curve active on this lever"
    } else {
        /* tr */
        "Factory tuning active"
    };
    ui.label(RichText::new(tr(status)).size(14.0).color(p.ink));
    if let Gate::Closed(Some(reason)) = s.gate {
        widgets::note(ui, tr(reason));
    }
    let mut action = None;
    let idle = s.gate == Gate::Open && !device.busy();
    ui.horizontal_wrapped(|ui| {
        let test = tr("Test 5 s · 25%");
        if controls::button(ui, None, test, kit::Button::Normal, idle && !s.active).clicked() {
            action = Some(Action::Trial);
        }
        let apply = tr("Apply for session");
        if controls::button(ui, None, apply, kit::Button::Primary, idle).clicked() {
            action = Some(Action::Apply);
        }
    });
    // While a curve is on the lever the button stays at the bottom of the page instead.
    if !s.active && !device.may_run() {
        stop_button(ui, false);
    }
    if device.failed() {
        let text = tr("Write rejected. Check drive and connection.");
        ui.label(RichText::new(text).size(13.0).color(p.danger));
    }
    action
}

pub struct Device {
    send: Sender,
    /// Writes of a curve on their way.
    busy: Arc<AtomicUsize>,
    /// The last write was refused.
    failed: Arc<AtomicBool>,
    written: Arc<Mutex<Vec<Written>>>,
    /// Writes so far.
    count: u64,
    /// The connection of `written`, as [`View::connection`] counts them.
    connection: u64,
}

/// A curve this window sent that no stop has ended yet. Whether the desk took it, or shows it, does not matter: a stop
/// must be possible.
struct Written {
    lever: u8,
    number: u64,
    /// When a trial is over in any case.
    until: Option<Instant>,
}

impl Default for Device {
    fn default() -> Self {
        Self {
            send: Arc::new(|bridge, request| set_curve(request, bridge)),
            busy: Arc::default(),
            failed: Arc::default(),
            written: Arc::default(),
            count: 0,
            connection: 0,
        }
    }
}

impl Device {
    /// A test puts its own desk behind the writes.
    #[cfg(test)]
    pub fn send_with(&mut self, send: Sender) {
        self.send = send;
    }

    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst) > 0
    }

    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::SeqCst)
    }

    pub fn refuse(&self) {
        self.failed.store(true, Ordering::SeqCst);
    }

    fn written(&self) -> MutexGuard<'_, Vec<Written>> {
        let mut written = self
            .written
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        written.retain(|w| w.until.is_none_or(|until| Instant::now() < until));
        written
    }

    /// The levers with a curve of this window that may still run.
    pub fn levers(&self) -> BTreeSet<u8> {
        self.written().iter().map(|w| w.lever).collect()
    }

    pub fn may_run(&self) -> bool {
        !self.written().is_empty()
    }

    /// The desk drops its curves with the connection. True when it is another one.
    pub fn follow(&mut self, connection: u64) -> bool {
        let other = self.connection != connection;
        if other {
            self.connection = connection;
            self.written().clear();
        }
        other
    }

    /// Sends beside the window, on a thread of its own: a stop never waits behind other work. The
    /// desk refuses a curve that arrives after a stop, because the stop changes its revision.
    fn post(
        &self,
        bridge: &Bridge,
        request: CurveRequest,
        ctx: Option<egui::Context>,
    ) -> JoinHandle<()> {
        let (send, busy, failed) = (
            Arc::clone(&self.send),
            Arc::clone(&self.busy),
            Arc::clone(&self.failed),
        );
        let bridge = bridge.clone();
        let writes = request.command != CurveCommand::Stop;
        let (written, count, lever) = (Arc::clone(&self.written), self.count, request.lever);
        failed.store(false, Ordering::SeqCst);
        if writes {
            busy.fetch_add(1, Ordering::SeqCst);
        }
        std::thread::spawn(move || {
            if let Err(e) = send(&bridge, &request) {
                tracing::warn!(cause = %e.full(), "The force curve was refused");
                failed.store(true, Ordering::SeqCst);
            } else if !writes {
                // Only now: a stop that failed can be sent again. A curve written since then stays.
                let mut written = written
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                written.retain(|w| w.lever != lever || w.number > count);
            }
            if writes {
                busy.fetch_sub(1, Ordering::SeqCst);
            }
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        })
    }

    /// Writes a curve that the owner confirmed.
    pub fn write(&mut self, bridge: &Bridge, request: CurveRequest, ctx: &egui::Context) {
        self.count += 1;
        let trial = matches!(request.command, CurveCommand::Trial(_));
        let sent = Written {
            lever: request.lever,
            number: self.count,
            until: trial.then(|| Instant::now() + TRIAL),
        };
        self.written().push(sent);
        self.post(bridge, request, Some(ctx.clone()));
    }

    pub fn stop(&self, bridge: &Bridge, lever: u8, ctx: &egui::Context) {
        self.post(bridge, CurveRequest::stop(lever), Some(ctx.clone()));
    }

    /// Stops a trial that may still run: the window is left alone.
    pub fn stop_trial(&self, bridge: &Bridge) {
        let trials: BTreeSet<_> = {
            let written = self.written();
            let trials = written.iter().filter(|w| w.until.is_some());
            trials.map(|w| w.lever).collect()
        };
        for lever in trials {
            self.post(bridge, CurveRequest::stop(lever), None);
        }
    }

    /// The window closes: stops everything it wrote, and waits until the desk heard it.
    pub fn quit(&self, bridge: &Bridge) {
        let stop = |lever| self.post(bridge, CurveRequest::stop(lever), None);
        let stops: Vec<_> = self.levers().into_iter().map(stop).collect();
        for stop in stops {
            // A thread that died has said so itself, and the window closes either way.
            drop(stop.join());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A connected desk with firmware 3.3, its drive lever at neutral.
    fn view() -> View {
        View {
            config: serde_json::from_str(
                r#"{"version":"3.3.0","revision":7,"layout":1,"levers":[
                {"source":6,"low":0,"high":16383,"brake":0,"feel":1}]}"#,
            )
            .ok(),
            live: serde_json::from_str(
                r#"{"revision":7,"lampSupply":true,"playing":false,
                "levers":[{"raw":1,"value":8192,"status":1,"temperature":35,"motor":3}]}"#,
            )
            .ok(),
            ..View::default()
        }
    }

    fn ready(change: impl FnOnce(&mut View)) -> bool {
        let mut v = view();
        change(&mut v);
        open(&v, Some(0), 1, true)
    }

    fn open(v: &View, lever: Option<usize>, base: u8, valid: bool) -> bool {
        state(v, lever, base, valid).gate == Gate::Open
    }

    fn config(v: &mut View) -> &mut crate::controller::Config {
        v.config.as_mut().unwrap()
    }

    fn live(v: &mut View) -> &mut crate::controller::Live {
        v.live.as_mut().unwrap()
    }

    #[test]
    fn every_condition_of_the_desk_holds_the_motor_back() {
        assert!(ready(|_| {}));
        assert!(!open(&view(), None, 1, true));
        assert!(!open(&view(), Some(0), 1, false), "invalid curve");
        assert!(!open(&view(), Some(0), 6, true), "another feel");
        assert!(!ready(|v| v.config = None));
        assert!(!ready(|v| v.live = None));
        assert!(!ready(|v| config(v).revision = None));
        assert!(!ready(|v| config(v).revision = Some(8)), "stale");
        assert!(!ready(|v| config(v).layout = 0));
        assert!(!ready(|v| config(v).version = "3.2.0".into()));
        assert!(!ready(|v| config(v).gamepad = Some(1)));
        assert!(!ready(|v| live(v).playing = Some(true)), "the game runs");
        assert!(!ready(|v| live(v).playing = None));
        assert!(!ready(|v| live(v).sweeping = Some(true)));
    }

    #[test]
    fn a_weak_supply_or_a_sick_drive_holds_the_motor_back() {
        assert!(!ready(|v| live(v).power_board = false));
        assert!(!ready(|v| live(v).lamp_supply = false));
        assert!(!ready(|v| live(v).weak_five = true));
        assert!(!ready(|v| live(v).lamp_short = true));
        assert!(!ready(|v| live(v).trial_mask = 2), "another trial");
        assert!(!ready(
            |v| live(v).levers[0].status = LeverStatus::NotCalibrated
        ));
        assert!(!ready(|v| live(v).levers[0].motor = Some(2)));
        assert!(!ready(|v| live(v).levers[0].fault = 1));
        assert!(!ready(|v| live(v).levers[0].temperature = Some(60.0)));
        assert!(!ready(|v| live(v).levers[0].temperature = None));
        assert!(
            !ready(|v| live(v).levers[0].value = Some(8000)),
            "not at rest"
        );
        // A brake and the cruise lever of S4 rest at their end.
        let mut v = view();
        config(&mut v).levers[0].brake = true;
        assert!(!open(&v, Some(0), 1, true));
        live(&mut v).levers[0].value = Some(0);
        assert!(open(&v, Some(0), 1, true));
    }
}
