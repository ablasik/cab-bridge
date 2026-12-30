//! What happened: a log file for each day, the last events for the window, and a report for help.
//!
//! An event can carry its `cause`, and in `shown` the words the driver saw.

mod report;

use std::cell::Cell;
use std::collections::VecDeque;
use std::fmt::{self, Debug};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use jiff::ZonedDateTime;
use tracing::field::{Field, Visit};
use tracing::{Level, Metadata, Subscriber};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::layer::{Context, SubscriberExt as _};
use tracing_subscriber::util::SubscriberInitExt as _;

pub use report::Section;

/// Events kept for the window.
const KEPT: usize = 500;
/// Days kept on the disk.
const DAYS: usize = 7;
const PREFIX: &str = "cab-bridge";
const SUFFIX: &str = "log";
/// Written by a panic, read and deleted by the next start.
const CRASH: &str = "crash.txt";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EventId(u64);

#[derive(Clone, Debug)]
pub struct Event {
    pub id: EventId,
    /// The time of the last one, when it came several times in a row.
    pub time: ZonedDateTime,
    pub times: u32,
    pub level: Level,
    /// The part of the program it comes from.
    pub source: String,
    pub text: String,
    pub shown: Option<String>,
    pub cause: Option<String>,
}

thread_local! {
    static LAST: Cell<Option<EventId>> = const { Cell::new(None) };
}

/// The last event of this thread that was kept, to lead from a message to it.
pub fn last_event() -> Option<EventId> {
    LAST.get()
}

/// The last events. Every copy is the same log.
#[derive(Clone, Default)]
pub struct Log {
    events: Arc<Mutex<VecDeque<Event>>>,
    /// Where the files are. None in a test.
    folder: Option<PathBuf>,
}

impl Log {
    /// The oldest first.
    pub fn events(&self) -> Vec<Event> {
        self.lock().iter().cloned().collect()
    }

