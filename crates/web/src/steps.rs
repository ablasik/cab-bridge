//! Which parts of the 3D model belong to which step of docs/2-build.mdx. The text itself is read from that file.
//! A part is picked by the path of its node, see crates/tools/src/cad/guide.rs. Directions: x right, y to the rear, z up,
//! in mm.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::LazyLock;

use crate::names::Pieces;
use crate::text::Pattern;

/// A direction, or a way in mm.
pub type Way = [f32; 3];

pub struct Move {
    pub parts: Pattern,
    pub from: Way,
}

#[derive(Default)]
pub struct Step {
    pub add: Vec<Move>,
    /// Shown on their own on the bench, they join the desk in a later step.
    pub bench: Vec<Move>,
    /// Look from here.
    pub view: Option<Way>,
    /// Drawn see-through, because they hide the work.
    pub through: Option<Pattern>,
}

#[derive(Default)]
pub struct Chapter {
    /// Heading in docs/2-build.mdx.
    pub section: &'static str,
    /// Goes on with the desk of the chapter before, else it starts on an empty bench.
    pub on_desk: bool,
    pub base: Option<Pattern>,
    pub steps: Vec<Step>,
}

impl Chapter {
    /// Every expression it is made of.
    pub fn patterns(&self) -> impl Iterator<Item = &Pattern> {
        let moves = self.steps.iter().flat_map(|s| s.add.iter().chain(&s.bench));
        let through = self.steps.iter().filter_map(|s| s.through.as_ref());
        moves.map(|m| &m.parts).chain(through).chain(&self.base)
    }

    pub fn title(&self) -> &'static str {
        self.section.split(" (").next().unwrap_or(self.section)
    }
}

/// A step of the guide, both numbers from 0. Written as in the address of the page and in the browser of the visitor: 2-3
/// is the third step of the second chapter.
#[derive(Clone, Copy)]
pub struct StepId {
    chapter: usize,
    step: usize,
    of: &'static Chapter,
    does: &'static Step,
}

impl PartialEq for StepId {
    fn eq(&self, other: &Self) -> bool {
        (self.chapter, self.step) == (other.chapter, other.step)
    }
}

impl Eq for StepId {}

impl StepId {
    /// Every step of the guide in its order.
    pub fn all() -> Vec<Self> {
        let chapters = CHAPTERS.iter().enumerate();
        chapters
            .flat_map(|(chapter, of)| {
                let steps = of.steps.iter().enumerate();
                steps.map(move |(step, does)| Self {
                    chapter,
                    step,
                    of,
                    does,
                })
            })
            .collect()
    }

    pub fn chapter_number(self) -> usize {
        self.chapter
    }

    pub fn step_number(self) -> usize {
        self.step
    }

    pub fn chapter(self) -> &'static Chapter {
        self.of
    }

    pub fn step(self) -> &'static Step {
        self.does
    }
}

impl fmt::Display for StepId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.chapter + 1, self.step + 1)
    }
}

const M: &str = "Lever module/Lever mechanism/";
const LEFT: Way = [-90.0, 0.0, 0.0];
const RIGHT: Way = [90.0, 0.0, 0.0];
const UP: Way = [0.0, 0.0, 90.0];
const DOWN: Way = [0.0, 0.0, -90.0];
const REAR: Way = [0.0, 90.0, 0.0];
// The plates of display and buttons lean by about 41 and 57 degrees.
const FACE: Way = [0.0, -60.0, 70.0];
const BEHIND: Way = [0.0, 60.0, -70.0];

const FROM_LEFT: Way = [-1.0, -0.9, 0.7];
const FROM_RIGHT: Way = [1.0, -0.9, 0.7];
const FROM_REAR: Way = [-0.7, 1.0, 0.7];
const FROM_BELOW: Way = [0.6, -0.8, -0.9];

fn re(source: &str) -> Pattern {
    Pattern::new(source)
}

fn at(source: &str, from: Way) -> Move {
    Move {
        parts: re(&format!("^({source})")),
        from,
    }
}

fn lever(module: &str, kit: &str) -> String {
    format!("{module}/Lever mechanism|{module}/Lever arm|{kit}/")
}

