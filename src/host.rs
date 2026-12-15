//! Host and process counters. The monitor keeps CPU and write baselines and the highest observed resident memory.
use serde::Serialize;

#[derive(Default, Serialize)]
pub struct Snapshot {
    cpu_percent: Option<u8>,
    memory_available_bytes: Option<u64>,
    disk_available_bytes: Option<u64>,
    process_rss_bytes: Option<u64>,
    process_peak_rss_bytes: Option<u64>,
    process_write_bytes_since_baseline: Option<u64>,
    process_write_bytes_per_second: Option<u64>,
}

#[cfg(not(target_os = "linux"))]
#[derive(Default)]
pub struct Monitor {}

#[cfg(not(target_os = "linux"))]
impl Monitor {
    pub fn sample(&mut self) -> Snapshot {
        Snapshot::default()
    }
}

#[cfg(target_os = "linux")]
pub use linux::Monitor;

#[cfg(target_os = "linux")]
mod linux {
    use super::Snapshot;
    use std::{
        fs::File,
        io::Read,
        time::{Duration, Instant},
    };

    #[derive(Default)]
    pub struct Monitor {
        cpu: Option<(Instant, [u64; 8])>,
        writes: Option<(Instant, u64)>,
        write_baseline: Option<u64>,
        peak_rss: Option<u64>,
    }

    fn counters(input: &str) -> Option<[u64; 8]> {
        let mut fields = input.lines().next()?.split_whitespace();
        if fields.next()? != "cpu" {
            return None;
        }
        // Guest times are already included in user and nice.
        let mut values = [0; 8];
        for field in &mut values {
            *field = fields.next()?.parse().ok()?;
        }
        Some(values)
    }

    fn memory(input: &str, key: &str) -> Option<u64> {
        let mut fields = input
            .lines()
            .find_map(|line| line.strip_prefix(key))?
            .split_whitespace();
        let kib = fields.next()?.parse::<u64>().ok()?;
        if fields.next()? != "kB" || fields.next().is_some() {
            return None;
        }
        kib.checked_mul(1024)
    }

    fn read(path: &str, limit: u64) -> Option<String> {
        let mut text = String::new();
        File::open(path)
            .ok()?
            .take(limit)
            .read_to_string(&mut text)
            .ok()?;
        Some(text)
    }

    fn write_bytes(input: &str) -> Option<u64> {
        input
            .lines()
            .find_map(|line| line.strip_prefix("write_bytes:"))?
            .trim()
            .parse()
            .ok()
    }

    fn interval<T: Copy>(
        baseline: &mut Option<(Instant, T)>,
        now: Instant,
        sample: Option<T>,
    ) -> Option<(T, T, Duration)> {
        if let Some((then, _)) = baseline
            && sample.is_some()
            && now.duration_since(*then) < Duration::from_millis(200)
        {
            return None;
        }
        let (then, prior) = std::mem::replace(baseline, sample.map(|value| (now, value)))?;
        let elapsed = now.duration_since(then);
        if elapsed > Duration::from_secs(30) {
            return None;
        }
        Some((prior, sample?, elapsed))
    }

    impl Monitor {
        fn resident_memory(&mut self, status: Option<&str>) -> (Option<u64>, Option<u64>) {
            let rss = status.and_then(|s| memory(s, "VmRSS:"));
            let high = status.and_then(|s| memory(s, "VmHWM:"));
            // A later VmHWM sample can be lower than a reading already displayed.
            self.peak_rss = self.peak_rss.max(high).max(rss);
            (rss, self.peak_rss)
        }

        // An exec launcher can contribute writes before Grand Line starts.
        fn written(&mut self, bytes: Option<u64>) -> Option<u64> {
            let current = bytes?;
            current.checked_sub(*self.write_baseline.get_or_insert(current))
        }

        fn write_rate(&mut self, now: Instant, bytes: Option<u64>) -> Option<u64> {
            let (prior, current, elapsed) = interval(&mut self.writes, now, bytes)?;
            let delta = u128::from(current.checked_sub(prior)?);
            u64::try_from(delta * 1_000_000_000 / elapsed.as_nanos()).ok()
        }

        fn utilization(&mut self, now: Instant, sample: Option<[u64; 8]>) -> Option<u8> {
            let (prior, current, _) = interval(&mut self.cpu, now, sample)?;
            let mut total = 0u128;
            let mut busy = 0u128;
            for (index, (end, start)) in current.into_iter().zip(prior).enumerate() {
                let delta = u128::from(end.checked_sub(start)?);
                total += delta;
                if index != 3 && index != 4 {
                    busy += delta;
                }
            }
            (total > 0).then(|| ((busy * 100 + total / 2) / total) as u8)
        }

