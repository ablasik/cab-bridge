//! Operates the real window from the terminal, in debug builds only: `CABBRIDGE_DRIVE=1` and one command for each line of
//! the standard input. Every command answers with one or more lines, the last one starts with `ok` or `no`.
//!
//! ```text
//! list                      everything with a name: its role, place, name and state
//! click Settings            the thing with this name, "click 2 Open" the second one from the top
//! at 640 300                a click at a place, in points
//! drag 640 300 700 320      the pointer pressed all the way
//! scroll 640 300 -200       the wheel over a place
//! type some text
//! key Escape                also with modifiers: "key Command+S"
//! size 1024 600
//! shot /tmp/page.png
//! quit                      like the button of the window, with its question
//! ```

use std::collections::VecDeque;
use std::io::{BufRead as _, Write as _};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::icon_data::IconDataExt as _;
use egui::{
    Context, Event, FullOutput, Key, Modifiers, MouseWheelUnit, Plugin, PointerButton, Pos2,
    RawInput, Rect, TouchPhase, Vec2, ViewportCommand, pos2, vec2,
};

use crate::number::narrow;

/// The window gets this long to answer a command: its dialogs fade in.
const SETTLE: Duration = Duration::from_millis(300);

/// Listens on the standard input when the variable is set.
pub fn install(ctx: &Context) {
    if std::env::var_os("CABBRIDGE_DRIVE").is_none() {
        return;
    }
    let (send, lines) = channel();
    let wake = ctx.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                return;
            }
            wake.request_repaint();
        }
    });
    let (answer, answers) = channel::<String>();
    std::thread::spawn(move || {
        for line in answers {
            let mut out = std::io::stdout().lock();
            if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
                return;
            }
        }
    });
    ctx.enable_accesskit();
    ctx.add_plugin(Drive::new(lines, answer, SETTLE));
}

/// Something in the window with a name.
struct Thing {
    role: String,
    name: String,
    place: Rect,
    state: String,
}

struct Drive {
    lines: Mutex<Receiver<String>>,
    answer: Sender<String>,
    things: Vec<Thing>,
    /// What is still to be done, a pass for each.
    steps: VecDeque<Vec<Event>>,
    /// Said when the last step is done.
    last: Option<String>,
    ready: Option<Instant>,
    settle: Duration,
}

impl Drive {
    const fn new(lines: Receiver<String>, answer: Sender<String>, settle: Duration) -> Self {
        Self {
            lines: Mutex::new(lines),
            answer,
            things: Vec::new(),
            steps: VecDeque::new(),
            last: None,
            ready: None,
            settle,
        }
    }

    fn say(&self, line: String) {
        // Nobody listens any more: the window is closing.
        let _closed = self.answer.send(line);
    }

    fn press(&mut self, from: Pos2, to: Pos2) {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        // One pass to notice the pointer, as with a hand.
        self.steps.push_back(vec![Event::PointerMoved(from)]);
        self.steps.push_back(vec![button(from, true)]);
        if from != to {
            for part in [0.25, 0.5, 0.75, 1.0] {
                let at = from.lerp(to, part);
                self.steps.push_back(vec![Event::PointerMoved(at)]);
            }
        }
        self.steps.push_back(vec![button(to, false)]);
    }

    /// The name, with the number of the one that is meant before it.
    fn find(&self, words: &str) -> Option<&Thing> {
        let named = |name: &str, nth: usize| {
            let mut all: Vec<_> = self.things.iter().filter(|t| t.name == name).collect();
            // A text beside a control has the same name, and is not the one to click.
            let text = |t: &Thing| ["Label", "TextRun"].contains(&t.role.as_str());
            all.sort_by(|a, b| {
                let place = a.place.top().total_cmp(&b.place.top());
                text(a).cmp(&text(b)).then(place)
            });
            all.get(nth).copied()
        };
        let numbered = || {
            let (nth, name) = words.split_once(' ')?;
            named(name, nth.parse::<usize>().ok()?.checked_sub(1)?)
        };
        named(words, 0).or_else(numbered)
    }

