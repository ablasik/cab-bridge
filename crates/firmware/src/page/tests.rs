use super::*;
use crate::feels::Feel;
use crate::health::{BusScan, Health, PressWatch, SystemHealth};
use crate::lever::{LeverConfig, LeverKind, Raw};
use crate::module::{ModuleSet, Place, Side};
use crate::motor::{MotorFault, MotorState, MotorView};
use crate::state::{LeverStatus, MotorViews};
use crate::texts::is_known;
use crate::time::Instant;
use crate::wifi::{Failure, WifiNetwork, WifiProblem, WifiState};
use alloc::string::ToString as _;
use alloc::vec;
use proc_macro2::{TokenStream, TokenTree};

const DRIVE: ModuleId = ModuleId::LEFT_FIRST;
const BRAKE: ModuleId = ModuleId::new(Side::Right, Place::First);

struct Desk {
    shown: Config,
    saved: Config,
    state: InputState,
    info: PageInfo,
}

impl Desk {
    /// Levers left and right, the left one with its range. A network with a nasty name had the wrong password.
    fn new() -> Self {
        let mut config = Config::new(Layout::Platform);
        config.assign_modules(ModuleSet::from(DRIVE) | ModuleSet::from(BRAKE));
        config.network.password = "secret-word".try_into().unwrap();
        config.network.key = "desk-key".try_into().unwrap();
        let mut state = InputState {
            modules: ModuleSet::from(DRIVE),
            buttons: Buttons::SHUNTING,
            ..InputState::default()
        };
        state.levers[0].status = LeverStatus::Ok;
        let name = "\"><script>&";
        let network = |name: &str, rssi, open| WifiNetwork {
            name: name.into(),
            rssi,
            open,
        };
        let wifi = WifiView {
            failed: Some(Failure {
                problem: WifiProblem::WrongPassword,
                name: name.into(),
            }),
            found: vec![network(name, -50, false), network("cafe", -60, true)],
            ..WifiView::default()
        };
        let mut desk = Self {
            shown: config.clone(),
            saved: config,
            state,
            info: PageInfo {
                board: "Pico 2 W",
                app: false,
                wifi: Some(wifi),
                revision: 7,
                tab: Tab::Levers,
                view: 0,
            },
        };
        desk.lever(|lever| {
            lever.low = Some(Raw(5100));
            lever.high = Some(Raw(9038));
            lever.center_drive();
        });
        desk
    }

    /// Changes the first lever, saved and in the form.
    fn lever(&mut self, change: impl Fn(&mut LeverConfig)) {
        for config in [&mut self.shown, &mut self.saved] {
            change(config.levers[0].as_mut().unwrap());
        }
    }

    fn page(&self) -> Page<'_> {
        Page {
            shown: &self.shown,
            saved: &self.saved,
            state: &self.state,
            info: &self.info,
        }
    }

    fn all(&self) -> String {
        self.page().all(Draft::None).into_string()
    }

    fn live(&self) -> String {
        self.page().live().into_string()
    }

    fn points(&self) -> String {
        self.page().stored_points(0).into_string()
    }
}

use crate::buttons::Buttons;

#[track_caller]
fn has(html: &str, parts: &[&str]) {
    for part in parts {
        assert!(html.contains(part), "no {part} in {html}");
    }
}

#[track_caller]
fn lacks(html: &str, parts: &[&str]) {
    for part in parts {
        assert!(!html.contains(part), "{part} in {html}");
    }
}

#[test]
fn nothing_from_outside_becomes_a_part_of_the_page() {
    let page = Desk::new().all();
    has(&page, &["value=\"&quot;&gt;&lt;script&gt;&amp;\""]);
    lacks(&page, &["<script>", "secret-word", "desk-key"]);
}

#[test]
fn the_page_has_the_levers_in_use_and_one_more() {
    let page = Desk::new().all();
    has(
        &page,
        &["id=\"revision\"", "value=\"7\"", "name=\"source2\""],
    );
    lacks(&page, &["name=\"source3\"", "GP26", "class=\"dirty\""]);
    // The motor of a lever, and the settings of the desk.
    let own = ["name=\"feel0\"", "S1 Impuls, jazda</option>"];
    has(&page, &own);
    has(
        &page,
        &["name=\"glow\"", "name=\"volume\"", "Głośność brzęczyka"],
    );
    // Nothing in the page itself may be swapped to another place.
    lacks(&page, &["hx-swap-oob"]);
}