        pub fn sample(&mut self) -> Snapshot {
            let cpu = read("/proc/stat", 512).as_deref().and_then(counters);
            let (process_rss_bytes, process_peak_rss_bytes) =
                self.resident_memory(read("/proc/self/status", 4096).as_deref());
            let writes = read("/proc/self/io", 1024).as_deref().and_then(write_bytes);
            let now = Instant::now();
            Snapshot {
                cpu_percent: self.utilization(now, cpu),
                process_rss_bytes,
                process_peak_rss_bytes,
                process_write_bytes_since_baseline: self.written(writes),
                process_write_bytes_per_second: self.write_rate(now, writes),
                memory_available_bytes: read("/proc/meminfo", 4096)
                    .as_deref()
                    .and_then(|s| memory(s, "MemAvailable:")),
                disk_available_bytes: rustix::fs::statvfs(".")
                    .ok()
                    .and_then(|s| s.f_bavail.checked_mul(s.f_frsize)),
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn cpu_excludes_wait_and_duplicate_guest_ticks() {
            let mut monitor = Monitor::default();
            let now = Instant::now();
            assert_eq!(
                monitor.utilization(now, counters("cpu 1 2 3 4 5 6 7 8 9 10")),
                None
            );
            assert_eq!(
                monitor.utilization(
                    now + Duration::from_secs(5),
                    counters("cpu 11 2 13 64 25 6 7 8 99 100")
                ),
                Some(20)
            );
            assert_eq!(counters("cpu0 1 2 3 4 5 6 7 8"), None);
            assert_eq!(counters("cpu 1 2 3\ncpu0 1 2 3 4 5 6 7 8"), None);
        }

        #[test]
        fn cpu_resets_after_missing_regressing_or_old_samples() {
            let mut monitor = Monitor::default();
            let now = Instant::now();
            for (seconds, sample) in [
                (0, Some([3; 8])),
                (1, Some([2; 8])),
                (2, None),
                (3, Some([4; 8])),
                (4, Some([4; 8])),
                (40, Some([6; 8])),
            ] {
                assert_eq!(
                    monitor.utilization(now + Duration::from_secs(seconds), sample),
                    None
                );
            }
            assert_eq!(
                monitor.utilization(now + Duration::from_secs(41), Some([7; 8])),
                Some(75)
            );
        }

        #[test]
        fn process_counters_distinguish_rss_peak_and_storage_writes() {
            let status = "VmSize: 128 kB\nVmHWM: 32 kB\nVmRSS: 12 kB";
            assert_eq!(memory(status, "VmRSS:"), Some(12288));
            assert_eq!(memory(status, "VmHWM:"), Some(32768));
            assert_eq!(write_bytes("wchar: 4096\ncancelled_write_bytes: 512"), None);
            assert_eq!(
                write_bytes("wchar: 4096\nwrite_bytes: 1024\ncancelled_write_bytes: 512"),
                Some(1024)
            );
        }

        #[test]
        fn peak_memory_keeps_the_highest_observation_until_restart() {
            let mut monitor = Monitor::default();
            assert_eq!(monitor.resident_memory(None), (None, None));
            assert_eq!(
                monitor.resident_memory(Some("VmRSS: 12 kB\nVmHWM: 32 kB")),
                (Some(12288), Some(32768))
            );
            let lower = Some("VmRSS: 8 kB\nVmHWM: 10 kB");
            assert_eq!(monitor.resident_memory(lower), (Some(8192), Some(32768)));
            assert_eq!(
                monitor.resident_memory(Some("VmRSS: 64 kB")),
                (Some(65536), Some(65536))
            );
            assert_eq!(monitor.resident_memory(None), (None, Some(65536)));
            assert_eq!(
                Monitor::default().resident_memory(lower),
                (Some(8192), Some(10240))
            );
        }

        #[test]
        fn write_total_excludes_launch_and_never_reports_missing_data_as_zero() {
            let mut monitor = Monitor::default();
            assert_eq!(monitor.written(None), None);
            assert_eq!(monitor.written(Some(55000000)), Some(0));
            assert_eq!(monitor.written(None), None);
            assert_eq!(monitor.written(Some(55004096)), Some(4096));
            assert_eq!(monitor.written(Some(10)), None);
        }

        #[test]
        fn write_rate_uses_elapsed_time_and_restarts_after_gaps() {
            let mut monitor = Monitor::default();
            let start = Instant::now();
            let mut rate = |ms, bytes| monitor.write_rate(start + Duration::from_millis(ms), bytes);
            assert_eq!(rate(0, Some(100)), None);
            assert_eq!(rate(50, Some(200)), None);
            assert_eq!(rate(500, Some(1124)), Some(2048));
            assert_eq!(rate(1500, Some(1124)), Some(0));
            assert_eq!(rate(2500, Some(0)), None);
            assert_eq!(rate(3500, None), None);
            assert_eq!(rate(4500, Some(500)), None);
            assert_eq!(rate(36000, Some(900)), None);
            assert_eq!(rate(38000, Some(1100)), Some(100));
        }

        #[test]
        fn memory_uses_available_and_rejects_invalid_units_and_overflow() {
            assert_eq!(
                memory("MemFree: 10 kB\nMemAvailable: 42 kB", "MemAvailable:"),
                Some(43008)
            );
            assert_eq!(memory("MemAvailable: 0 kB", "MemAvailable:"), Some(0));
            assert_eq!(memory("MemAvailable: 42 MB", "MemAvailable:"), None);
            assert_eq!(
                memory("MemAvailable: 18446744073709551615 kB", "MemAvailable:"),
                None
            );
        }
    }
}
