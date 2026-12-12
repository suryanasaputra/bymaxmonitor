//! Pembacaan penggunaan CPU dan load average.

use sysinfo::System;

#[derive(Debug, Clone, Default)]
pub struct CpuInfo {
    /// Penggunaan CPU total dalam persen.
    pub usage: f32,
    /// Penggunaan setiap core logis dalam persen.
    pub cores: Vec<f32>,
    /// Load average 1, 5, dan 15 menit. None jika tidak tersedia.
    pub load: Option<(f64, f64, f64)>,
}

/// Mengambil data CPU. Sampling dilakukan setiap tick sehingga selisih waktu konsisten.
pub fn collect(sys: &mut System) -> CpuInfo {
    sys.refresh_cpu_usage();

    let cores = sys.cpus().iter().map(|c| c.cpu_usage()).collect();
    let avg = System::load_average();
    let load = if avg.one == 0.0 && avg.five == 0.0 && avg.fifteen == 0.0 {
        None
    } else {
        Some((avg.one, avg.five, avg.fifteen))
    };

    CpuInfo {
        usage: sys.global_cpu_usage(),
        cores,
        load,
    }
}