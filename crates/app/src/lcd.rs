//! The picture on the screen of the desk, 480 by 320 as the panel has it. The code of the firmware draws it.

use cab_bridge_brand::DARK;
use cab_bridge_ui::rgb;
use egui::Color32;

use cab_bridge::models::{ControlType, ScreenControl};
use cab_bridge_firmware::config::{self, Theme};
use cab_bridge_firmware::drawing;
use cab_bridge_firmware::lever::Role;
use cab_bridge_firmware::screen::{
    Functions, Home, HomeLever, HomeState, Question, Travel, waiting,
};
use cab_bridge_firmware::state;
use cab_bridge_firmware::telemetry::{Control, Waiting};
use cab_bridge_firmware::text::glyphs;
use cab_bridge_simulator::alive::Pixels;

use crate::controller::{Lever, LeverStatus, Source, VehicleMode, VehiclePage, VehicleRow};
use crate::i18n::{Language, tr};
use crate::live::View;
use crate::twin;

pub const SIZE: [usize; 2] = [480, 320];

/// Everything the picture shows. Equal contents give equal pictures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lcd {
    pub language: Language,
    /// For a screen reader.
    pub title: String,
    pub face: Face,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Face {
    Home(Box<Resting>),
    Vehicle(Vehicle),
    /// What the firmware in this window drew.
    Screen(Pixels),
}

impl Lcd {
    pub fn vehicle(page: Vehicle) -> Self {
        Self::new(tr("Vehicle functions"), Face::Vehicle(page))
    }

    /// The first page, where the desk is while nobody uses its knob.
    pub fn home(v: &View) -> Self {
        Self::new(tr("Home page"), Face::Home(Box::new(Resting::of(v))))
    }

    pub fn screen(pixels: Pixels) -> Self {
        Self::new(tr("Screen"), Face::Screen(pixels))
    }

    fn new(title: &str, face: Face) -> Self {
        Self {
            language: crate::i18n::language(),
            title: title.into(),
            face,
        }
    }

    pub fn paint(&self) -> egui::ColorImage {
        match &self.face {
            Face::Home(page) => painted(page.home.picture(&page.vehicle)),
            Face::Vehicle(page) => page.paint(self.language),
            Face::Screen(pixels) => image(pixels),
        }
    }
}

/// The page of vehicle functions, drawn by the firmware itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vehicle {
    pub controls: Vec<Control>,
    /// The chosen one, while the knob is in the list.
    pub chosen: Option<usize>,
    pub question: Option<Question>,
    pub theme: Theme,
}

impl Vehicle {
    /// What the desk says about its page. It leaves out what the profile knows: which functions there are around the
    /// ones it names, and which of them ask first.
    pub fn live(page: &VehiclePage, profile: &[ScreenControl], theme: Theme) -> Self {
        let chosen = usize::try_from(page.selected).ok();
        let mut controls: Vec<_> = profile.iter().filter(|c| !c.hidden).map(control).collect();
        let place = |name: &str| {
            let name = glyphs::<16>(name);
            controls.iter().position(|c| c.label == name)
        };
        let places: Option<Vec<_>> = page.rows.iter().map(|row| place(&row.name)).collect();
        let chosen = if let Some(places) = places {
            for (at, row) in places.iter().zip(&page.rows) {
                if let Some(control) = controls.get_mut(*at) {
                    control.value = glyphs(&row.value);
                }
            }
            chosen.and_then(|row| places.get(row).copied())
        } else {
            // Another profile than the one on the desk.
            let named = |row: &VehicleRow| Control {
                label: glyphs(&row.name),
                value: glyphs(&row.value),
                ..Control::default()
            };
            controls = page.rows.iter().map(named).collect();
            chosen
        };
        Self {
            controls,
            chosen,
            question: match page.mode {
                VehicleMode::List => None,
                VehicleMode::Choose => Some(Question::Value),
                VehicleMode::Confirm => Some(Question::Command),
            },
            theme,
        }
    }

    fn paint(&self, language: Language) -> egui::ColorImage {
        let functions = Functions {
            language: of_desk(language),
            theme: self.theme,
            controls: &self.controls,
            at: self.chosen.unwrap_or(0),
            in_menu: self.chosen.is_some(),
            question: self.question,
        };
        painted(functions.picture())
    }
}

/// The first page, drawn by the firmware itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resting {
    home: Home,
    vehicle: String,
}

