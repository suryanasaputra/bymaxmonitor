//! Logika status backup: pemindaian direktori, pemeriksaan integritas read-only,
//! dan penentuan status. Modul ini tidak pernah menghapus atau mengubah file backup.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local};

use crate::config::BackupConfig;

/// Ekstensi yang dianggap sebagai file backup.
const BACKUP_EXTENSIONS: [&str; 6] = [".tar.gz", ".tgz", ".gz", ".zip", ".tar", ".sql"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupStatus {
    /// File terbaru tersedia dan lolos pemeriksaan integritas.
    Success,
    /// File tersedia tetapi sudah melewati batas usia.
    Warning,
    /// Pemeriksaan integritas gagal.
    Failed,
    /// Belum ada file backup, atau direktori tidak ditemukan.
    NotFound,
    /// Informasi tidak cukup untuk memastikan hasil.
    Unknown,
}

impl BackupStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Success => "SUCCESS",
            Self::Warning => "WARNING",
            Self::Failed => "FAILED",
            Self::NotFound => "NOT FOUND",
            Self::Unknown => "UNKNOWN",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub modified: SystemTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Integrity {
    Ok,
    Failed(String),
    /// Format tidak didukung untuk pemeriksaan integritas.
    Unsupported,
    /// Pemeriksa tidak bisa dijalankan (misalnya perintah tidak tersedia).
    Error(String),
}

#[derive(Debug, Clone)]
pub enum DirState {
    Missing,
    Unreadable(String),
    Readable,
}

#[derive(Debug, Clone)]
pub struct ScanResult {
    pub dir: PathBuf,
    pub state: DirState,
    pub count: usize,
    pub latest: Option<FileEntry>,
}

#[derive(Debug, Clone)]
pub struct BackupReport {
    pub status: BackupStatus,
    pub message: String,
    pub directory: String,
    pub latest_name: Option<String>,
    pub latest_size: Option<u64>,
    pub last_backup: Option<DateTime<Local>>,
    pub age: Option<Duration>,
    pub count: usize,
}

/// Memindai direktori secara read-only dan mencari file backup terbaru.
pub fn scan_dir(dir: &Path) -> ScanResult {
    let mut result = ScanResult {
        dir: dir.to_path_buf(),
        state: DirState::Readable,
        count: 0,
        latest: None,
    };

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            result.state = DirState::Missing;
            return result;
        }
        Err(e) => {
            result.state = DirState::Unreadable(e.to_string());
            return result;
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        if !is_backup_name(&name) {
            continue;
        }
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Ok(modified) = meta.modified() else {
            continue;
        };

        result.count += 1;
        let candidate = FileEntry {
            path,
            name,
            size: meta.len(),
            modified,
        };
        let is_newer = result
            .latest
            .as_ref()
            .is_none_or(|current| candidate.modified > current.modified);
        if is_newer {
            result.latest = Some(candidate);
        }
    }

    result
}

fn is_backup_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    BACKUP_EXTENSIONS.iter().any(|ext| lower.ends_with(ext))
}

/// Pemeriksaan integritas read-only.
/// `.tar.gz` dan `.tgz` memakai `tar -tzf`, sedangkan `.gz` memakai `gzip -t`.
pub fn check_integrity(path: &Path) -> Integrity {
    let lower = path.to_string_lossy().to_ascii_lowercase();

    let output = if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        Command::new("tar")
            .arg("-tzf")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
    } else if lower.ends_with(".gz") {
        Command::new("gzip")
            .arg("-t")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
    } else {
        return Integrity::Unsupported;
    };

    match output {
        Ok(out) if out.status.success() => Integrity::Ok,
        Ok(out) => {
            let message = String::from_utf8_lossy(&out.stderr)
                .lines()
                .next()
                .unwrap_or("pemeriksaan gagal")
                .trim()
                .to_string();
            Integrity::Failed(message)
        }
        Err(e) => Integrity::Error(format!("tidak bisa menjalankan pemeriksa: {e}")),
    }
}

/// Menentukan status akhir. Urutan prioritas: FAILED, lalu WARNING karena usia,
/// lalu SUCCESS hanya jika integritas benar-benar sudah diverifikasi.
pub fn evaluate(scan: &ScanResult, cfg: &BackupConfig, integrity: Option<&Integrity>) -> BackupReport {
    let dir = scan.dir.display().to_string();
    let mut report = BackupReport {
        status: BackupStatus::Unknown,
        message: String::new(),
        directory: dir.clone(),
        latest_name: None,
        latest_size: None,
        last_backup: None,
        age: None,
        count: scan.count,
    };

    if !cfg.enabled {
        report.message = "Monitoring backup dinonaktifkan di config.toml".to_string();
        return report;
    }

    match &scan.state {
        DirState::Missing => {
            report.status = BackupStatus::NotFound;
            report.message = format!("Direktori backup tidak ditemukan: {dir}");
            return report;
        }
        DirState::Unreadable(err) => {
            report.status = BackupStatus::Unknown;
            report.message = format!("Direktori tidak bisa dibaca: {err}");
            return report;
        }
        DirState::Readable => {}
    }

    let Some(latest) = &scan.latest else {
        report.status = BackupStatus::NotFound;
        report.message = "Belum ada file backup di direktori ini".to_string();
        return report;
    };

    let age = SystemTime::now()
        .duration_since(latest.modified)
        .unwrap_or(Duration::ZERO);
    let too_old = age > Duration::from_secs(cfg.max_age_hours * 3600);

    report.latest_name = Some(latest.name.clone());
    report.latest_size = Some(latest.size);
    report.last_backup = Some(DateTime::<Local>::from(latest.modified));
    report.age = Some(age);

    let (status, message) = match (cfg.check_integrity, integrity) {
        (true, Some(Integrity::Failed(msg))) => {
            (BackupStatus::Failed, format!("Pemeriksaan integritas gagal: {msg}"))
        }
        _ if too_old => (
            BackupStatus::Warning,
            format!("Backup sudah melewati batas {} jam", cfg.max_age_hours),
        ),
        (false, _) => (
            BackupStatus::Unknown,
            "Pemeriksaan integritas dinonaktifkan, keberhasilan belum dapat dipastikan".to_string(),
        ),
        (true, None) => (
            BackupStatus::Unknown,
            "Memeriksa integritas file terbaru...".to_string(),
        ),
        (true, Some(Integrity::Ok)) => (
            BackupStatus::Success,
            "File terbaru tersedia dan lolos pemeriksaan integritas".to_string(),
        ),
        (true, Some(Integrity::Unsupported)) => (
            BackupStatus::Unknown,
            "Format file tidak didukung untuk pemeriksaan integritas".to_string(),
        ),
        (true, Some(Integrity::Error(msg))) => (
            BackupStatus::Unknown,
            format!("Pemeriksaan integritas tidak bisa dijalankan: {msg}"),
        ),
        (true, Some(Integrity::Failed(_))) => unreachable!("ditangani oleh lengan pertama"),
    };

    report.status = status;
    report.message = message;
    report
}