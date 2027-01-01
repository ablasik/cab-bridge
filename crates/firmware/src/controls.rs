//! Levers, buttons, knobs, lamps and motors, a thousand times a second. Runs on core 1.

use crate::buttons::{self, Buttons};
use crate::charger::Supply;
use crate::chips::{self, ButtonModule, ButtonPanel, LampChips};
use crate::config::{Config, LEVERS, Layout, PANEL_LEVERS};
use crate::contacts::Debounce;
use crate::field::Field;
use crate::haptic::Temperature;
use crate::hardware::{self, GamepadPort, Hardware, LampPower, desk, panel};
use crate::health::{BusScan, Health, KnobContacts};
use crate::knobs::{LightKnob, MenuKnob};
use crate::lever::LeverConfig;
use crate::lever_input::LeverInput;
use crate::module::{ModuleId, ModuleSet, Side};
use crate::motor::{ActiveCurve, MotorFault, MotorOrders, MotorState, Outputs};
use crate::motors::MotorWires;
use crate::protocol;
use crate::shared::{Exchange, LampTest, Wishes};
use crate::state::{
    AXES, Axes, BoardState, CurveUse, Gamepad, GamepadReport, InputState, LeverState, LeverStatus,
    MotorViews,
};
use crate::time::{Duration, Instant, Rhythm, millis, since};
use crate::tmc;

/// One address in every round, so the controls do not wait for the whole scan.
#[derive(Debug, Clone, Copy, Default)]
struct Scanner {
    running: Option<Scan>,
}

#[derive(Debug, Clone, Copy)]
struct Scan {
    /// The next address.
    address: u8,
    /// What answered so far.
    found: BusScan,
}

/// What only the modular desk has.
#[derive(Debug, Clone, Copy, Default)]
struct DeskParts {
    panel: ButtonPanel,
    lamps: LampChips,
    supply: Supply,
    pushes: Debounce,
    menu: MenuKnob,
    light: LightKnob,
    lost: ModuleSet,
    shown: Buttons,
}

/// Contacts of the pushes for the debouncer, which works on button bits.
const MENU_PUSH: Buttons = Buttons::from_bits_retain(1);
const LIGHT_PUSH: Buttons = Buttons::from_bits_retain(2);

pub struct Controls<H, W> {
    field: Field<H, W>,
    on_main_board: bool,
    with_gamepad: bool,
    /// The button panel.
    module: ButtonModule,
    desk: Option<DeskParts>,
    levers: [LeverInput; LEVERS],
    curves: [Option<ActiveCurve>; LEVERS],
    buttons: Debounce,
    scanner: Scanner,
    health: Health,
    tick: Rhythm,
    last: Option<Instant>,
    reports: Rhythm,
    reported: Buttons,
    gamepad: GamepadReport,
}

/// Lamps lit now, and the module with the direction buttons.
#[derive(Debug, Clone, Copy)]
struct Lighting {
    lit: Buttons,
    glow: bool,
    direction: Option<ModuleId>,
}

/// Frames that keep the motor chips awake while the flash is written.
pub type Vigil = [heapless::Vec<tmc::Frame, 2>; 2];

impl<H: Hardware, W: MotorWires> Controls<H, W> {
    /// `on_main_board` is what `chips::find_desk` said.
    pub fn new(mut hardware: H, wires: W, config: &Config, on_main_board: bool) -> Self {
        let desk = config.layout == Layout::Platform;
        if desk {
            chips::prepare_supply(&mut hardware);
        }
        Self {
            field: Field::new(hardware, wires, desk),
            on_main_board,
            with_gamepad: config.gamepad,
            module: ButtonModule::default(),
            desk: desk.then(DeskParts::default),
            levers: [LeverInput::default(); LEVERS],
            curves: [None; LEVERS],
            buttons: Debounce::default(),
            scanner: Scanner::default(),
            health: Health::default(),
            tick: Rhythm::new(millis(1)),
            last: None,
            reports: Rhythm::new(millis(8)),
            reported: Buttons::empty(),
            gamepad: GamepadReport::default(),
        }
    }

    pub const fn wires(&mut self) -> &mut W {
        self.field.motors.wires()
    }

    pub const fn hardware(&mut self) -> &mut H {
        &mut self.field.hardware
    }

