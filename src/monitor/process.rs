//! Daftar proses teratas berdasarkan CPU atau memori.

use std::cmp::Ordering;

use sysinfo::{ProcessesToUpdate, System};

use crate::config::SortBy;

#[derive(Debug, Clone)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    /// Memori dalam byte.
    pub memory: u64,
    pub status: String,
}

/// Mengambil proses, mengurutkan, lalu membatasi jumlahnya agar UI tetap ringan.
pub fn collect(sys: &mut System, sort_by: SortBy, limit: usize) -> Vec<ProcessInfo> {
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let mut list: Vec<ProcessInfo> = sys
        .processes()
        .iter()
        .map(|(pid, p)| ProcessInfo {
            pid: pid.as_u32(),
            name: p.name().to_string_lossy().into_owned(),
            cpu: p.cpu_usage(),
            memory: p.memory(),
            status: p.status().to_string(),
        })
        .collect();

    list.sort_by(|a, b| {
        let primary = match sort_by {
            SortBy::Cpu => b.cpu.partial_cmp(&a.cpu).unwrap_or(Ordering::Equal),
            SortBy::Memory => b.memory.cmp(&a.memory),
        };
        primary.then_with(|| a.pid.cmp(&b.pid))
    });

    list.truncate(limit);
    list
}