fn screws(module: &str, numbers: &str) -> String {
    format!("{module}/Screw M3x10 DIN7991 lever{numbers}$")
}

/// The parts of the model at a step.
#[derive(Default)]
pub struct Stage {
    pub standing: HashSet<String>,
    /// They come in from this way.
    pub coming: HashMap<String, Way>,
}

pub fn stage(nodes: &[Pieces], now: StepId) -> Stage {
    let names = || nodes.iter().map(|n| &n.name);
    let mut standing = HashSet::new();
    // The chapter that began on an empty bench.
    let before = CHAPTERS.iter().take(now.chapter + 1);
    let mut before = before.collect::<Vec<_>>().into_iter();
    let first = before.rposition(|c| !c.on_desk).unwrap_or(0);
    let mut stand = |parts: &Pattern| {
        standing.extend(names().filter(|n| parts.is_match(n)).cloned());
    };
    for (c, Chapter { base, steps, .. }) in CHAPTERS
        .iter()
        .enumerate()
        .take(now.chapter + 1)
        .skip(first)
    {
        base.iter().for_each(&mut stand);
        let done = if c == now.chapter {
            now.step
        } else {
            steps.len()
        };
        steps
            .iter()
            .take(done)
            .flat_map(|s| &s.add)
            .for_each(|m| stand(&m.parts));
    }
    let Step { add, bench, .. } = now.step();
    // What is made on the bench stands alone, unless something is added to the work at the same time.
    if !bench.is_empty() && add.is_empty() {
        standing.clear();
    }
    let mut coming = HashMap::new();
    for m in add.iter().chain(bench) {
        for n in names() {
            if m.parts.is_match(n) && !standing.contains(n) {
                coming.entry(n.clone()).or_insert(m.from);
            }
        }
    }
    Stage { standing, coming }
}

