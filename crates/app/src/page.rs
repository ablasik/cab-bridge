//! What every page of the window gets and gives.

use cab_bridge::error::{BridgeError, Result};
use cab_bridge::models::ControllerProfile;
use cab_bridge_diagnostics::{EventId, Log, last_event};
use cab_bridge_scene::Side;
use cab_bridge_ui::Mood;

use egui::{Key, KeyboardShortcut, Modifiers};

use crate::errors;
use crate::feels;
use crate::i18n::tr;
use crate::live::{Link, View};
use crate::prefs::Prefs;
use crate::viewport::Viewport;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Page {
    #[default]
    Desk,
    Levers,
    Buttons,
    Screen,
    Vehicles,
    Editor,
    Haptics,
    Service,
    Settings,
}

impl Page {
    /// The pages behind Ctrl+1 to Ctrl+7.
    pub const SHORTCUTS: [Self; 7] = [
        Self::Desk,
        Self::Levers,
        Self::Buttons,
        Self::Screen,
        Self::Settings,
        Self::Vehicles,
        Self::Service,
    ];

    pub const NUMBERS: [Key; 7] = [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
    ];

    /// The keys that open it. The settings have those of every other program too.
    pub fn keys(self) -> Option<KeyboardShortcut> {
        let key = if self == Self::Settings {
            Key::Comma
        } else {
            let mut all = Self::NUMBERS.into_iter().zip(Self::SHORTCUTS);
            all.find(|(_, page)| *page == self)?.0
        };
        Some(KeyboardShortcut::new(Modifiers::COMMAND, key))
    }

    /// Shown beside the 3D desk.
    pub fn beside_the_desk(self) -> bool {
        matches!(
            self,
            Self::Desk | Self::Levers | Self::Buttons | Self::Screen
        )
    }
}

/// Where a force curve starts from in the haptics editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurveStart {
    pub side: Side,
    pub feel: u8,
    pub strength: u8,
    pub damping: u8,
    /// The page to go back to.
    pub origin: Page,
}

impl Default for CurveStart {
    fn default() -> Self {
        Self {
            side: Side::Drive,
            feel: feels::usual(Side::Drive),
            strength: 100,
            damping: 0,
            origin: Page::Desk,
        }
    }
}

/// The part that the lever page opens at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LeverView {
    #[default]
    Function,
    Calibration,
}

/// Where the window is, and what is chosen on a page.
#[derive(Debug, Default)]
pub struct Nav {
    pub page: Page,
    /// A page that was asked for. The window goes there once the current page agrees.
    pub wanted: Option<Page>,
    /// The chosen lever, by its number on the controller.
    pub lever: usize,
    /// What the lever page opens at.
    pub lever_view: LeverView,
    /// The chosen button. Its ring glows on the desk.
    pub button: Option<u8>,
    /// The function chosen on the screen page, by its place in the profile.
    pub screen_row: usize,
    pub curve: CurveStart,
    /// The profile to open in the editor, None for a new one.
    pub edited: Option<String>,
    pub log_open: bool,
    /// The settings page asked to start or to end the virtual desk.
    pub virtual_desk: Option<bool>,
    pub virtual_runs: bool,
    pub notice: Option<Notice>,
    /// The event to open in the diagnostics.
    pub event: Option<EventId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub mood: Mood,
    /// Where the log has more about it.
    pub event: Option<EventId>,
}

impl Nav {
    pub fn go(&mut self, page: Page) {
        self.wanted = Some(page);
    }

    pub fn open_lever(&mut self, lever: usize) {
        self.lever = lever;
        self.lever_view = LeverView::Function;
        self.go(Page::Levers);
    }

    /// The page of a lever at its calibration.
    pub fn calibrate(&mut self, lever: usize) {
        self.open_lever(lever);
        self.lever_view = LeverView::Calibration;
    }

    pub fn open_editor(&mut self, name: Option<String>) {
        self.edited = name;
        self.go(Page::Editor);
    }

    pub fn open_curve(&mut self, start: CurveStart) {
        self.curve = start;
        self.go(Page::Haptics);
    }