    /// Before the flash is written: nothing may be read from it then, so core 1 sends these from RAM.
    pub fn stand_still(&self) -> Vigil {
        [Side::Left, Side::Right].map(|side| self.field.motors.stand_still(side).collect())
    }

    /// The flash can be read again.
    pub fn go_on(&mut self) {
        let now = self.field.hardware.now();
        self.field.motors.go_on(now);
    }

    /// As often as possible.
    pub fn poll(&mut self, exchange: &impl Exchange) {
        self.field.meanwhile();
        let now = self.field.hardware.now();
        if !self.tick.due(now) {
            return;
        }
        let passed = self.last.map_or(millis(1), |last| since(now, last));
        self.last = Some(now);
        self.round(exchange, now, passed.clamp(millis(1), LeverInput::STEP));
        let done = self.field.hardware.now();
        self.health.rounds.add(since(done, now), done);
    }

    fn round(&mut self, exchange: &impl Exchange, now: Instant, passed: Duration) {
        let wishes = exchange.with(|shared| {
            shared.copy_curves(&mut self.curves);
            shared.wishes(now)
        });
        let powered = self.desk_round(exchange, &wishes, now, passed);
        for (input, lever) in self.levers.iter_mut().zip(&wishes.levers) {
            input.update(&mut self.field, lever.as_ref(), powered, now);
        }
        let contacts = self.contacts(wishes.direction, now);
        let mut pressed = self.buttons.update(contacts, passed);
        self.health.buttons.update(pressed, now);
        self.scan(wishes.scan);
        if self.desk.is_some() {
            let emergency = self.levers.iter().any(LeverInput::emergency);
            pressed.set(
                Buttons::EMERGENCY,
                emergency || pressed.contains(Buttons::EMERGENCY),
            );
        }
        // A button goes out at once, everything else at 125 Hz.
        if self.reports.due(now) || pressed != self.reported {
            self.reported = pressed;
            self.report(exchange, &wishes, pressed);
        }
    }

    /// Lamps, supply, motors and knobs. Returns whether the motors have power.
    fn desk_round(
        &mut self,
        exchange: &impl Exchange,
        wishes: &Wishes,
        now: Instant,
        passed: Duration,
    ) -> bool {
        let Some(mut parts) = self.desk else {
            return false;
        };
        self.health.lamp = match wishes.test {
            Some(LampTest::One(button)) => Some(button),
            Some(LampTest::First(_)) | None => None,
        };
        let wanted = match wishes.test {
            Some(LampTest::One(button)) => button,
            Some(LampTest::First(count)) => {
                let found = self.field.motors.found();
                let count = count.min(buttons::MAX_LAMPS);
                buttons::test_lamps(count, found, wishes.direction)
            }
            None => wishes.lit,
        };
        let on = parts.supply.on();
        let lighting = Lighting {
            lit: if on {
                buttons::limit_lamps(wanted)
            } else {
                Buttons::empty()
            },
            glow: on && wishes.lamps.glow,
            direction: wishes.direction,
        };
        parts.shown = lighting.lit;
        let outputs = buttons::panel_lamps(lighting.lit).to_le_bytes();
        for (chip, lit) in parts.lamps.0.iter_mut().zip(outputs) {
            chip.update(&mut self.field, lit, lighting.glow, now);
        }
        parts.panel.update(&mut self.field, now);

        // While they are off or dim the switch of the lamps says nothing about a short.
        let bright = if on && !wishes.lamps.dim {
            lighting.lit.bits().count_ones() as usize
        } else {
            0
        };
        parts.supply.update(&mut self.field, bright, now);
        let powered = parts.supply.on();
        self.field.hardware.lamp_power(match powered {
            false => LampPower::Off,
            true if wishes.lamps.dim => LampPower::Dim,
            true => LampPower::Full,
        });
        let after = self.field.hardware.now();
        self.field.motors.power(powered, after);
        self.health.port = *parts.supply.registers();
        parts.lost = self.order_modules(exchange, wishes, &parts.supply, lighting);
        self.field.meanwhile();
        self.knobs(exchange, wishes, &mut parts, passed);
        self.desk = Some(parts);
        powered
    }

