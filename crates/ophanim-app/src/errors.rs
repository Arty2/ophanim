//! What went wrong: the latest warnings and errors, kept in memory for Debug, and a report
//! of a crash as it happens, for the next start.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

use ophanim_core::crash::{Report, write};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::{Context, Layer, SubscriberExt as _};
use tracing_subscriber::util::SubscriberInitExt as _;

const KEEP: usize = 50;

static RECENT: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static START: OnceLock<Instant> = OnceLock::new();

/// A tracing layer that keeps warnings and errors.
struct Recent;

impl<S: Subscriber> Layer<S> for Recent {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let level = *event.metadata().level();
        if level > Level::WARN {
            return;
        }
        let mut text = Text(String::new());
        event.record(&mut text);
        let secs = START.get().map_or(0.0, |s| s.elapsed().as_secs_f64());
        let line = format!(
            "+{secs:.1}s {level} {}: {}",
            event.metadata().target(),
            text.0.trim()
        );
        let mut recent = RECENT.lock().unwrap_or_else(PoisonError::into_inner);
        if recent.len() == KEEP {
            recent.pop_front();
        }
        recent.push_back(line);
    }
}

/// The message plus any other fields, `key=value`.
struct Text(String);

impl Visit for Text {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.0, "{value:?} ");
        } else if !field.name().starts_with("log.") {
            let _ = write!(self.0, "{}={value:?} ", field.name());
        }
    }
}

/// The latest warnings and errors, oldest first.
pub fn recent() -> Vec<String> {
    let recent = RECENT.lock().unwrap_or_else(PoisonError::into_inner);
    recent.iter().cloned().collect()
}

/// Starts keeping warnings and errors, and writing them to the console.
pub fn start_logging() {
    START.get_or_init(Instant::now);
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn,ophanim=info".into());
    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .with(Recent)
        .init();
}

/// Writes a report to the folder `logs` when something panics or, on Windows, crashes.
pub fn report_crashes(logs: PathBuf) {
    ophanim_win::crash::install(logs.clone(), ophanim_core::VERSION);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let said = info.payload();
        let what = said
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| said.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(no message)".to_owned());
        let report = Report {
            kind: "panic",
            what,
            at: info
                .location()
                .map_or_else(|| "unknown".to_owned(), ToString::to_string),
            thread: std::thread::current()
                .name()
                .unwrap_or("unnamed")
                .to_owned(),
            version: ophanim_core::VERSION.to_owned(),
            windows_build: ophanim_win::os::windows_build(),
            exe_base: ophanim_win::crash::exe_base(),
            backtrace: std::backtrace::Backtrace::force_capture().to_string(),
        };
        // There's nobody left to tell if this fails.
        let _ = write(&logs, &report);
        before(info);
    }));
}