    /// Starts a command. None when it is not understood or there is nothing with that name.
    fn start(&mut self, ctx: &Context, line: &str) -> Option<String> {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let numbers: Vec<f32> = rest.split(' ').filter_map(|n| n.parse().ok()).collect();
        match (word, numbers.as_slice()) {
            ("list", _) => {
                for t in self.things.iter().filter(|t| t.role != "TextRun") {
                    let [x, y] = [t.place.center().x, t.place.center().y];
                    let place = format!("{x:.0} {y:.0}");
                    self.say(format!("{} [{place}] {}{}", t.role, t.name, t.state));
                }
            }
            ("click", _) => {
                let at = self.find(rest)?.place.center();
                self.press(at, at);
            }
            ("at", &[x, y]) => self.press(pos2(x, y), pos2(x, y)),
            ("drag", &[x, y, to_x, to_y]) => self.press(pos2(x, y), pos2(to_x, to_y)),
            ("scroll", &[x, y, way]) => {
                self.steps.push_back(vec![Event::PointerMoved(pos2(x, y))]);
                self.steps.push_back(vec![Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0.0, way),
                    phase: TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: Modifiers::NONE,
                }]);
            }
            ("type", _) => self.steps.push_back(vec![Event::Text(rest.to_owned())]),
            ("key", _) => {
                let (modifiers, name) = rest.rsplit_once('+').unwrap_or(("", rest));
                let modifiers = match modifiers {
                    "" => Modifiers::NONE,
                    "Command" => Modifiers::COMMAND,
                    "Shift" => Modifiers::SHIFT,
                    _ => return None,
                };
                let key = Key::from_name(name)?;
                for pressed in [true, false] {
                    self.steps.push_back(vec![Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    }]);
                }
            }
            ("size", &[x, y]) => {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(x, y)));
            }
            ("shot", _) => {
                let (file, answer) = (rest.to_owned(), self.answer.clone());
                let wake = ctx.clone();
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(
                    move |image| {
                        let said = save(&image, &file).unwrap_or_else(|e| format!("no {e}"));
                        let _closed = answer.send(said);
                        wake.request_repaint();
                    },
                )));
                return Some(String::new());
            }
            ("quit", _) => ctx.send_viewport_cmd(ViewportCommand::Close),
            _ => return None,
        }
        Some(format!("ok {line}"))
    }
}

fn save(image: &Arc<egui::ColorImage>, file: &str) -> Result<String, String> {
    let picture = egui::IconData {
        rgba: image.as_raw().to_vec(),
        width: u32::try_from(image.width()).map_err(|e| e.to_string())?,
        height: u32::try_from(image.height()).map_err(|e| e.to_string())?,
    };
    std::fs::write(file, picture.to_png_bytes()?).map_err(|e| e.to_string())?;
    Ok(format!("ok shot {file}"))
}

impl Plugin for Drive {
    fn debug_name(&self) -> &'static str {
        "drive"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        // The hand on the real mouse has no part in this, and another window may be in front.
        input.events.clear();
        input.focused = true;
        if self.steps.is_empty() && self.ready.is_some_and(|at| Instant::now() < at) {
            return ctx.request_repaint();
        }
        if self.steps.is_empty() {
            if let Some(done) = self.last.take().filter(|d| !d.is_empty()) {
                self.say(done);
            }
            let line = self.lines.get_mut().ok().and_then(|l| l.try_recv().ok());
            if let Some(line) = line {
                self.last = self.start(ctx, &line);
                self.ready = Some(Instant::now() + self.settle);
                if self.last.is_none() {
                    self.say(format!("no {line}"));
                }
                ctx.request_repaint();
            }
        }
        if let Some(events) = self.steps.pop_front() {
            input.events = events;
            self.ready = Some(Instant::now() + self.settle);
            ctx.request_repaint();
        }
    }

    fn output_hook(&mut self, _ctx: &Context, output: &mut FullOutput) {
        let Some(update) = &output.platform_output.accesskit_update else {
            return;
        };
        self.things.clear();
        for (_, node) in &update.nodes {
            let (Some(name), Some(at)) = (node.label().or_else(|| node.value()), node.bounds())
            else {
                continue;
            };
            let mut state = String::new();
            if node.is_disabled() {
                state += " (off)";
            }
            if node.is_selected() == Some(true) {
                state += " (selected)";
            }
            if let Some(on) = node.toggled() {
                state = format!("{state} ({on:?})");
            }
            self.things.push(Thing {
                role: format!("{:?}", node.role()),
                name: name.to_owned(),
                place: Rect::from_x_y_ranges(
                    narrow(at.x0)..=narrow(at.x1),
                    narrow(at.y0)..=narrow(at.y1),
                ),
                state,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Page;
    use crate::testing::{Language, window};

    #[test]
    fn a_line_operates_the_window() {
        let mut window = window(Language::English, Page::Desk);
        let (lines, from) = channel();
        let (answer, answers) = channel();
        window
            .ctx
            .add_plugin(Drive::new(from, answer, Duration::ZERO));
        window.run();
        for line in ["click Settings", "click 1 Service", "click Nothing like it"] {
            lines.send(line.to_owned()).unwrap();
            window.run();
            window.run();
        }
        assert_eq!(window.state().nav.page, Page::Service);
        let said: Vec<_> = answers.try_iter().collect();
        assert_eq!(
            said,
            [
                "ok click Settings",
                "ok click 1 Service",
                "no click Nothing like it"
            ]
        );
    }
}