    /// Says something for some seconds. The text is translated already.
    pub fn say(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice {
            text: text.into(),
            mood: Mood::Good,
            event: None,
        });
    }

    /// Says what the driver has to do differently, translated already.
    pub fn complain(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice {
            text: text.into(),
            mood: Mood::Bad,
            event: None,
        });
    }

    /// Reports an error: in the words of the driver here, and all of it in the log.
    pub fn fail(&mut self, error: &BridgeError) {
        let text = errors::text(error);
        tracing::warn!(shown = %text, cause = %error.causes(), "{error}");
        self.notice = Some(Notice {
            text,
            mood: Mood::Bad,
            event: last_event(),
        });
    }

    /// At the start, with the way to the report.
    pub fn tell_of_a_crash(&mut self, event: Option<EventId>) {
        self.notice = Some(Notice {
            text: tr("CabBridge had an internal error the last time. You can save a report.")
                .into(),
            mood: Mood::Bad,
            event,
        });
    }

    /// Shows an event in the diagnostics.
    pub fn show_event(&mut self, event: EventId) {
        self.event = Some(event);
        self.go(Page::Service);
    }

    pub fn take_notice(&mut self) -> Option<Notice> {
        self.notice.take()
    }
}

/// The active vehicle with unsaved changes. The desk pages share it.
#[derive(Default)]
pub struct Draft(Option<ControllerProfile>);

impl Draft {
    pub fn dirty(&self) -> bool {
        self.0.is_some()
    }

    /// The vehicle as it is shown: the changed one, or the active one.
    pub fn profile<'a>(&'a self, v: &'a View) -> Option<&'a ControllerProfile> {
        self.0.as_ref().or(v.profile.as_ref())
    }

    pub fn change(&mut self, v: &View, change: impl FnOnce(&mut ControllerProfile)) {
        if let Some(mut profile) = self.profile(v).cloned() {
            change(&mut profile);
            self.0 = Some(profile);
        }
    }

    /// The names follow the language; the changes stay.
    pub fn localize(&mut self, language: crate::i18n::Language) {
        self.0 = self.0.take().map(|p| p.localized(language.id()));
    }

    pub fn discard(&mut self) {
        self.0 = None;
    }

    /// Saves and drives with it. A refused profile stays open with its changes.
    pub fn save(&mut self, link: &Link) -> Result {
        let Some(profile) = self.0.clone() else {
            return Ok(());
        };
        let name = Some(profile.name.clone());
        cab_bridge::commands::profile::save_profile(profile.clone(), name, link.bridge())?;
        self.0 = None;
        link.drive_with(profile);
        link.reload_profiles();
        Ok(())
    }
}

/// What a page draws with. Pages keep their own state.
pub struct Cx<'a> {
    pub v: &'a View,
    pub link: &'a Link,
    pub nav: &'a mut Nav,
    pub draft: &'a mut Draft,
    pub prefs: &'a mut Prefs,
    pub desk: &'a mut Viewport,
    pub log: &'a Log,
    /// The GPU of the window, for 3D.
    pub gpu: Option<&'a egui_wgpu::RenderState>,
}

impl Cx<'_> {
    /// Runs slow work that can fail beside the window. An error is reported on its own.
    pub fn run(&self, job: impl FnOnce(&cab_bridge::state::Bridge) -> Result + Send + 'static) {
        self.link.run(job);
    }
}

pub trait Content {
    /// Draws into the free space: the whole page, or the panel beside the 3D desk.
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>);

    /// Draws what the page has beside the 3D desk, and leaves the rest of the space to the desk. None when nothing is left.
    fn picture(&mut self, ui: &mut egui::Ui, _cx: &mut Cx<'_>) -> Option<egui::Rect> {
        Some(ui.max_rect())
    }

    /// Unsaved work of the page's own that would get lost. The window asks before it leaves.
    fn dirty(&self) -> bool {
        false
    }

    /// Forgets that work: the owner agreed.
    fn discard(&mut self) {}

    /// Ctrl+S. True when the page saved something of its own.
    fn save(&mut self, _cx: &mut Cx<'_>) -> bool {
        false
    }

    /// Called once each time the window comes to this page.
    fn open(&mut self, _cx: &mut Cx<'_>) {}

    /// The window goes to another page: what runs on the desk for this one ends.
    fn leave(&mut self, _link: &Link) {}

    /// The app ends. No thread runs later, so this one may wait for the desk.
    fn quit(&mut self, _bridge: &cab_bridge::state::Bridge) {}
}
