//! What runs on the machine, as a list a person can read: the programs with a window,
//! and what works in the background, each with what it takes of processor and memory.

use std::collections::{HashMap, HashSet};
use std::path::Path;

/// One process as /proc tells it.
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    /// Processor time so far, in ticks of a hundredth of a second.
    pub ticks: u64,
    /// Memory it holds, in bytes.
    pub memory: u64,
}

/// `/proc/<pid>/stat`: `pid (name) state parent … utime stime …`. The name may hold
/// spaces and brackets itself, so it ends at the last bracket.
pub fn parse_stat(stat: &str) -> Option<(String, u32, u64)> {
    let (open, close) = (stat.find('(')?, stat.rfind(')')?);
    let name = stat.get(open + 1..close)?.to_string();
    let rest: Vec<&str> = stat.get(close + 1..)?.split_whitespace().collect();
    // after the name: state, parent, …; the times are the 12th and 13th from there
    let parent = rest.get(1)?.parse().ok()?;
    let user: u64 = rest.get(11)?.parse().ok()?;
    let system: u64 = rest.get(12)?.parse().ok()?;
    Some((name, parent, user + system))
}

/// Every process of the user `uid` under `root` (`/proc`). Kernel threads, which hold no
/// memory, are left out.
pub fn processes_in(root: &Path, uid: u32) -> Vec<Process> {
    use std::os::unix::fs::MetadataExt;
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
            let dir = entry.path();
            if std::fs::metadata(&dir).ok()?.uid() != uid {
                return None;
            }
            let (name, parent, ticks) = parse_stat(&std::fs::read_to_string(dir.join("stat")).ok()?)?;
            let pages: u64 = std::fs::read_to_string(dir.join("statm"))
                .ok()?
                .split_whitespace()
                .nth(1)?
                .parse()
                .ok()?;
            (pages > 0).then_some(Process {
                pid,
                parent,
                name,
                ticks,
                memory: pages * 4096,
            })
        })
        .collect()
}

/// A window, as far as the list needs it.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub address: String,
    pub pid: u32,
    pub class: String,
    pub title: String,
}

/// A row of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    /// The process a kill goes for, with everything it started.
    pub pid: u32,
    pub name: String,
    /// The window's title, or how many processes of that name there are.
    pub detail: String,
    /// Percent of one processor core; more than 100 on several.
    pub cpu: f32,
    pub memory: u64,
    /// The window to ask to close. None for what works in the background.
    pub window: Option<String>,
}

/// `pid` and everything that descends from it.
pub fn tree(processes: &[Process], pid: u32) -> Vec<u32> {
    let mut found = vec![pid];
    let mut next = 0;
    while next < found.len() {
        let parent = found[next];
        let children: Vec<u32> = processes
            .iter()
            .filter(|process| process.parent == parent && !found.contains(&process.pid))
            .map(|process| process.pid)
            .collect();
        found.extend(children);
        next += 1;
    }
    found
}