impl Resting {
    /// What the desk shows there follows from what it told the app. Only a fault of a motor or of the supply is not named:
    /// the app has a place of its own for them.
    fn of(v: &View) -> Self {
        let language = of_desk(crate::i18n::language());
        let config = v.config.as_ref().map(|config| &config.levers[..]);
        // A desk that nobody asked yet has the usual two.
        let roles = config.map_or_else(
            || vec![Some(Role::Drive), Some(Role::Brake)],
            |levers| levers.iter().map(role).collect(),
        );
        let status = |number: usize| {
            let read = twin::live(v).and_then(|live| live.levers.get(number));
            read.map_or(LeverStatus::Ready, |lever| lever.status)
        };
        let used = || {
            let all = roles.iter().enumerate();
            all.filter_map(|(number, role)| role.map(|role| (number, role)))
        };
        let lever = |(number, role)| {
            let part = twin::position(v, number).filter(|_| twin::connected(v));
            let travel = part.map(|part| Travel {
                at: crate::number::whole(f64::from(part) * 1000.0),
                centered: role == Role::Drive,
            });
            HomeLever {
                name: config::lever_name(&roles, number, language),
                value: travel.map_or_else(
                    || "--".to_owned(),
                    |Travel { at, centered }| match role {
                        Role::Cruise if at == 0 => "OFF".to_owned(),
                        _ if centered => format!("{}%", at / 5 - 100),
                        Role::Drive | Role::Brake | Role::Cruise => format!("{}%", at / 10),
                    },
                ),
                travel,
                broken: matches!(
                    status(number),
                    LeverStatus::NoSensor | LeverStatus::NoMagnet
                ),
            }
        };
        let levers: Vec<_> = used().map(lever).collect();
        let game = v.game && twin::connected(v);
        let state = levers.iter().find(|lever| lever.broken).map_or_else(
            || {
                let all = used().map(|(number, _)| match status(number) {
                    LeverStatus::NotCalibrated => state::LeverStatus::NotCalibrated,
                    LeverStatus::Ready => state::LeverStatus::Ok,
                    LeverStatus::Off
                    | LeverStatus::NoSensor
                    | LeverStatus::NoMagnet
                    | LeverStatus::Searching
                    | LeverStatus::NoPower
                    | LeverStatus::Unknown(_) => state::LeverStatus::Searching,
                });
                HomeState::without_faults(all, game)
            },
            |lever| HomeState::Fault {
                text: format!(
                    "{}: {}",
                    lever.name,
                    language.say("dźwignia nie działa!", "lever does not work!")
                ),
                help: "",
            },
        );
        let vehicle = v.profile.as_ref().filter(|_| twin::connected(v));
        Self {
            home: Home {
                language,
                theme: twin::theme(v),
                state,
                levers,
                waiting: waits_for(v, language),
                link: match () {
                    () if !twin::connected(v) => None,
                    () if v.wireless() => Some("Wi-Fi"),
                    () => Some("USB"),
                },
                game,
            },
            vehicle: vehicle.map_or("CabBridge", |p| p.title()).to_owned(),
        }
    }
}

/// What the app tells the desk about the game.
fn waits_for(v: &View, language: config::Language) -> Waiting {
    let texts = v.chosen_game.texts(crate::i18n::language().id());
    let told = texts.map(|texts| Waiting::new(&texts.waiting, &texts.help));
    waiting(language, twin::connected(v), told.as_ref())
}

fn role(lever: &Lever) -> Option<Role> {
    match lever.source {
        Source::Off => None,
        _ if lever.cruise_from_stop() => Some(Role::Cruise),
        _ if lever.brake => Some(Role::Brake),
        Source::Pot | Source::Angle | Source::Module(_) | Source::Unknown => Some(Role::Drive),
    }
}

const fn of_desk(language: Language) -> config::Language {
    match language {
        Language::Polish => config::Language::Polish,
        Language::English => config::Language::English,
    }
}

fn painted(canvas: Option<drawing::Canvas>) -> egui::ColorImage {
    canvas.map_or_else(
        || egui::ColorImage::filled(SIZE, Color32::BLACK),
        |canvas| image(canvas.pixels()),
    )
}

/// The pixels of the panel for this computer.
fn image(pixels: &[u16]) -> egui::ColorImage {
    let pixels = pixels.iter().map(|pixel| {
        let [r, g, b] = drawing::channels(*pixel);
        Color32::from_rgb(r, g, b)
    });
    egui::ColorImage::new(SIZE, pixels.collect())
}

/// A function of the profile as the desk hears of it. "?" is a value that nobody has set yet.
pub fn control(from: &ScreenControl) -> Control {
    let momentary = from.control_type == ControlType::Momentary;
    Control {
        label: glyphs(&from.label),
        value: glyphs(if momentary { "" } else { "?" }),
        choice: from.control_type == ControlType::Choice,
        confirm: from.confirm,
    }
}