pub static CHAPTERS: LazyLock<Vec<Chapter>> = LazyLock::new(|| {
    vec![
        Chapter {
            section: "Lever mechanism (twice)",
            steps: vec![
                Step {
                    add: vec![at(&format!("{M}Frame"), [0.0, 0.0, 0.0])],
                    bench: vec![at(
                        &format!("{M}(Friction pad|Lever arm/Rotor)"),
                        [0.0, 0.0, 120.0],
                    )],
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at(&format!("{M}Bearing 608 left"), LEFT),
                        at(&format!("{M}Bearing 608 right"), RIGHT),
                    ],
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at(&format!("{M}Lever arm/Spacer (left|right)"), UP),
                        at(&format!("{M}Friction pad"), UP),
                    ],
                    through: Some(re("Frame")),
                    ..Default::default()
                },
                Step {
                    bench: vec![
                        at(&format!("{M}Lever arm/Rotor"), [0.0, 0.0, 0.0]),
                        at(&format!("{M}Lever arm/Insert M8"), UP),
                    ],
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at(&format!("{M}(Lever arm/(Rotor|Insert M8)|Belt)"), UP),
                        at(&format!("{M}Lever arm/Shoulder screw"), RIGHT),
                        at(
                            &format!(
                                "{M}(Lever arm/(Spacer nut|Washer M6|Lock nut M6)|Spring plunger)"
                            ),
                            LEFT,
                        ),
                        at(&format!("{M}Lever arm/Set screw"), REAR),
                    ],
                    view: Some(FROM_LEFT),
                    ..Default::default()
                },
                Step {
                    bench: vec![
                        at(
                            &format!("{M}(Motor 17HS|Cable temperature)"),
                            [0.0, 0.0, 0.0],
                        ),
                        at("Drive kit/Motor drive", RIGHT),
                    ],
                    view: Some(FROM_RIGHT),
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at(
                            &format!("{M}(Motor 17HS|Cable temperature)|Drive kit/Motor drive"),
                            LEFT,
                        ),
                        at(
                            &format!("{M}(Screw M3x12 DIN912 motor|Washer M3 DIN9021)"),
                            RIGHT,
                        ),
                    ],
                    view: Some([1.0, 0.7, 0.7]),
                    through: Some(re("Frame")),
                    ..Default::default()
                },
                Step {
                    add: vec![at(&format!("{M}(Screw M5x25|Nut M5)"), REAR)],
                    view: Some(FROM_REAR),
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at(&format!("{M}Guide|Drive kit/Panel N1"), UP),
                        at(&format!("{M}(Insert M3 lug|Screw M3x12 DIN912 lug)"), DOWN),
                        at(&format!("{M}Washer M3 DIN125 lug"), DOWN),
                    ],
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at(&format!("{M}Lever arm/Stem"), [0.0, 0.0, 60.0]),
                        at("Drive kit/Grip G3/Grip G3 T", [0.0, 0.0, 100.0]),
                        at(
                            &format!("{M}Lever arm/(Washer M8|Disc springs)"),
                            [0.0, 0.0, 130.0],
                        ),
                        at(&format!("{M}Lever arm/Screw M8x100"), [0.0, 0.0, 180.0]),
                        at("Drive kit/Grip G3/Grip G3 cap", [0.0, 0.0, 210.0]),
                    ],
                    through: Some(re("Grip G3 T")),
                    ..Default::default()
                },
                Step {
                    add: vec![at(&format!("{M}Cable (motor|encoder)"), UP)],
                    view: Some(FROM_REAR),
                    ..Default::default()
                },
                Step {
                    view: Some(FROM_REAR),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        Chapter {
            section: "Control panel",
            steps: vec![
                Step {
                    add: vec![
                        at("Control module/Control panel/Panel N8", [0.0, 0.0, 0.0]),
                        at(
                            "Control module/Control panel/Alerter ring",
                            [0.0, 0.0, 40.0],
                        ),
                        at("Control module/Control panel/Button .*(body|ring)", UP),
                        at("Control module/Control panel/Button .*nut", DOWN),
                    ],
                    ..Default::default()
                },
                Step {
                    add: vec![at("Control module/Panel electronics/Panel board", DOWN)],
                    view: Some(FROM_BELOW),
                    ..Default::default()
                },
                Step {
                    add: vec![at("Control module/Panel electronics/Screw", DOWN)],
                    view: Some(FROM_BELOW),
                    ..Default::default()
                },
                Step {
                    add: vec![at("Control module/Cable button panel", DOWN)],
                    view: Some(FROM_BELOW),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        Chapter {
            section: "Display unit",
            steps: vec![
                Step {
                    add: vec![
                        at("Control module/Display plate and holders$", [0.0, 0.0, 0.0]),
                        at(
                            "Control module/Display plate and holders/Display legend",
                            [0.0, 0.0, 0.0],
                        ),
                        at("Control module/Display unit/LCD", BEHIND),
                        at(
                            "Control module/Display plate and holders/(Display holder|Screw M2x6 DIN912 display holder)",
                            [0.0, 100.0, -115.0],
                        ),
                    ],
                    view: Some(FROM_REAR),
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at(
                            "Control module/(Knob electronics|Display plate and holders/Screw M2x6 DIN912 knob board)",
                            BEHIND,
                        ),
                        at("Control module/Display unit/Encoder (B|lights$)", BEHIND),
                        at("Control module/Display unit/Encoder .*washer", FACE),
                        at("Control module/Display unit/Encoder .*nut", FACE),
                        at("Control module/Display unit/Knob", [0.0, -90.0, 105.0]),
                    ],
                    ..Default::default()
                },
                Step {
                    add: vec![at("Control module/(Cable display|Ribbon display)", BEHIND)],
                    view: Some(FROM_REAR),
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at("Control module/Control housing/Control top", BEHIND),
                        at(
                            "Control module/Display unit/Screw M2x6",
                            [0.0, 110.0, -125.0],
                        ),
                    ],
                    through: Some(re("Control top")),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        Chapter {
            section: "Button plates (direction and start)",
            steps: vec![
                Step {
                    add: vec![
                        at(
                            "(Direction|Start) plate/(Direction|Start) plate",
                            [0.0, 0.0, 0.0],
                        ),
                        at("(Direction|Start) plate/Button .*(body|ring)", FACE),
                        at("(Direction|Start) plate/Button .*nut", BEHIND),
                    ],
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at("(Direction|Start) plate/Direction board", BEHIND),
                        at(
                            "(Direction|Start) plate/Screw M2x6 DIN912 board",
                            [0.0, 90.0, -105.0],
                        ),
                    ],
                    view: Some(FROM_REAR),
                    ..Default::default()
                },
                Step {
                    add: vec![at("Lever module(:2)?/Cable buttons", BEHIND)],
                    view: Some(FROM_REAR),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        Chapter {
            section: "Left lever module",
            base: Some(re("^Lever module/(Lever housing/Housing|Insert M3 lever)")),
            steps: vec![
                Step {
                    add: vec![
                        at("End cheek left|Screw M3x14 DIN7991 cheek", LEFT),
                        at("Lock nut M3 DIN985 cheek", RIGHT),
                    ],
                    through: Some(re("Housing")),
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at("Lever module/Lever electronics", RIGHT),
                        at("Lever module/Screw M2x6 DIN912 lever board", RIGHT),
                    ],
                    view: Some(FROM_RIGHT),
                    ..Default::default()
                },
                Step {
                    add: vec![at("Ribbon left", RIGHT)],
                    view: Some(FROM_RIGHT),
                    ..Default::default()
                },
                Step {
                    add: vec![at("Direction plate/|Lever module/Cable buttons", FACE)],
                    view: Some(FROM_RIGHT),
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at("Lever module/Lever housing/Side cover", RIGHT),
                        at(&screws("Lever module", "(:2)?"), [140.0, 0.0, 0.0]),
                        at(&screws("Lever module", ":[34]"), DOWN),
                    ],
                    view: Some(FROM_RIGHT),
                    ..Default::default()
                },
                Step {
                    add: vec![at("Lever module/Lever housing/Rubber foot", DOWN)],
                    view: Some(FROM_BELOW),
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at(&lever("Lever module", "Drive kit"), [0.0, 0.0, 170.0]),
                        at(&screws("Lever module", ":[5-8]"), [0.0, 0.0, 210.0]),
                        at(&screws("Lever module", ":(9|1[0-4])"), DOWN),
                    ],
                    through: Some(re("Housing|Side cover")),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        Chapter {
            section: "Control module",
            on_desk: true,
            steps: vec![
                Step {
                    add: vec![at(
                        "Control module/(Control housing$|Insert M3 control)",
                        [160.0, 0.0, 0.0],
                    )],
                    view: Some(FROM_RIGHT),
                    ..Default::default()
                },
                Step {
                    add: vec![at(
                        "(Screw M3x10 DIN912|Washer M3 DIN125) joint(:[234])?$",
                        RIGHT,
                    )],
                    view: Some(FROM_RIGHT),
                    through: Some(re("Control housing$")),
                    ..Default::default()
                },
                Step {
                    add: vec![at("Control module/Ballast box", [0.0, 0.0, 110.0])],
                    through: Some(re("Control housing$")),
                    ..Default::default()
                },
                Step {
                    add: vec![at("Control module/Main electronics", [0.0, -40.0, 110.0])],
                    view: Some(FROM_RIGHT),
                    ..Default::default()
                },
                Step {
                    view: Some(FROM_BELOW),
                    ..Default::default()
                },
                Step {
                    view: Some(FROM_RIGHT),
                    through: Some(re("Control housing$")),
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at("Ribbon right", UP),
                        at("Control module/Control housing/Control side cover", RIGHT),
                        at(
                            "Control module/Screw M3x10 DIN7991 control(:2)?$",
                            [140.0, 0.0, 0.0],
                        ),
                        at(
                            "Control module/(Screw M3x10 DIN7991 control:[34]$|Control housing/Rubber foot)",
                            DOWN,
                        ),
                    ],
                    view: Some(FROM_RIGHT),
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at(
                            "Control module/(Control housing/Control top|Display|Knob|Cable display|Ribbon display)",
                            [0.0, 0.0, 120.0],
                        ),
                        at("Control module/Screw M3x10 DIN7991 control:1[12]$", REAR),
                    ],
                    ..Default::default()
                },
                Step {
                    add: vec![at(
                        "Control module/(Control panel|Panel electronics|Cable button panel)",
                        [0.0, 0.0, 110.0],
                    )],
                    ..Default::default()
                },
                Step {
                    add: vec![at("Control module/Screw M3x10 DIN7991 control:[5-8]$", UP)],
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        Chapter {
            section: "Right lever module",
            on_desk: true,
            steps: vec![
                Step {
                    add: vec![at(
                        "Lever module:2/(Lever housing/Housing|Insert M3 lever)",
                        [160.0, 0.0, 0.0],
                    )],
                    view: Some(FROM_RIGHT),
                    ..Default::default()
                },
                Step {
                    add: vec![at(
                        "(Screw M3x10 DIN912|Washer M3 DIN125) joint:[5-8]$",
                        RIGHT,
                    )],
                    view: Some(FROM_RIGHT),
                    through: Some(re("Lever module:2.*Housing")),
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at("Lever module:2/Lever electronics", RIGHT),
                        at("Lever module:2/Screw M2x6 DIN912 lever board", RIGHT),
                    ],
                    view: Some(FROM_RIGHT),
                    ..Default::default()
                },
                Step {
                    add: vec![
                        at("Start plate/|Lever module:2/Cable buttons", FACE),
                        at("Lever module:2/Lever housing/Side cover", RIGHT),
                        at(&screws("Lever module:2", "(:2)?"), [140.0, 0.0, 0.0]),
                        at(&screws("Lever module:2", ":[34]"), DOWN),
                        at("Lever module:2/Lever housing/Rubber foot", DOWN),
                        at(&lever("Lever module:2", "Brake kit"), [0.0, 0.0, 170.0]),
                        at(&screws("Lever module:2", ":[5-8]"), [0.0, 0.0, 210.0]),
                        at(&screws("Lever module:2", ":(9|1[0-4])"), DOWN),
                    ],
                    view: Some(FROM_RIGHT),
                    ..Default::default()
                },
                Step {
                    add: vec![at("End cheek right|Screw M3x10 DIN7991 cheek", RIGHT)],
                    view: Some(FROM_RIGHT),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        Chapter {
            section: "First use",
            on_desk: true,
            steps: vec![
                Step {
                    view: Some(FROM_REAR),
                    ..Default::default()
                },
                Step::default(),
                Step::default(),
                Step::default(),
            ],
            ..Default::default()
        },
    ]
});

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;
    use crate::data::GUIDE;

    fn nodes() -> Vec<Pieces> {
        let packed = include_bytes!("../../site/assets/guide.glb.gz").as_slice();
        let mut glb = Vec::new();
        flate2::read::GzDecoder::new(packed)
            .read_to_end(&mut glb)
            .unwrap();
        crate::names::parts_of(&dragon_bridge_scene::glb::json(&glb).unwrap()).unwrap()
    }

    #[test]
    fn every_step_of_the_guide_has_its_parts() {
        let nodes = nodes();
        for c in CHAPTERS.iter() {
            let section = GUIDE.iter().find(|s| s.title == c.section);
            let section = section.unwrap_or_else(|| panic!("no chapter {}", c.section));
            assert_eq!(c.steps.len(), section.steps.len(), "{}", c.section);
            for (i, s) in c.steps.iter().enumerate() {
                for m in s.add.iter().chain(&s.bench) {
                    let found = nodes.iter().any(|n| m.parts.is_match(&n.name));
                    assert!(found, "{} {}: nothing is {:?}", c.section, i + 1, m.parts);
                }
            }
        }
    }

    #[test]
    fn a_step_is_written_from_one() {
        let ids = StepId::all();
        assert_eq!(ids[0].to_string(), "1-1");
        assert_eq!(ids[CHAPTERS[0].steps.len()].to_string(), "2-1");
    }

    #[test]
    fn the_finished_desk_has_every_part() {
        let nodes = nodes();
        let last = StepId::all()
            .into_iter()
            .find(|id| id.chapter == CHAPTERS.len() - 1)
            .unwrap();
        let done = stage(&nodes, last).standing;
        let left = nodes
            .iter()
            .filter(|n| !done.contains(&n.name) && !n.name.starts_with("Other levers"));
        assert_eq!(left.count(), 0);
    }
}
