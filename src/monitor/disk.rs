//! Pembacaan penggunaan disk. Hanya filesystem nyata yang ditampilkan.

use sysinfo::Disks;

use super::percent;

/// Filesystem virtual yang tidak relevan untuk monitoring kapasitas.
const IGNORED_FS: &[&str] = &[
    "tmpfs", "devtmpfs", "squashfs", "overlay", "proc", "sysfs", "cgroup", "cgroup2",
    "autofs", "nsfs", "devpts", "securityfs", "fusectl", "debugfs", "tracefs", "mqueue",
    "hugetlbfs", "pstore", "bpf", "configfs", "binfmt_misc",
];

#[derive(Debug, Clone)]
pub struct DiskInfo {
    pub filesystem: String,
    pub mount_point: String,
    pub total: u64,
    pub used: u64,
    pub available: u64,
}

impl DiskInfo {
    pub fn percent(&self) -> f64 {
        percent(self.used, self.total)
    }
}

/// Memindai ulang daftar disk. Operasi ini dipanggil jarang (slow_interval).
pub fn scan() -> Disks {
    Disks::new_with_refreshed_list()
}

/// Mengubah daftar disk menjadi data yang siap ditampilkan.
/// Mount point utama selalu berada di urutan pertama.
pub fn collect(disks: &Disks, primary: &str) -> Vec<DiskInfo> {
    let mut list: Vec<DiskInfo> = disks
        .list()
        .iter()
        .filter_map(|d| {
            let filesystem = d.file_system().to_string_lossy().into_owned();
            let total = d.total_space();
            if total == 0 || IGNORED_FS.contains(&filesystem.as_str()) {
                return None;
            }
            let available = d.available_space().min(total);
            Some(DiskInfo {
                filesystem,
                mount_point: d.mount_point().to_string_lossy().into_owned(),
                total,
                used: total - available,
                available,
            })
        })
        .collect();

    list.sort_by(|a, b| a.mount_point.cmp(&b.mount_point));
    list.dedup_by(|a, b| a.mount_point == b.mount_point);
    // Kunci false lebih kecil, sehingga mount utama berada di depan.
    list.sort_by_key(|d| d.mount_point != primary);
    list
}