//! The data folder, and how the last run ended.
//!
//! In it: `settings.json`, `session.json` with `pictures`, `running.txt`, and crash reports
//! in `logs`. The first copy of Ophanim to run holds `running.txt` locked: only it keeps the
//! session, and finding the file with something in it but no lock means that the last run
//! didn't end as it should.

use std::fs::File;
use std::io::{Read as _, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ophanim_core::crash;

const RUNNING: &str = "running.txt";
const LOGS: &str = "logs";
/// A crash this soon after starting may come from what was on the canvas: it isn't put
/// back the next time.
pub const AT_START: Duration = Duration::from_secs(15);
/// In `running.txt` once a run got past that.
const STEADY: &str = "steady";
/// So many runs in a row that were cut short before that are taken for crashes too: they may
/// have hung.
const TOO_MANY: u32 = 2;

/// `%LOCALAPPDATA%\Ophanim`, or what comes closest elsewhere.
pub fn folder() -> Option<PathBuf> {
    let from = |name: &str| {
        let folder = PathBuf::from(std::env::var_os(name)?);
        folder.is_absolute().then_some(folder)
    };
    if cfg!(windows) {
        return Some(from("LOCALAPPDATA")?.join("Ophanim"));
    }
    let data = from("XDG_DATA_HOME").or_else(|| Some(from("HOME")?.join(".local/share")))?;
    Some(data.join("ophanim"))
}

pub fn logs(folder: &Path) -> PathBuf {
    folder.join(LOGS)
}

/// How the last run ended, as far as it's known.
#[derive(Debug, Default)]
pub struct LastRun {
    /// It didn't close normally.
    pub cut_short: bool,
    /// It went down at its start, or the last few were cut short there.
    pub at_start: bool,
    /// How many in a row were cut short at their start.
    early: u32,
    /// What it, or a part of it, went down with.
    pub report: Option<String>,
    /// The last report from before that, if there's none.
    pub older: Option<String>,
}

impl LastRun {
    /// Whether it crashed, rather than was ended (as when Windows shuts down).
    pub fn crashed(&self) -> bool {
        self.cut_short && self.report.is_some()
    }
}

/// Held while this copy is the one that keeps the session.
#[derive(Debug)]
pub struct Running {
    file: File,
}

impl Running {
    /// Takes the place of the first copy, with how the last run ended; `None` if another
    /// copy has it, or the folder can't be written to.
    pub fn start(folder: &Path) -> Option<(Self, LastRun)> {
        let (mut running, was) = Self::take(folder)?;
        let last = LastRun::find(&logs(folder), &was);
        running
            .mark(if last.at_start { 0 } else { last.early })
            .ok()?;
        Some((running, last))
    }

    /// Takes it back after [`Self::end`].
    pub fn again(folder: &Path) -> Option<Self> {
        let (mut running, _) = Self::take(folder)?;
        running.mark(0).ok()?;
        Some(running)
    }

    fn take(folder: &Path) -> Option<(Self, String)> {
        let mut options = File::options();
        options.read(true).write(true).create(true).truncate(false);
        let opened =
            std::fs::create_dir_all(folder).and_then(|()| options.open(folder.join(RUNNING)));
        let mut file = match opened {
            Ok(file) => file,
            Err(e) => {
                tracing::warn!("the data folder can't be used: {e}");
                return None;
            }
        };
        if file.try_lock().is_err() {
            return None;
        }
        let mut was = String::new();
        file.read_to_string(&mut was).ok()?;
        Some((Self { file }, was))
    }

    fn mark(&mut self, early: u32) -> std::io::Result<()> {
        self.file.set_len(0)?;
        self.file.rewind()?;
        writeln!(self.file, "{} {} {early}", now(), std::process::id())?;
        self.file.flush()
    }

    /// This run got past its start.
    pub fn steady(&mut self) {
        if let Err(e) = writeln!(self.file, "{STEADY}") {
            tracing::warn!("noting that this run is steady: {e}");
        }
    }

    /// This run ends as it should. The next copy can take over from here.
    pub fn end(self) {
        if let Err(e) = self.file.set_len(0) {
            tracing::warn!("noting the end of this run: {e}");
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl LastRun {
    /// `was` is what the last run left in `running.txt`: when it started, its process, how
    /// many before it were cut short at their start, and whether it got past its own.
    fn find(logs: &Path, was: &str) -> Self {
        let mut was = was.split_whitespace();
        let since: Option<u64> = was.next().and_then(|t| t.parse().ok());
        let pid: Option<u32> = was.next().and_then(|t| t.parse().ok());
        let early: u32 = was.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        let was_early = since.is_some() && was.next() != Some(STEADY);
        let mut names = names(logs);
        for old in crash::to_prune(&names) {
            let _ = std::fs::remove_file(logs.join(old));
        }
        let mut new = crash::unseen(&names);
        if let (Some(since), true) = (since, new.is_empty())
            && let Some(name) = from_windows(logs, since, pid)
        {
            new.push(name);
        }
        let mut last = Self {
            cut_short: since.is_some(),
            early: if was_early {
                early.saturating_add(1)
            } else {
                0
            },
            ..Self::default()
        };
        if let Some(name) = new.last() {
            last.report = std::fs::read_to_string(logs.join(name)).ok();
        } else {
            names.sort_by(|a, b| crash::written_order(a).cmp(&crash::written_order(b)));
            let newest = names.iter().rfind(|n| n.starts_with(crash::PREFIX));
            last.older = newest.and_then(|n| std::fs::read_to_string(logs.join(n)).ok());
        }
        last.at_start = was_early && (last.crashed() || last.early >= TOO_MANY);
        for name in &new {
            let _ = std::fs::rename(logs.join(name), logs.join(crash::seen_name(name)));
        }
        last
    }
}

fn names(logs: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(logs).into_iter().flatten().flatten();
    entries
        .filter_map(|e| e.file_name().into_string().ok())
        .collect()
}

/// A report from Windows' own record, for a crash Ophanim couldn't report itself.
fn from_windows(logs: &Path, since: u64, pid: Option<u32>) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let exe = exe.file_name()?.to_str()?;
    let record = ophanim_win::crash::windows_records_since(since)
        .iter()
        .filter_map(|xml| crash::parse_event(xml))
        // That run's process, not another copy's.
        .find(|r| {
            r.app.eq_ignore_ascii_case(exe) && (r.pid.is_none() || pid.is_none() || r.pid == pid)
        })?;
    let build = ophanim_win::os::windows_build();
    let report = crash::from_windows(&record, ophanim_core::VERSION, build);
    let path = crash::save(logs, now(), &crash::render(&report)).ok()?;
    Some(path.file_name()?.to_str()?.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_cut_short_is_told_from_one_that_ended() {
        let folder = std::env::temp_dir().join(format!("ophanim-data-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (first, last) = Running::start(&folder).unwrap();
        assert!(!last.cut_short && last.report.is_none());
        assert!(Running::start(&folder).is_none(), "another copy has it");
        first.end();
        let (second, last) = Running::start(&folder).unwrap();
        assert!(!last.cut_short);
        // As when it goes down: let go of, but not ended.
        crash::save(&logs(&folder), now(), "Ophanim crashed: panic: oh\n").unwrap();
        drop(second);
        let (third, last) = Running::start(&folder).unwrap();
        assert!(last.crashed() && last.at_start);
        assert_eq!(crash::summary(&last.report.unwrap()), "panic: oh");
        // Told once, still there to look at.
        third.end();
        let (mut fourth, last) = Running::start(&folder).unwrap();
        assert!(!last.cut_short && last.report.is_none() && last.older.is_some());
        fourth.steady();
        crash::save(&logs(&folder), now() + 1, "Ophanim crashed: panic: oh\n").unwrap();
        drop(fourth);
        let (_, last) = Running::start(&folder).unwrap();
        assert!(last.crashed() && !last.at_start);

        // Hung at the start, twice: no report, but no third time.
        let (_, last) = Running::start(&folder).unwrap();
        assert!(last.cut_short && !last.at_start);
        let (_, last) = Running::start(&folder).unwrap();
        assert!(last.cut_short && last.at_start);
        let (_, last) = Running::start(&folder).unwrap();
        assert!(!last.at_start);
        let _ = std::fs::remove_dir_all(folder);
    }
}
