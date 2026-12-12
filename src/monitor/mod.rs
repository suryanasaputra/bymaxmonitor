//! Orkestrasi pengumpulan metrik. Modul UI hanya membaca `Snapshot`
//! dan tidak melakukan pembacaan sistem sendiri.

pub mod cpu;
pub mod disk;
pub mod memory;
pub mod network;
pub mod process;

use std::time::{Duration, Instant};

use chrono::{DateTime, Local};
use sysinfo::{Disks, System};

use crate::backup::{BackupMonitor, BackupReport};
use crate::config::{Config, SortBy};

/// Persentase aman dari dua nilai byte. Mengembalikan 0 jika total nol.
pub fn percent(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 * 100.0 / total as f64
    }
}

/// Hasil satu siklus pengumpulan metrik.
pub struct Snapshot {
    pub taken_at: DateTime<Local>,
    pub cpu: cpu::CpuInfo,
    pub memory: memory::MemoryInfo,
    pub disks: Vec<disk::DiskInfo>,
    pub network: network::NetworkInfo,
    pub processes: Vec<process::ProcessInfo>,
    pub backup: BackupReport,
}

pub struct Collector {
    sys: System,
    disks: Disks,
    disks_scanned: Instant,
    slow_interval: Duration,
    primary_mount: String,
    network: network::NetworkMonitor,
    backup: BackupMonitor,
    sort_by: SortBy,
    max_rows: usize,
}

impl Collector {
    pub fn new(cfg: &Config) -> Self {
        let slow_interval = Duration::from_secs(cfg.general.slow_interval);
        Self {
            sys: System::new(),
            disks: disk::scan(),
            disks_scanned: Instant::now(),
            slow_interval,
            primary_mount: cfg.disk.mount_point.clone(),
            network: network::NetworkMonitor::new(cfg.network.interface.clone()),
            backup: BackupMonitor::new(cfg.backup.clone(), slow_interval),
            sort_by: cfg.process.sort_by,
            max_rows: cfg.process.max_rows,
        }
    }

    /// Mengambil snapshot baru. `force_slow` memaksa pemindaian disk dan backup,
    /// misalnya saat tombol R ditekan.
    pub fn collect(&mut self, force_slow: bool) -> Snapshot {
        if force_slow || self.disks_scanned.elapsed() >= self.slow_interval {
            self.disks = disk::scan();
            self.disks_scanned = Instant::now();
        }

        let cpu = cpu::collect(&mut self.sys);
        let memory = memory::collect(&mut self.sys);
        let disks = disk::collect(&self.disks, &self.primary_mount);
        let network = self.network.sample();
        let processes = process::collect(&mut self.sys, self.sort_by, self.max_rows);
        let backup = self.backup.poll(force_slow);

        Snapshot {
            taken_at: Local::now(),
            cpu,
            memory,
            disks,
            network,
            processes,
            backup,
        }
    }
}