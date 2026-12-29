//! What every page of the window gets and gives.

use dragon_bridge::models::ControllerProfile;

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
    Telemetry,
    Vehicles,
    Editor,
    Haptics,
    Service,
    Settings,
}

impl Page {
    /// The pages behind Ctrl+1 to Ctrl+8.
    pub const SHORTCUTS: [Self; 8] = [
        Self::Desk,
        Self::Levers,
        Self::Buttons,
        Self::Screen,
        Self::Settings,
        Self::Telemetry,
        Self::Vehicles,
        Self::Service,
    ];

    /// Shown beside the 3D desk.
    pub fn beside_the_desk(self) -> bool {
        matches!(
            self,
            Self::Desk | Self::Levers | Self::Buttons | Self::Screen | Self::Telemetry
        )
    }
}

/// Where a force curve starts from in the haptics editor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveStart {
    /// 0 is the drive lever, 1 the train brake.
    pub side: usize,
    pub feel: u8,
    pub strength: u8,
    pub damping: u8,
    /// The page to go back to.
    pub origin: Page,
}

/// Where the window is, and what is chosen on a page.
#[derive(Debug)]
pub struct Nav {
    pub page: Page,
    /// A page that was asked for. The window goes there after the current page agreed.
    pub wanted: Option<Page>,
    /// The chosen lever, by its number on the controller.
    pub lever: usize,
    /// Open the lever page at its calibration.
    pub calibrating: bool,
    /// The chosen button. Its ring glows on the desk.
    pub button: Option<u8>,
    /// Flat pictures instead of the 3D desk.
    pub flat: bool,
    /// The function chosen on the screen page, by its place in the profile.
    pub screen_row: usize,
    pub curve: CurveStart,
    /// The profile to open in the editor, None for a new one.
    pub edited: Option<String>,
    pub log_open: bool,
    /// The settings page asked for the demo.
    pub start_demo: bool,
    notice: Option<Notice>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub bad: bool,
}

impl Default for Nav {
    fn default() -> Self {
        let curve = CurveStart {
            side: 0,
            feel: 1,
            strength: 100,
            damping: 0,
            origin: Page::Desk,
        };
        Self {
            page: Page::Desk,
            wanted: None,
            lever: 0,
            calibrating: false,
            button: None,
            flat: false,
            screen_row: 0,
            curve,
            edited: None,
            log_open: false,
            start_demo: false,
            notice: None,
        }
    }
}

impl Nav {
    pub fn go(&mut self, page: Page) {
        self.wanted = Some(page);
    }

    pub fn open_lever(&mut self, lever: usize, calibrating: bool) {
        self.lever = lever;
        self.calibrating = calibrating;
        self.go(Page::Levers);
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
            bad: false,
        });
    }

    /// Reports an error, translated already.
    pub fn complain(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice {
            text: text.into(),
            bad: true,
        });
    }

    pub fn take_notice(&mut self) -> Option<Notice> {
        self.notice.take()
    }
}

/// The active vehicle with changes that are not saved yet. The desk pages share it.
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

    /// The names in it follow the language, the changes stay.
    pub fn localize(&mut self, language: &str) {
        self.0 = self.0.take().map(|p| p.localized(language));
    }

    pub fn discard(&mut self) {
        self.0 = None;
    }

    /// Saves and drives with it. A refused profile stays open with its changes.
    pub fn save(&mut self, link: &Link) -> Result<(), String> {
        let Some(profile) = self.0.clone() else {
            return Ok(());
        };
        let name = profile.name.clone();
        dragon_bridge::commands::profile::save_profile(profile, Some(name.clone()), &link.bridge)?;
        self.0 = None;
        link.choose_vehicle(name);
        link.reload_profiles();
        Ok(())
    }
}

/// What a page draws with. Pages keep their own state in themselves.
pub struct Cx<'a> {
    pub v: &'a View,
    pub link: &'a Link,
    pub nav: &'a mut Nav,
    pub draft: &'a mut Draft,
    pub prefs: &'a mut Prefs,
    pub desk: &'a mut Viewport,
    /// The GPU of the window, for 3D.
    pub gpu: Option<&'a egui_wgpu::RenderState>,
}

impl Cx<'_> {
    /// Runs slow or refusable work beside the window. An error is reported by itself.
    pub fn run(
        &self,
        job: impl FnOnce(&dragon_bridge::state::Bridge) -> Result<(), String> + Send + 'static,
    ) {
        self.link.run(job);
    }
}

pub trait Content {
    /// Draws into the free space: the whole page, or the panel beside the 3D desk.
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>);

    /// Takes the place of the 3D desk, for a controller that is not the desk. False leaves it.
    fn picture(&mut self, _ui: &mut egui::Ui, _cx: &mut Cx<'_>) -> bool {
        false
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
    fn quit(&mut self, _bridge: &dragon_bridge::state::Bridge) {}
}