/// The picture inside a page, painted again only when it changes.
#[derive(Default)]
pub struct Monitor(Option<Painted>);

struct Painted {
    lcd: Lcd,
    texture: egui::TextureHandle,
}

impl Monitor {
    /// The screen in its case, centred in the place. `margin` is the height that the heads and bars there cover.
    pub fn glass(&mut self, ui: &mut egui::Ui, lcd: Lcd, margin: f32) {
        let stage = ui.max_rect();
        let width = (stage.width() * 0.85)
            .min((stage.height() - margin) * 1.4)
            .min(992.0);
        let size = egui::vec2(width, (width - 32.0) / 1.5 + 32.0);
        let case = egui::Rect::from_center_size(stage.center(), size);
        ui.painter().rect_filled(case, 16.0, rgb(DARK.page));
        ui.scope_builder(egui::UiBuilder::new().max_rect(case.shrink(16.0)), |ui| {
            self.show(ui, lcd, width - 32.0);
        });
    }

    /// As wide as `width`, three to two.
    pub fn show(&mut self, ui: &mut egui::Ui, lcd: Lcd, width: f32) -> egui::Response {
        let same = self.0.take().filter(|shown| shown.lcd == lcd);
        let Painted { lcd, texture } = self.0.insert(same.unwrap_or_else(|| {
            let linear = egui::TextureOptions::LINEAR;
            let texture = ui.ctx().load_texture("lcd", lcd.paint(), linear);
            Painted { lcd, texture }
        }));
        let size = egui::vec2(width, width / 1.5);
        let picture = egui::Image::new((texture.id(), size))
            .corner_radius(cab_bridge_ui::FRAME)
            .sense(egui::Sense::hover());
        let response = ui.add(picture);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &lcd.title));
        response
    }
}

#[cfg(test)]
mod tests {
    use cab_bridge::models::ControllerProfile;

    use super::*;

    fn profile() -> ControllerProfile {
        serde_json::from_str(include_str!("../../../profiles/impuls2-desk.json")).unwrap()
    }

    /// Every face with text and lamps, also for a look at it: `PICTURES=folder`.
    #[test]
    fn every_face_is_painted() {
        let list = |theme| Vehicle {
            controls: profile().screen_controls.iter().map(control).collect(),
            chosen: Some(2),
            question: None,
            theme,
        };
        let asked = |question| Vehicle {
            question: Some(question),
            ..list(Theme::Dark)
        };
        let faces = [
            ("list", Lcd::vehicle(list(Theme::Dark))),
            ("light", Lcd::vehicle(list(Theme::Light))),
            ("value", Lcd::vehicle(asked(Question::Value))),
            ("command", Lcd::vehicle(asked(Question::Command))),
            ("empty", Lcd::vehicle(Vehicle::default())),
            ("home", Lcd::home(&View::default())),
        ];
        for (name, lcd) in faces {
            let picture = lcd.paint();
            let bright = picture.pixels().iter().filter(|p| p.g() > 0x80).count();
            assert!(bright > 200, "no text on {name}");
            if let Some(folder) = std::env::var_os("PICTURES") {
                let bytes = picture
                    .pixels()
                    .iter()
                    .flat_map(egui::Color32::to_array)
                    .collect();
                let file = std::path::Path::new(&folder).join(format!("lcd-{name}.png"));
                image::RgbaImage::from_raw(480, 320, bytes)
                    .unwrap()
                    .save(file)
                    .unwrap();
            }
        }
    }

    /// The desk names only some functions around the chosen one, the profile knows all of them.
    #[test]
    fn the_copy_has_the_whole_list() {
        let controls = profile().screen_controls;
        let page = VehiclePage {
            selected: 1,
            mode: VehicleMode::Confirm,
            rows: controls[3..6]
                .iter()
                .map(|c| VehicleRow {
                    name: c.label.chars().take(16).collect(),
                    value: "On".into(),
                })
                .collect(),
        };
        let copy = Vehicle::live(&page, &controls, Theme::Light);
        let shown = controls.iter().filter(|c| !c.hidden).count();
        assert_eq!((copy.controls.len(), copy.chosen), (shown, Some(4)));
        assert!(copy.controls[4].confirm);
        assert_eq!(copy.controls[4].value, glyphs::<8>("On"));
        assert_eq!(copy.question, Some(Question::Command));
        // Another profile: only what the desk says.
        let other = Vehicle::live(&page, &[], Theme::Dark);
        assert_eq!((other.controls.len(), other.chosen), (3, Some(1)));
    }
}