/// The list: first the programs with a window, each with all it started, then the rest
/// by name. `before` holds every process's time at the last reading, `seconds` ago.
pub fn list(
    processes: &[Process],
    windows: &[Window],
    before: &HashMap<u32, u64>,
    seconds: f32,
) -> Vec<Task> {
    let percent = |pids: &[u32]| -> f32 {
        let ticks: u64 = processes
            .iter()
            .filter(|process| pids.contains(&process.pid))
            .filter_map(|process| Some(process.ticks.saturating_sub(*before.get(&process.pid)?)))
            .sum();
        if seconds > 0.0 {
            ticks as f32 / seconds
        } else {
            0.0
        }
    };
    let memory = |pids: &[u32]| -> u64 {
        processes
            .iter()
            .filter(|process| pids.contains(&process.pid))
            .map(|process| process.memory)
            .sum()
    };
    let mut tasks = Vec::new();
    let mut taken: HashSet<u32> = HashSet::new();
    for window in windows {
        // several windows of one process are one row, under the first
        if taken.contains(&window.pid) || !processes.iter().any(|process| process.pid == window.pid) {
            continue;
        }
        let pids = tree(processes, window.pid);
        tasks.push(Task {
            pid: window.pid,
            name: window.class.clone(),
            detail: window.title.clone(),
            cpu: percent(&pids),
            memory: memory(&pids),
            window: Some(window.address.clone()),
        });
        taken.extend(pids);
    }
    // the rest by name: twenty helpers of one program are one row
    let mut names: Vec<&str> = Vec::new();
    for process in processes.iter().filter(|process| !taken.contains(&process.pid)) {
        if !names.contains(&process.name.as_str()) {
            names.push(&process.name);
        }
    }
    let mut background: Vec<Task> = names
        .into_iter()
        .map(|name| {
            let pids: Vec<u32> = processes
                .iter()
                .filter(|process| process.name == name && !taken.contains(&process.pid))
                .map(|process| process.pid)
                .collect();
            Task {
                pid: pids[0],
                name: name.to_string(),
                detail: match pids.len() {
                    1 => format!("pid {}", pids[0]),
                    count => format!("{count} processes"),
                },
                cpu: percent(&pids),
                memory: memory(&pids),
                window: None,
            }
        })
        .collect();
    // the busiest first, then the largest
    background.sort_by(|a, b| {
        b.cpu
            .total_cmp(&a.cpu)
            .then(b.memory.cmp(&a.memory))
            .then(a.name.cmp(&b.name))
    });
    tasks.extend(background);
    tasks
}

/// "1.2 GB" or "340 MB".
pub fn size(bytes: u64) -> String {
    let megabytes = bytes as f64 / 1024.0 / 1024.0;
    if megabytes >= 1024.0 {
        format!("{:.1} GB", megabytes / 1024.0)
    } else {
        format!("{megabytes:.0} MB")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(pid: u32, parent: u32, name: &str, ticks: u64, megabytes: u64) -> Process {
        Process {
            pid,
            parent,
            name: name.to_string(),
            ticks,
            memory: megabytes * 1024 * 1024,
        }
    }

    #[test]
    fn a_name_with_brackets_and_spaces_is_read_whole() {
        let stat = "4242 (Web Content (x)) S 4000 4242 4242 0 -1 4194560 100 0 0 0 250 50 0 0 20 0 30 0 100 1000 2000";
        assert_eq!(parse_stat(stat), Some(("Web Content (x)".to_string(), 4000, 300)));
        assert_eq!(parse_stat("nothing"), None);
    }

    #[test]
    fn a_window_counts_with_all_it_started_and_the_rest_goes_by_name() {
        let processes = [
            process(10, 1, "firefox", 500, 400),
            process(11, 10, "Web Content", 300, 300),
            process(12, 11, "helper", 100, 50),
            process(20, 1, "pipewire", 40, 20),
            process(30, 1, "kworker", 10, 5),
            process(31, 1, "kworker", 30, 5),
        ];
        let before: HashMap<u32, u64> = [(10, 400), (11, 300), (12, 0), (20, 20), (30, 10), (31, 10)].into();
        let windows = [
            Window {
                address: "0xa".to_string(),
                pid: 10,
                class: "firefox".to_string(),
                title: "News".to_string(),
            },
            Window {
                address: "0xb".to_string(),
                pid: 10,
                class: "firefox".to_string(),
                title: "Second window".to_string(),
            },
            Window {
                address: "0xc".to_string(),
                pid: 99,
                class: "gone".to_string(),
                title: String::new(),
            },
        ];
        assert_eq!(tree(&processes, 10), [10, 11, 12]);
        let tasks = list(&processes, &windows, &before, 2.0);
        let names: Vec<&str> = tasks.iter().map(|task| task.name.as_str()).collect();
        assert_eq!(names, ["firefox", "pipewire", "kworker"]);
        // 200 ticks in two seconds are a whole core
        assert_eq!(tasks[0].cpu, 100.0);
        assert_eq!(tasks[0].memory, 750 * 1024 * 1024);
        assert_eq!(tasks[0].window.as_deref(), Some("0xa"));
        assert_eq!((tasks[1].cpu, tasks[1].detail.as_str()), (10.0, "pid 20"));
        assert_eq!((tasks[2].cpu, tasks[2].detail.as_str()), (10.0, "2 processes"));
        assert_eq!(size(tasks[0].memory), "750 MB");
        assert_eq!(size(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
    }
}