#[test]
fn a_lever_shows_the_points_it_needs() {
    let mut desk = Desk::new();
    has(
        &desk.points(),
        &["\"point\":\"low\"", "Zero wyliczone z krańców"]
            .map(|t| t.replace('"', "&quot;"))
            .each_ref()
            .map(String::as_str),
    );
    lacks(&desk.points(), &["&quot;neutral&quot;"]);
    // A lever whose neutral is not in the middle is shown where it is, after both ends.
    desk.lever(|lever| lever.haptics.feel = Some(Feel::S5));
    let points = desk.points();
    let place = |name: &str| points.find(&format!("&quot;{name}&quot;}}")).unwrap();
    assert!(place("low") < place("high") && place("high") < place("neutral"));
    // The cruise lever has its OFF at the stop.
    desk.lever(|lever| {
        lever.haptics.feel = Some(Feel::S4);
        lever.neutral = None;
    });
    has(&desk.points(), &["OFF", "Maksimum"]);
    lacks(&desk.points(), &["data-neutral"]);
    desk.state.levers[0].raw = Raw(5100);
    desk.state.axes[0] = Some(Position::MIN);
    has(&desk.live(), &["<b>OFF</b>"]);
}

use crate::lever::Position;

#[test]
fn a_lever_tells_the_way_to_its_zero() {
    let mut desk = Desk::new();
    let neutral = desk.saved.levers[0].unwrap().neutral.unwrap();
    desk.state.levers[0].raw = neutral;
    has(&desk.live(), &["Dokładnie na zerze"]);
    desk.state.levers[0].raw = Raw(neutral.0 + 100);
    has(&desk.live(), &["Do zera 2,3° · w stronę hamowania"]);
    desk.lever(|lever| core::mem::swap(&mut lever.low, &mut lever.high));
    has(&desk.live(), &["w stronę jazdy"]);
}

#[test]
fn a_draft_is_saved_before_it_is_calibrated() {
    let mut desk = Desk::new();
    desk.shown.levers[0] = Some(LeverConfig::new(Source::Module(BRAKE), LeverKind::Drive));
    desk.shown.language = Language::English;
    let page = desk.page().all(Draft::ChangedElsewhere).into_string();
    // The typed password stays in the browser.
    has(
        &page,
        &[
            "class=\"dirty\"",
            "hx-preserve",
            "Save the change first",
            "lang=\"en\"",
        ],
    );
    lacks(&desk.points(), &["hx-post"]);
    desk.shown = desk.saved.clone();
    desk.shown.levers[0].as_mut().unwrap().kind = LeverKind::Brake;
    lacks(&desk.points(), &["hx-post"]);
}

#[test]
fn the_networks_hide_behind_a_connection() {
    let mut desk = Desk::new();
    has(
        &desk.all(),
        &["Złe hasło do sieci", "<details name=\"network\" open>"],
    );
    let view = desk.info.wifi.as_mut().unwrap();
    view.failed = None;
    view.name = "cafe".into();
    view.state = WifiState::Connected {
        address: "192.168.1.23".into(),
        rssi: -60,
    };
    let wifi = |list| desk.page().wifi(list, false).into_string();
    // The password of the desk is only needed with a home network.
    has(&wifi(List::WhenNeeded), &["192.168.1.23", "desk-key"]);
    lacks(&wifi(List::WhenNeeded), &["<details"]);
    has(&wifi(List::Always), &["<details"]);
}

#[test]
fn what_moves_is_sent_again() {
    let mut desk = Desk::new();
    has(
        &desk.live(),
        &["id=\"value0\" hx-swap-oob", "<span class=\"on\">63"],
    );
    let view = MotorView {
        state: MotorState::Resting,
        fault: MotorFault::SensorBroken,
        ..MotorView::default()
    };
    has(&desk.all(), &["Silnik jest wyłączony"]);
    desk.state.motors = MotorViews::new(|_| view);
    has(
        &desk.live(),
        &[
            "id=\"motor0\" hx-swap-oob",
            "czujnika temperatury",
            "MOTOR TEMP",
        ],
    );
}

/// As numbers, whatever was sent.
#[test]
fn a_change_answers_with_the_numbers_of_the_sliders() {
    let field = |name: &str| match name {
        "zone0" => Some("1.5"),
        "emergency0" => Some("2"),
        "volume" => Some("30"),
        "brightness" => Some("<b>"),
        _ => None,
    };
    let answer = Page::changed(field).into_string();
    has(
        &answer,
        &["id=\"dirty\" hx-swap-oob=\"outerMorph\" class=\"dirty\""],
    );
    has(
        &answer,
        &[
            "id=\"out-zone0\"",
            ">1.5</output>",
            ">2.0</output>",
            ">30</output>",
        ],
    );
    lacks(&answer, &["out-zone1", "<b>"]);
    has(
        &Desk::new().all(),
        &["id=\"out-zone0\"", "id=\"out-volume\""],
    );
    let password = |needed, kind| password_field(needed, kind).into_string();
    has(&password(true, "text"), &["type=\"text\"", "required"]);
    lacks(&password(false, "password"), &["required"]);
}

