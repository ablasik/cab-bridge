//! Can every part be taken out without pulling at a cable? Each part moves to the place where its plugs can be reached. The
//! straight way from the last fixed point of the cable to the moved plug must leave some of the free length. Fixed
//! points: the plug at the other end, or the bridge the cable is tied to.

use schemars::JsonSchema;
use serde::Deserialize;

use super::cables::{Route, route};
use super::frame::V3;
use super::input::Inputs;
use super::way::{long, minus};
use crate::Done;

/// service.json
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    /// Length to keep spare, mm.
    spare: f64,
    jobs: Vec<Job>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Job {
    /// What is done.
    what: String,
    cables: Vec<String>,
    /// Which plug of the cables goes along.
    moves: Moves,
    /// First turned, then moved.
    turn: Option<Turn>,
    #[serde(rename = "move", default)]
    by: V3,
    /// An edge along x that the cable has to go round.
    edge: Option<Line>,
    /// Where the cable is tied to the desk.
    tied: Option<V3>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Moves {
    Start,
    End,
}

/// About an edge along x, which lifts the front.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Turn {
    degrees: f64,
    about: Line,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Line {
    y: f64,
    z: f64,
}

impl Job {
    fn moved(&self, p: V3) -> V3 {
        let [x, mut y, mut z] = p;
        if let Some(turn) = &self.turn {
            let (s, c) = turn.degrees.to_radians().sin_cos();
            let (u, v) = (y - turn.about.y, z - turn.about.z);
            y = turn.about.y + u * c + v * s;
            z = turn.about.z - u * s + v * c;
        }
        [x + self.by[0], y + self.by[1], z + self.by[2]]
    }
}

pub fn run(inputs: &Inputs) -> Done {
    let file: File = inputs.read("service")?;
    let mut short = 0;
    let each = file.jobs.iter();
    for (job, name) in each.flat_map(|j| j.cables.iter().map(move |c| (j, c))) {
        let Route { way, start, end } = route(inputs, name)?;
        let (plug, other) = match job.moves {
            Moves::Start => (start, end),
            Moves::End => (end, start),
        };
        let to = job.moved(plug);
        let (mut from, mut free) = (other, way.length());
        if let Some(tied) = job.tied {
            let steps = (0..400).map(|i| way.length() * f64::from(i) / 399.0);
            let far = |d: &f64| long(minus(way.at(*d), tied));
            let nearest = steps.min_by(|a, b| far(a).total_cmp(&far(b)));
            let nearest = nearest.ok_or("no way")?;
            from = way.at(nearest);
            free = match job.moves {
                Moves::Start => nearest,
                Moves::End => free - nearest,
            };
        }
        let straight = long(minus(to, from));
        let round = job.edge.as_ref().and_then(|edge| {
            let x = |k: i32| to[0] + (from[0] - to[0]) * f64::from(k) / 10.0;
            let over = (0..=10).map(|k| [x(k), edge.y, edge.z]);
            let ways = over.map(|v| long(minus(to, v)) + long(minus(v, from)));
            ways.min_by(f64::total_cmp)
        });
        let need = round.unwrap_or(straight) + file.spare;
        let fits = need <= free;
        short += u32::from(!fits);
        let said = if fits { "ok       " } else { "TOO SHORT" };
        println!(
            "{said} {}: {name}, free {free:.0} mm, needs {need:.0} mm",
            job.what
        );
    }
    if short == 0 {
        Ok(())
    } else {
        Err(format!("{short} cables are too short").into())
    }
}

#[cfg(test)]
mod tests {
    use super::Inputs;

    #[test]
    fn every_part_comes_out_without_pulling_at_a_cable() {
        super::run(&Inputs::default()).unwrap();
    }
}
