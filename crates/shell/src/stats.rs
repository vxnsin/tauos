//! What the machine is doing: how busy the processor is, how full the memory, how warm.
//! Read from /proc and /sys; nothing here asks another program.

use std::path::Path;

/// The processor's time so far, in ticks: all of it, and the part it did nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ticks {
    pub all: u64,
    pub idle: u64,
}

/// The first line of /proc/stat: `cpu user nice system idle iowait irq softirq steal …`.
pub fn parse_ticks(stat: &str) -> Option<Ticks> {
    let line = stat.lines().find(|line| line.starts_with("cpu "))?;
    let numbers: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .filter_map(|number| number.parse().ok())
        .collect();
    (numbers.len() >= 4).then(|| Ticks {
        all: numbers.iter().sum(),
        // waiting for a disk is doing nothing too
        idle: numbers[3] + numbers.get(4).copied().unwrap_or(0),
    })
}

/// How busy the processor was between two readings, 0 to 1.
pub fn busy(before: Ticks, now: Ticks) -> f32 {
    let all = now.all.saturating_sub(before.all);
    let idle = now.idle.saturating_sub(before.idle);
    if all == 0 {
        0.0
    } else {
        (1.0 - idle as f32 / all as f32).clamp(0.0, 1.0)
    }
}

/// Memory in use and in all, in bytes, from /proc/meminfo.
pub fn parse_memory(meminfo: &str) -> Option<(u64, u64)> {
    let field = |name: &str| -> Option<u64> {
        let line = meminfo.lines().find(|line| line.starts_with(name))?;
        let kilobytes: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
        Some(kilobytes * 1024)
    };
    let (total, available) = (field("MemTotal:")?, field("MemAvailable:")?);
    Some((total.saturating_sub(available), total))
}

/// "7.4" for bytes, in gigabytes.
pub fn gigabytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1024.0 / 1024.0 / 1024.0)
}

fn number(path: &Path) -> Option<f64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// The temperature, in degrees, of the first sensor under `root` (`/sys/class/hwmon`)
/// whose driver is one of `names`.
pub fn temperature_in(root: &Path, names: &[&str]) -> Option<f32> {
    let mut sensors: Vec<_> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .collect();
    sensors.sort();
    sensors.into_iter().find_map(|sensor| {
        let name = std::fs::read_to_string(sensor.join("name")).ok()?;
        if !names.contains(&name.trim()) {
            return None;
        }
        Some((number(&sensor.join("temp1_input"))? / 1000.0) as f32)
    })
}

/// A graphics card as its kernel driver tells it: how busy, its memory used and in all in
/// bytes. Only the drivers that say so in /sys (AMD, some Intel).
pub fn graphics_in(root: &Path) -> Option<(f32, Option<(u64, u64)>)> {
    let mut cards: Vec<_> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .collect();
    cards.sort();
    cards.into_iter().find_map(|card| {
        let device = card.join("device");
        let busy = (number(&device.join("gpu_busy_percent"))? / 100.0) as f32;
        let memory = number(&device.join("mem_info_vram_used"))
            .zip(number(&device.join("mem_info_vram_total")))
            .map(|(used, total)| (used as u64, total as u64));
        Some((busy.clamp(0.0, 1.0), memory))
    })
}

/// One reading of the machine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// 0 to 1, since the reading before.
    pub cpu: f32,
    pub cpu_temperature: Option<f32>,
    /// Bytes in use and in all.
    pub memory: (u64, u64),
    pub gpu: Option<f32>,
    pub gpu_memory: Option<(u64, u64)>,
    pub gpu_temperature: Option<f32>,
}

/// Reads the machine now. `before` is the processor's time at the last reading; the new
/// one comes back with the stats.
pub fn read(before: Ticks) -> (Stats, Ticks) {
    let ticks = std::fs::read_to_string("/proc/stat")
        .ok()
        .and_then(|stat| parse_ticks(&stat))
        .unwrap_or(before);
    let hwmon = Path::new("/sys/class/hwmon");
    let graphics = graphics_in(Path::new("/sys/class/drm"));
    let stats = Stats {
        cpu: busy(before, ticks),
        cpu_temperature: temperature_in(hwmon, &["k10temp", "zenpower", "coretemp", "cpu_thermal"]),
        memory: std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|meminfo| parse_memory(&meminfo))
            .unwrap_or_default(),
        gpu: graphics.map(|(busy, _)| busy),
        gpu_memory: graphics.and_then(|(_, memory)| memory),
        gpu_temperature: temperature_in(hwmon, &["amdgpu", "nouveau", "xe", "i915"]),
    };
    (stats, ticks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_processor_is_as_busy_as_it_was_not_idle() {
        let before = parse_ticks("cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 1 2 3 4\n").unwrap();
        assert_eq!(before, Ticks { all: 1000, idle: 850 });
        let now = parse_ticks("cpu  150 0 100 850 100 0 0 0 0 0\n").unwrap();
        assert!((busy(before, now) - 0.5).abs() < 0.001);
        assert_eq!(busy(now, now), 0.0);
        assert_eq!(parse_ticks("intr 1 2 3"), None);
    }

    #[test]
    fn memory_in_use_is_what_is_not_available() {
        let meminfo =
            "MemTotal:       16000000 kB\nMemFree:         1000000 kB\nMemAvailable:   12000000 kB\n";
        let (used, total) = parse_memory(meminfo).unwrap();
        assert_eq!(total, 16_000_000 * 1024);
        assert_eq!(used, 4_000_000 * 1024);
        assert_eq!(gigabytes(used), "3.8");
        assert_eq!(parse_memory("MemTotal: 5 kB\n"), None);
    }

    #[test]
    fn sensors_and_cards_are_found_by_what_they_say() {
        let root = std::env::temp_dir().join(format!("tau-shell-{}-stats", std::process::id()));
        let sensor = root.join("hwmon/hwmon3");
        std::fs::create_dir_all(&sensor).unwrap();
        std::fs::write(sensor.join("name"), "k10temp\n").unwrap();
        std::fs::write(sensor.join("temp1_input"), "48250\n").unwrap();
        assert_eq!(
            temperature_in(&root.join("hwmon"), &["coretemp", "k10temp"]),
            Some(48.25)
        );
        assert_eq!(temperature_in(&root.join("hwmon"), &["amdgpu"]), None);

        let card = root.join("drm/card1/device");
        std::fs::create_dir_all(&card).unwrap();
        std::fs::create_dir_all(root.join("drm/card1-DP-1")).unwrap();
        std::fs::write(card.join("gpu_busy_percent"), "37\n").unwrap();
        assert_eq!(graphics_in(&root.join("drm")), Some((0.37, None)));
        std::fs::write(card.join("mem_info_vram_used"), "1024\n").unwrap();
        std::fs::write(card.join("mem_info_vram_total"), "4096\n").unwrap();
        assert_eq!(graphics_in(&root.join("drm")), Some((0.37, Some((1024, 4096)))));
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(graphics_in(&root.join("drm")), None);
    }
}
