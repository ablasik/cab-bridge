//! Settings of the desk.

use crate::lever::{LeverConfig, LeverKind, Role, Source, Zone};
use crate::module::{ModuleId, ModuleSet};
use crate::texts::translate;
use crate::units::Percent;
use heapless::{String, Vec};

/// In the protocol. The desk has room for four, the button panel for three.
pub const LEVERS: usize = 8;
pub const PANEL_LEVERS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// Direct GPIO panel (Eaton M22 buttons).
    #[default]
    Panel,
    /// Main board of the modular desk, docs/5-electronics.mdx.
    Platform,
}

/// Of the screen and the settings page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    Polish,
    English,
}

impl Language {
    pub const fn say<'a>(self, polish: &'a str, english: &'a str) -> &'a str {
        match self {
            Self::Polish => polish,
            Self::English => english,
        }
    }
}

/// The colours of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// A cab at night.
    #[default]
    Dark,
    Light,
}

/// The lamps of the button panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Lamps {
    /// They get 12 V only part of the time.
    pub dim: bool,
    /// Idle ones glow faintly.
    pub glow: bool,
}

/// The home network, and what the desk itself asks for on it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Network {
    /// It need not be text.
    pub name: Vec<u8, 32>,
    pub password: String<63>,
    /// Made at the first start with a radio.
    pub key: String<12>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub layout: Layout,
    pub gamepad: bool,
    /// Brightness of the screen.
    pub brightness: Percent,
    pub theme: Theme,
    pub lamps: Lamps,
    /// Volume of the buzzer, 0 = silent.
    pub volume: Percent,
    pub language: Language,
    pub levers: [Option<LeverConfig>; LEVERS],
    /// Lever module with the direction buttons.
    pub direction: Option<ModuleId>,
    /// The levers have been assigned to their modules.
    pub assigned: bool,
    pub network: Network,
}

const fn percent(value: u8) -> Percent {
    match Percent::new(value) {
        Some(percent) => percent,
        None => Percent::FULL,
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            layout: Layout::Panel,
            gamepad: false,
            brightness: percent(80),
            theme: Theme::Dark,
            lamps: Lamps::default(),
            volume: percent(50),
            language: Language::Polish,
            levers: [None; LEVERS],
            direction: None,
            assigned: false,
            network: Network::default(),
        }
    }
}

/// The first lever drives, the others brake.
pub const fn usual_kind(number: usize) -> LeverKind {
    if number == 0 {
        LeverKind::Drive
    } else {
        LeverKind::Brake
    }
}

/// A lever is called by what it does, with a number only when several do the same.
pub fn lever_name(
    roles: &[Option<Role>],
    number: usize,
    language: Language,
) -> alloc::string::String {
    let Some(role) = roles.get(number).copied().flatten() else {
        return alloc::format!("{} {}", translate("Lever", language), number + 1);
    };
    let name = translate(
        match role {
            Role::Drive => "Drive",
            Role::Brake => "Brake",
            Role::Cruise => "Cruise",
        },
        language,
    );
    let same = |all: &[Option<Role>]| all.iter().filter(|other| **other == Some(role)).count();
    if same(roles) < 2 {
        return name.into();
    }
    let place = same(roles.get(..=number).unwrap_or_default());
    alloc::format!("{name} {place}")
}

impl Config {
    pub fn new(layout: Layout) -> Self {
        let mut config = Self {
            layout,
            ..Self::default()
        };
        if layout == Layout::Platform {
            config.use_modules(ModuleSet::LEFT_FIRST);
        } else {
            config.use_sources([Source::PotGp26, Source::PotGp27, Source::PotGp28].into_iter());
        }
        config
    }

    fn use_sources(&mut self, sources: impl Iterator<Item = Source>) {
        for (i, (lever, source)) in self.levers.iter_mut().zip(sources).enumerate() {
            *lever = Some(LeverConfig::new(source, usual_kind(i)));
        }
    }

    fn use_modules(&mut self, modules: ModuleSet) {
        self.direction = modules.modules().next();
        self.use_sources(modules.modules().map(Source::Module));
        // The Impuls lever: detent 6.2 degrees to each side.
        if let (Some(Some(first)), Some(zone)) = (self.levers.first_mut(), Zone::new(70)) {
            first.zone = zone;
        }
    }

    /// First start of a desk: the modules it found become the levers, from the left.
    pub fn assign_modules(&mut self, found: ModuleSet) {
        if !found.is_empty() {
            self.levers = [None; LEVERS];
            self.use_modules(found);
            self.assigned = true;
        }
    }

    /// Defaults for the levers, but the rest stays: a value this firmware does not know, or another wiring, must not
    /// cost the user the network.
    #[must_use]
    pub fn repaired(self, layout: Layout) -> Self {
        let new = Self::new(layout);
        Self {
            layout,
            levers: new.levers,
            direction: new.direction,
            assigned: new.assigned,
            ..self
        }
    }

    pub fn lever(&self, number: usize) -> Option<&LeverConfig> {
        self.levers.get(number)?.as_ref()
    }

    /// A new sensor needs its own calibration. Of the old lever only its kind and its neutral zone stay.
    pub fn set_source(&mut self, number: usize, source: Option<Source>) {
        if let Some(lever) = self.levers.get_mut(number) {
            *lever = source.map(|source| {
                let new = || LeverConfig::new(source, usual_kind(number));
                lever.map_or_else(new, |old| old.replaced(source, old.kind))
            });
        }
    }

    /// The levers in use, with their numbers.
    pub fn used(&self) -> impl Iterator<Item = UsedLever<'_>> {
        let levers = self.levers.iter().enumerate();
        levers.filter_map(|(number, lever)| lever.as_ref().map(|lever| UsedLever { number, lever }))
    }

    /// What the driver calls a lever.
    pub fn lever_name(&self, number: usize) -> alloc::string::String {
        let roles = self
            .levers
            .each_ref()
            .map(|lever| lever.as_ref().map(LeverConfig::role));
        lever_name(&roles, number, self.language)
    }

    /// Whether the pins of a lever sensor are free in this setup.
    pub const fn source_allowed(layout: Layout, source: Source) -> bool {
        matches!(layout, Layout::Platform) == source.is_module()
    }

    /// The first problem, as text.
    pub fn problem(&self) -> Option<&'static str> {
        let levers = self.used().find_map(|used| self.lever_problem(&used));
        let lost = self.direction.is_some() && self.layout == Layout::Panel;
        levers.or_else(|| lost.then_some("The direction buttons need a lever module"))
    }

    fn lever_problem(&self, used: &UsedLever<'_>) -> Option<&'static str> {
        let lever = used.lever;
        if !Self::source_allowed(self.layout, lever.source) {
            return Some("That lever sensor's pins are taken in this layout");
        }
        if !lever.fits(lever.haptics.feel) {
            return Some("This feel belongs to the other type of lever");
        }
        if self.layout == Layout::Panel && used.number >= PANEL_LEVERS {
            return Some("The button panel has three levers");
        }
        let mut before = self.used().take_while(|other| other.number < used.number);
        let twice = before.any(|other| other.lever.source == lever.source);
        twice.then_some("Two levers use the same sensor")
    }
}

#[derive(Debug, Clone, Copy)]
pub struct UsedLever<'a> {
    pub number: usize,
    pub lever: &'a LeverConfig,
}
