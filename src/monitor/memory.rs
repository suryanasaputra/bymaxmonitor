//! Pembacaan RAM dan swap.

use sysinfo::System;

use super::percent;

#[derive(Debug, Clone, Default)]
pub struct MemoryInfo {
    pub total: u64,
    /// Terpakai = total dikurangi tersedia (lebih realistis daripada angka "used" mentah).
    pub used: u64,
    pub available: u64,
    pub free: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    pub swap_free: u64,
}

impl MemoryInfo {
    pub fn ram_percent(&self) -> f64 {
        percent(self.used, self.total)
    }

    pub fn swap_percent(&self) -> f64 {
        percent(self.swap_used, self.swap_total)
    }
}

/// Mengambil data memori dalam satuan byte.
pub fn collect(sys: &mut System) -> MemoryInfo {
    sys.refresh_memory();

    let total = sys.total_memory();
    let available = sys.available_memory().min(total);
    let free = sys.free_memory().min(total);

    MemoryInfo {
        total,
        used: total.saturating_sub(available),
        available,
        free,
        swap_total: sys.total_swap(),
        swap_used: sys.used_swap(),
        swap_free: sys.free_swap(),
    }
}