    fn knobs(
        &mut self,
        exchange: &impl Exchange,
        wishes: &Wishes,
        parts: &mut DeskParts,
        passed: Duration,
    ) {
        let hardware = &self.field.hardware;
        let closed = |pin| !hardware.high(pin);
        let mut pushes = Buttons::empty();
        pushes.set(MENU_PUSH, closed(desk::MENU_PUSH));
        pushes.set(LIGHT_PUSH, closed(desk::LIGHT_PUSH));
        let mut contacts = KnobContacts::empty();
        for (contact, pin) in [
            (KnobContacts::MENU_A, desk::MENU_A),
            (KnobContacts::MENU_B, desk::MENU_B),
            (KnobContacts::MENU_PUSH, desk::MENU_PUSH),
            (KnobContacts::LIGHT_A, desk::LIGHT_A),
            (KnobContacts::LIGHT_B, desk::LIGHT_B),
            (KnobContacts::LIGHT_PUSH, desk::LIGHT_PUSH),
        ] {
            contacts.set(contact, closed(pin));
        }
        let now = hardware.now();
        self.health.knobs.update(contacts, now);

        let pushed = parts.pushes.update(pushes, passed);
        let clicks = self.field.take_clicks();
        let settings = wishes.knob_positions;
        let light = pushed.contains(LIGHT_PUSH);
        parts.light.update(clicks.light, light, settings);
        let menu = pushed.contains(MENU_PUSH);
        let actions = parts.menu.update(clicks.menu, menu, now);
        for action in actions.into_iter().flatten() {
            exchange.with(|shared| shared.add_knob(action, now));
        }
    }

    /// What every lever module should do now. Returns those in use that do not answer.
    fn order_modules(
        &mut self,
        exchange: &impl Exchange,
        wishes: &Wishes,
        supply: &Supply,
        lighting: Lighting,
    ) -> ModuleSet {
        let direction = lighting.direction;
        let module_of = |lever: &Option<LeverConfig>| lever.and_then(|lever| lever.source.module());
        let count = wishes.levers.iter().filter_map(module_of).count();
        let budget = supply.budget(count);
        let mut allowed = supply.motors();
        let mut used: ModuleSet = direction.map(ModuleSet::from).into_iter().collect();
        for id in ModuleId::ALL {
            let lamps = buttons::module_lamps(lighting.lit, id, direction);
            let mut orders = MotorOrders {
                outputs: Outputs::new(lamps, lighting.glow),
                ..MotorOrders::default()
            };
            let mut levers = wishes.levers.iter().enumerate();
            let user = levers.find(|(_, lever)| module_of(lever) == Some(id));
            if let Some((number, Some(lever))) = user {
                used.insert(id.into());
                orders.wanted = true;
                orders.power = !supply.on() || allowed > 0;
                allowed = allowed.saturating_sub(1);
                orders.budget = budget;
                orders.haptics = lever.haptics;
                orders.ends = lever.range();
                let ready = orders.power && supply.sound();
                orders.curve = self.curve(exchange, number, lever, ready);
            }
            *self.field.motors.module_mut(id).orders_mut() = orders;
        }
        let motors = &self.field.motors;
        if !supply.on() || !motors.searched() {
            return ModuleSet::empty();
        }
        let silent = |id: &ModuleId| !motors.module(*id).present();
        used.modules().filter(silent).map(ModuleSet::from).collect()
    }

    /// The curve of the haptics editor, as long as this lever may use it.
    fn curve(
        &mut self,
        exchange: &impl Exchange,
        number: usize,
        lever: &LeverConfig,
        ready: bool,
    ) -> Option<ActiveCurve> {
        let slot = self.curves.get_mut(number)?;
        let curve = (*slot)?;
        let id = lever.source.module()?;
        let view = self.field.motors.module(id).view();
        let cool = |now: Temperature| now < Temperature::FADE;
        let runs = view.fault == MotorFault::None
            && view.state == MotorState::Running
            && view.temperature.is_some_and(cool);
        let same = lever.haptics.feel == Some(curve.curve.settings().base) && lever.calibrated();
        let status = self.levers.get(number).map(LeverInput::status);
        if ready && runs && same && status == Some(LeverStatus::Ok) {
            return Some(curve);
        }
        *slot = None;
        exchange.with(|shared| shared.end_curve(curve.id));
        None
    }

