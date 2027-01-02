//! What the kernel knows about an app's use of the computer.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    fs,
    time::Duration,
};

/// How an app drew.
pub struct Measurement {
    pub frames: u64,
    /// How many times the screen had no new frame to show.
    pub late: u32,
    /// Milliseconds per frame, of all threads together.
    pub cpu_ms: f64,
    /// Milliseconds per frame.
    pub gpu_ms: f64,
    pub memory_mb: u64,
    pub gpu_memory_mb: u64,
}

impl Measurement {
    pub(crate) fn new(frames: u64, late: u32, before: &Usage, after: &Usage) -> Self {
        let per_frame = |time: u64| time as f64 / 1e6 / frames as f64;
        Self {
            frames,
            late,
            cpu_ms: per_frame(after.cpu_since(before).as_nanos() as u64),
            gpu_ms: per_frame(after.gpu - before.gpu),
            memory_mb: after.memory / 1024,
            gpu_memory_mb: after.gpu_memory / 1024,
        }
    }
}

/// Times are in nanoseconds and sizes in kilobytes.
#[derive(Default)]
pub(crate) struct Usage {
    /// By the numbers of the threads.
    cpu: HashMap<OsString, u64>,
    gpu: u64,
    memory: u64,
    gpu_memory: u64,
}

impl Usage {
    pub fn cpu_since(&self, before: &Self) -> Duration {
        // What threads did that have ended since then isn't known.
        let times = self.cpu.iter().map(|(thread, time)| {
            let before = before.cpu.get(thread).copied();
            time.saturating_sub(before.unwrap_or_default())
        });
        Duration::from_nanos(times.sum())
    }

    pub fn of(process: u32) -> Self {
        let mut usage = Self::default();
        for thread in fs::read_dir(format!("/proc/{process}/task")).unwrap() {
            let thread = thread.unwrap();
            if let Ok(stats) = fs::read_to_string(thread.path().join("schedstat")) {
                usage.cpu.insert(thread.file_name(), number(&stats));
            }
        }
        let memory = fs::read_to_string(format!("/proc/{process}/smaps_rollup")).unwrap();
        for line in memory.lines() {
            if let Some(size) = line.strip_prefix("Pss:") {
                usage.memory = number(size);
            }
        }

        // Each open GPU device tells what it did. The same one can be open twice.
        let mut clients = HashSet::new();
        for file in fs::read_dir(format!("/proc/{process}/fdinfo")).unwrap() {
            let Ok(info) = fs::read_to_string(file.unwrap().path()) else {
                continue;
            };
            let Some(client) = info.lines().find(|line| line.starts_with("drm-client-id:")) else {
                continue;
            };
            if !clients.insert(client.to_owned()) {
                continue;
            }
            for line in info.lines() {
                let Some((name, value)) = line.split_once(':') else {
                    continue;
                };
                if name.starts_with("drm-engine-") && !name.starts_with("drm-engine-capacity-") {
                    usage.gpu += number(value);
                } else if name.starts_with("drm-memory-") {
                    usage.gpu_memory += number(value);
                }
            }
        }
        usage
    }
}

fn number(text: &str) -> u64 {
    text.split_whitespace()
        .next()
        .and_then(|number| number.parse().ok())
        .unwrap_or_default()
}