#[test]
fn faults_come_first_in_the_diagnosis() {
    let mut desk = Desk::new();
    desk.shown.language = Language::English;
    let mut bus = BusScan::default();
    for chip in [0x20, 0x28, 0x38, 0x44, 0x45] {
        bus.set(chip);
    }
    let mut buttons = PressWatch::default();
    for ms in 0..21_000 {
        buttons.update(Buttons::DOORS_LEFT, Instant::from_ticks(ms * 1000));
    }
    let health = Health {
        bus: Some(bus),
        buttons,
        lamp: Some(Buttons::HORN_1),
        ..Health::default()
    };
    let system = SystemHealth::default();
    let english = desk.page().diagnosis(&health, &system).into_string();
    has(&english, &["Repair first", "aria-pressed=\"true\""]);
    assert!(english.find("SW6, GPA2") < english.find("U8, 0x38"));
    desk.shown.language = Language::Polish;
    let polish = desk.page().diagnosis(&health, &system).into_string();
    lacks(
        &polish,
        &[
            "Works", "Answers", "faults", "noise", "travel", "Lamp<", "module",
        ],
    );
}

/// The files with sentences for the driver.
const SOURCES: [&str; 9] = [
    include_str!("../config.rs"),
    include_str!("../diagnosis.rs"),
    include_str!("../motor_text.rs"),
    include_str!("../page.rs"),
    include_str!("../web.rs"),
    include_str!("../web/api.rs"),
    include_str!("checks.rs"),
    include_str!("lever.rs"),
    include_str!("wireless.rs"),
];

/// Every text in quotes, without comments and attributes.
fn quoted(code: TokenStream, found: &mut Vec<String>) {
    let mut after_hash = false;
    for token in code {
        let text = token.to_string();
        match token {
            TokenTree::Group(group) if !after_hash => quoted(group.stream(), found),
            TokenTree::Literal(_) if text.starts_with('"') => {
                found.push(text.trim_matches('"').into());
            }
            TokenTree::Group(_)
            | TokenTree::Ident(_)
            | TokenTree::Punct(_)
            | TokenTree::Literal(_) => {}
        }
        after_hash = text == "#" || after_hash && text == "!";
    }
}

fn texts() -> Vec<String> {
    let mut found = Vec::new();
    for source in SOURCES {
        quoted(source.parse().unwrap(), &mut found);
    }
    found
}

#[test]
fn every_sentence_has_a_translation() {
    /// Names, and what programs say to each other.
    const SAME: [&str; 27] = [
        "Polski",
        "English",
        "OK",
        "OFF",
        "Wi-Fi",
        "Cache-Control",
        "HX-",
        "X-DragonBridge",
        "DragonBridge",
        "CabBridge",
        "Use the configurator page",
        "SW",
        "GP",
        "U1, ",
        "U2, ",
        "U3, ",
        "U8, ",
        "RS-485",
        "SDA",
        "SCL",
        "ETCS",
        "Host",
        "Authorization",
        "Not found",
        "Origin",
        "Content-",
        "Basic",
    ];
    let texts = texts();
    let sentences = texts.iter().filter(|text| {
        let mut letters = text.chars();
        letters.next().is_some_and(|c| c.is_ascii_uppercase())
            && letters
                .next()
                .is_some_and(|c| c.is_ascii_lowercase() || c == ' ' || c.is_ascii_uppercase())
            && !text.contains(['<', '>', '=', '\\', '{'])
            && !SAME.iter().any(|same| text.starts_with(same))
    });
    let missing: Vec<_> = sentences.filter(|text| !is_known(text)).collect();
    assert_eq!(missing, [] as [&String; 0]);
}

/// The page works through htmx alone, without scripts of its own.
#[test]
fn the_page_has_no_own_script() {
    let texts = texts();
    let scripts = texts
        .iter()
        .map(|text| text.matches("<script").count() - text.matches("<script src=").count());
    assert_eq!(scripts.sum::<usize>(), 0);
    for source in SOURCES {
        for wrong in [
            "hx-on",
            "javascript:",
            "js:",
            " onclick",
            " onchange",
            " oninput",
            " onload",
            " onsubmit",
        ] {
            assert!(!source.contains(wrong), "{wrong}");
        }
    }
}

/// Behind "Dźwignia 1: " on the screen, and in the menu.
#[test]
fn the_texts_of_motors_and_feels_fit_on_the_screen() {
    for text in MotorFault::ALL.map(MotorFault::text) {
        assert!(text.polish.chars().count() <= 25 && text.english.chars().count() <= 25);
    }
    for feel in Feel::ALL.map(Feel::table) {
        assert!(feel.polish.chars().count() <= 22 && feel.english.chars().count() <= 22);
    }
}