    /// Takes the events of this thread until the guard drops, for a test.
    pub fn listen(&self) -> tracing::subscriber::DefaultGuard {
        // With a single listener an event that another thread meets first is off for good, also here. So there are two.
        let deaf = tracing_subscriber::registry().with(filter());
        let _set_before = tracing::subscriber::set_global_default(deaf);
        let all = tracing_subscriber::registry()
            .with(filter())
            .with(self.clone());
        tracing::subscriber::set_default(all)
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<Event>> {
        self.events
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn keep(&self, level: Level, found: Found) {
        let mut events = self.lock();
        if let Some(last) = events.back_mut()
            && (last.level, &last.source, &last.text) == (level, &found.source, &found.text)
            && (&last.shown, &last.cause) == (&found.shown, &found.cause)
        {
            last.times += 1;
            last.time = ZonedDateTime::now();
            LAST.set(Some(last.id));
            return;
        }
        let id = EventId(events.back().map_or(0, |last| last.id.0 + 1));
        if events.len() == KEPT {
            events.pop_front();
        }
        let Found {
            source,
            text,
            shown,
            cause,
        } = found;
        events.push_back(Event {
            id,
            time: ZonedDateTime::now(),
            times: 1,
            level,
            source,
            text,
            shown,
            cause,
        });
        LAST.set(Some(id));
    }
}

/// What an event says. Its other fields are in the file only.
#[derive(Default)]
struct Found {
    source: String,
    text: String,
    shown: Option<String>,
    cause: Option<String>,
}

impl Visit for Found {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let value = format!("{value:?}");
        match field.name() {
            "message" => self.text = value,
            "shown" => self.shown = Some(value),
            "cause" => self.cause = Some(value).filter(|c| !c.is_empty()),
            _ => {}
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        // A record of the `log` crate has its own source in a field.
        if field.name() == "log.target" {
            self.source = value.into();
        } else {
            self.record_debug(field, &format_args!("{value}"));
        }
    }
}

impl<S: Subscriber> Layer<S> for Log {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        let about: &Metadata<'_> = event.metadata();
        let mut found = Found {
            source: about.target().into(),
            ..Found::default()
        };
        event.record(&mut found);
        self.keep(*about.level(), found);
    }
}

fn clock(to: &mut Writer<'_>) -> fmt::Result {
    let now = ZonedDateTime::now();
    write!(to, "{}", now.strftime("%Y-%m-%d %H:%M:%S%.3f%:z"))
}

/// What is worth keeping: everything of this app, and the warnings of the libraries.
fn filter() -> Targets {
    Targets::new()
        .with_default(LevelFilter::WARN)
        .with_target("cab_bridge", LevelFilter::INFO)
}

pub struct Started {
    pub log: Log,
    /// Tells of an internal error of the last run.
    pub crash: Option<EventId>,
}

/// Once at the start. Without a file the log still goes to the window.
pub fn start(folder: &Path) -> Started {
    let log = Log {
        folder: Some(folder.into()),
        ..Log::default()
    };
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(PREFIX)
        .filename_suffix(SUFFIX)
        .max_log_files(DAYS)
        .build(folder);
    let (file, failed) = match file {
        Ok(file) => (Some(file), None),
        Err(e) => (None, Some(e)),
    };
    let lines = file.map(|file| {
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_timer(clock as fn(&mut Writer<'_>) -> fmt::Result)
            .with_writer(file)
    });
    tracing_subscriber::registry()
        .with(filter())
        .with(lines)
        .with(log.clone())
        .init();
    if let Some(e) = failed {
        tracing::error!(cause = %e, "The log file cannot be written");
    }
    let crash = last_crash(folder);
    note_crashes(folder.join(CRASH));
    Started { log, crash }
}

/// A panic goes to the log, and to a note for the next start.
fn note_crashes(note: std::path::PathBuf) {
    std::panic::set_hook(Box::new(move |panic| {
        let trace = std::backtrace::Backtrace::force_capture();
        tracing::error!(cause = %panic, %trace, "Internal error");
        // Nothing is left to do when that fails too.
        drop(std::fs::write(&note, panic.to_string()));
    }));
}

fn last_crash(folder: &Path) -> Option<EventId> {
    let file = folder.join(CRASH);
    let panic = std::fs::read_to_string(&file).ok()?;
    tracing::error!(cause = %panic, "The last run had an internal error");
    let event = last_event();
    if let Err(e) = std::fs::remove_file(file) {
        tracing::warn!(cause = %e, "The note about the last run could not be removed");
    }
    event
}

#[cfg(test)]
mod tests {
    use super::*;

    fn logged(act: impl FnOnce()) -> Vec<Event> {
        let log = Log::default();
        let guard = log.listen();
        act();
        drop(guard);
        log.events()
    }

    #[test]
    fn an_event_keeps_its_cause_and_a_repeated_one_is_counted() {
        let events = logged(|| {
            for _ in 0..3 {
                tracing::warn!(cause = %"no data", shown = "Brak danych", other = 1, "Lost");
            }
            tracing::info!(cause = "", "Found");
        });
        let [lost, found] = events.as_slice() else {
            panic!("{events:?}");
        };
        assert_eq!((lost.text.as_str(), lost.times), ("Lost", 3));
        assert_eq!(lost.cause.as_deref(), Some("no data"));
        assert_eq!(lost.shown.as_deref(), Some("Brak danych"));
        assert_eq!((found.level, &found.cause), (Level::INFO, &None));
    }

    #[test]
    fn a_library_is_heard_from_warnings_on() {
        let events = logged(|| {
            tracing::info!(target: "wgpu_core", "of a library");
            tracing::warn!(target: "wgpu_core", "of a library");
        });
        let [library] = events.as_slice() else {
            panic!("{events:?}");
        };
        assert_eq!(library.source, "wgpu_core");
        assert_eq!(last_event(), Some(library.id));
    }

    #[test]
    fn only_the_last_events_are_kept_and_their_numbers_go_on() {
        let events = logged(|| {
            for n in 0..KEPT + 10 {
                tracing::warn!("event {n}");
            }
        });
        assert_eq!(events.len(), KEPT);
        assert_eq!(events[0].id, EventId(10));
        assert_eq!(events[0].text, "event 10");
    }

    #[test]
    fn a_crash_is_told_once() {
        let folder = std::env::temp_dir().join(format!("cabbridge-crash-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(last_crash(&folder), None);
        std::fs::write(folder.join(CRASH), "at main.rs:1").unwrap();
        let events = logged(|| assert!(last_crash(&folder).is_some()));
        assert_eq!(events[0].cause.as_deref(), Some("at main.rs:1"));
        assert_eq!(last_crash(&folder), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