    fn contacts(&mut self, direction: Option<ModuleId>, now: Instant) -> Buttons {
        if let Some(parts) = &self.desk {
            let motors = &self.field.motors;
            let modules = ModuleId::ALL.into_iter().map(|id| {
                let contacts = motors.module(id).pressed();
                buttons::module_buttons(contacts, id, direction)
            });
            return buttons::panel_buttons(parts.panel.pressed()) | modules.collect();
        }
        let hardware = &self.field.hardware;
        let pins = panel::BUTTONS.iter().enumerate();
        let pressed = pins.filter(|(_, pin)| !hardware.high(**pin));
        let direct: Buttons = pressed
            .map(|(i, _)| Buttons::from_bits_retain(1 << i))
            .collect();
        direct | buttons::expander_buttons(self.module.read(&mut self.field, now))
    }

    fn scan(&mut self, wanted: bool) {
        let Scan { address, mut found } = match self.scanner.running {
            Some(running) => running,
            None if wanted => Scan {
                address: BusScan::FIRST,
                found: BusScan::default(),
            },
            None => return,
        };
        // Between two transfers both lines are high. A line that a chip or a solder bridge holds low looks like an answer.
        let sda = self.field.hardware.high(hardware::SDA);
        let scl = self.field.hardware.high(hardware::SCL);
        if !sda {
            found.hold_sda();
        }
        if !scl {
            found.hold_scl();
        }
        if sda && scl && self.field.probe(address) {
            found.set(address);
        }
        if address < BusScan::LAST {
            self.scanner.running = Some(Scan {
                address: address + 1,
                found,
            });
        } else {
            self.scanner.running = None;
            self.health.bus = Some(found);
        }
    }

    fn report(&mut self, exchange: &impl Exchange, wishes: &Wishes, pressed: Buttons) {
        let state = self.state(wishes, pressed);
        self.health.levers = self.levers.map(|lever| lever.watch());
        self.field.hardware.send_frame(&state.frame);
        if self.with_gamepad {
            let port = self.field.hardware.gamepad();
            if port == GamepadPort::Away {
                self.gamepad.forget();
            }
            let report = Gamepad {
                axes: self.gamepad.hold(state.axes, &wishes.levers),
                buttons: pressed,
            };
            if self.gamepad.due(report, port == GamepadPort::Ready) {
                self.field.hardware.send_gamepad(&report);
            }
        }
        exchange.with(|shared| shared.publish(state, self.health));
    }

    fn state(&self, wishes: &Wishes, pressed: Buttons) -> InputState {
        let mut axes: Axes = [None; AXES];
        let mut levers = [LeverState::default(); LEVERS];
        let inputs = self.levers.iter().zip(&wishes.levers).zip(&self.curves);
        let slots = axes.iter_mut().zip(&mut levers);
        for ((axis, state), ((input, lever), curve)) in slots.zip(inputs) {
            let curve = curve.map(|curve| {
                if curve.curve.settings().trial {
                    CurveUse::Trial
                } else {
                    CurveUse::Session
                }
            });
            *axis = input.position(lever.as_ref());
            *state = input.state(lever.as_ref(), curve);
        }
        let motors = &self.field.motors;
        let mut state = InputState {
            axes,
            levers,
            buttons: pressed,
            modules: motors.found(),
            searched: motors.searched(),
            motors: MotorViews::new(|id| *motors.module(id).view()),
            board: BoardState {
                desk: self.on_main_board,
                ..BoardState::default()
            },
            ..InputState::default()
        };
        let sent = if let Some(parts) = &self.desk {
            add_desk(&mut state, parts, wishes.knob_positions);
            AXES
        } else {
            state.board.expander = self.module.online();
            PANEL_LEVERS
        };
        let axes = state.axes.get(..sent).unwrap_or_default();
        state.frame = protocol::frame(axes, pressed).unwrap_or_default();
        state
    }
}

fn add_desk(state: &mut InputState, parts: &DeskParts, knob_positions: u8) {
    let [.., knob] = &mut state.axes;
    *knob = parts.light.position(knob_positions);
    state.lights = parts.light.setting();
    state.menu_knob = parts.menu.state();
    state.light_knob = parts.light.state();
    state.board.expander = parts.panel.online();
    state.board.power = parts.supply.registers().is_set_up();
    state.supply = parts.supply.state();
    state.lost = parts.lost;
    state.lamps = parts.shown;
    state.data_socket_empty = parts.supply.socket_empty();
}
