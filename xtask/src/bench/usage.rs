//! What a browser takes from the machine, with all its processes.

use crate::failure::{Failure, Result, output};
use std::collections::BTreeSet;
use std::env::consts;
use std::fs;
use std::ops::Sub;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

/// Linux counts the work of processes in these, whatever its own clock.
const TICK: Duration = Duration::from_millis(10);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Process {
    id: u32,
    parent: u32,
    /// In bytes. On Linux, what several processes share is divided between them.
    memory: u64,
    /// Time spent on a processor since the beginning.
    work: Duration,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Usage {
    pub(super) memory: u64,
    pub(super) work: Duration,
}

impl Sub for Usage {
    type Output = Duration;

    /// The work done between two moments.
    fn sub(self, before: Self) -> Duration {
        self.work.saturating_sub(before.work)
    }
}

/// What a process and those it started use now.
pub(super) fn of(program: u32) -> Result<Usage> {
    let processes = match consts::OS {
        "linux" => from_directory(Path::new("/proc"))?,
        _ => from_ps()?,
    };
    Ok(sum(&processes, program))
}

fn sum(processes: &[Process], root: u32) -> Usage {
    let mut family = BTreeSet::from([root]);
    loop {
        let known = family.len();
        let children = processes.iter().filter(|it| family.contains(&it.parent));
        let children: Vec<u32> = children.map(|it| it.id).collect();
        family.extend(children);
        if family.len() == known {
            break;
        }
    }
    let of_family = processes.iter().filter(|it| family.contains(&it.id));
    of_family.fold(Usage::default(), |usage, process| Usage {
        memory: usage.memory + process.memory,
        work: usage.work + process.work,
    })
}

fn from_directory(directory: &Path) -> Result<Vec<Process>> {
    let entries = fs::read_dir(directory).map_err(Failure::at(directory))?;
    // A process may end while it is looked at: it then counts for nothing.
    let processes = entries.flatten().filter_map(|entry| {
        let id = entry.file_name().to_str()?.parse().ok()?;
        let read = |name: &str| fs::read_to_string(entry.path().join(name)).ok();
        let (parent, work) = stat(&read("stat")?)?;
        let memory = proportional(&read("smaps_rollup")?)?;
        Some(Process {
            id,
            parent,
            memory,
            work,
        })
    });
    Ok(processes.collect())
}

/// The parent and the work in `/proc/<id>/stat`. The name, between parentheses, may hold anything.
fn stat(text: &str) -> Option<(u32, Duration)> {
    let (_, fields) = text.rsplit_once(')')?;
    let fields: Vec<&str> = fields.split_whitespace().collect();
    let ticks = |index: usize| fields.get(index)?.parse::<u32>().ok();
    Some((
        fields.get(1)?.parse().ok()?,
        TICK * (ticks(11)? + ticks(12)?),
    ))
}

/// The proportional size in `/proc/<id>/smaps_rollup`, in bytes.
fn proportional(text: &str) -> Option<u64> {
    let line = text.lines().find_map(|line| line.strip_prefix("Pss:"))?;
    let kilobytes: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kilobytes * 1024)
}

fn from_ps() -> Result<Vec<Process>> {
    let mut ps = Command::new("ps");
    let text = output(ps.args(["-axo", "pid=,ppid=,rss=,time="]))?;
    let text = String::from_utf8_lossy(&text);
    Ok(text.lines().filter_map(from_line).collect())
}

/// A line of `ps`, whose times look like `1:02.50` or `3:01:02`.
fn from_line(line: &str) -> Option<Process> {
    let mut fields = line.split_whitespace();
    let mut number = || fields.next()?.parse::<u32>().ok();
    let (id, parent, kilobytes) = (number()?, number()?, number()?);
    let parts = fields.next()?.split(':');
    let seconds = parts.map(|part| part.parse::<f64>().ok());
    let seconds = seconds.reduce(|above, part| Some(above? * 60.0 + part?))??;
    Some(Process {
        id,
        parent,
        memory: u64::from(kilobytes) * 1024,
        work: Duration::try_from_secs_f64(seconds).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(id: u32, parent: u32) -> Process {
        Process {
            id,
            parent,
            memory: 100,
            work: Duration::from_secs(1),
        }
    }

    #[test]
    fn a_browser_answers_for_all_the_processes_it_started() {
        // A page is started by a helper, whose line may come after its own.
        let processes = [
            process(30, 20),
            process(20, 10),
            process(10, 1),
            process(40, 1),
        ];
        let usage = sum(&processes, 10);
        assert_eq!((usage.memory, usage.work), (300, Duration::from_secs(3)));
    }

    #[test]
    fn the_name_of_a_process_does_not_confuse_its_figures() {
        let text = "42 (a) R 1 (b) S 7 42 42 0 -1 4194560 1 2 3 4 150 50 0 0 20 0 30 0 99";
        assert_eq!(stat(text), Some((7, Duration::from_secs(2))));
        assert_eq!(stat("42 (cut"), None);
    }

    #[test]
    fn memory_shared_by_several_is_counted_once() {
        let text = "5500-7ffe ---p 00000000 00:00 0 [rollup]\nRss:  900 kB\nPss:   300 kB\nPss_Dirty: 1 kB";
        assert_eq!(proportional(text), Some(300 * 1024));
    }

    #[test]
    fn lines_of_macos_are_read() {
        let read = from_line("  501   1  2048   1:02.50").unwrap();
        assert_eq!((read.id, read.parent, read.memory), (501, 1, 2048 * 1024));
        assert_eq!(read.work, Duration::from_millis(62_500));
        assert_eq!(from_line("PID PPID"), None);
    }
}
