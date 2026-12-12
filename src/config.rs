//! Pemuatan konfigurasi dari TOML. Jika file tidak ada atau rusak,
//! aplikasi memakai nilai default yang aman dan memberi pemberitahuan.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use serde::Deserialize;

const DEFAULT_PATHS: [&str; 2] = ["./config.toml", "/etc/bymax-monitor/config.toml"];

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub network: NetworkConfig,
    pub disk: DiskConfig,
    pub backup: BackupConfig,
    pub process: ProcessConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct General {
    pub refresh_interval: u64,
    pub slow_interval: u64,
}

impl Default for General {
    fn default() -> Self {
        Self { refresh_interval: 1, slow_interval: 30 }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct NetworkConfig {
    pub interface: String,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self { interface: "eth0".to_string() }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct DiskConfig {
    pub mount_point: String,
}

impl Default for DiskConfig {
    fn default() -> Self {
        Self { mount_point: "/".to_string() }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct BackupConfig {
    pub enabled: bool,
    pub directory: PathBuf,
    pub max_age_hours: u64,
    pub check_integrity: bool,
}

impl Default for BackupConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            directory: PathBuf::from("/var/backups"),
            max_age_hours: 24,
            check_integrity: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SortBy {
    #[default]
    Cpu,
    Memory,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ProcessConfig {
    pub max_rows: usize,
    pub sort_by: SortBy,
}

impl Default for ProcessConfig {
    fn default() -> Self {
        Self { max_rows: 15, sort_by: SortBy::Cpu }
    }
}

impl Config {
    /// Membatasi nilai ekstrem agar aplikasi tetap ringan dan tidak melakukan polling berlebihan.
    fn sanitized(mut self) -> Self {
        self.general.refresh_interval = self.general.refresh_interval.clamp(1, 60);
        self.general.slow_interval = self.general.slow_interval.clamp(10, 3600);
        self.process.max_rows = self.process.max_rows.clamp(1, 200);
        self
    }
}

/// Memuat konfigurasi dan mengembalikan pesan untuk ditampilkan jika ada masalah.
pub fn load(explicit: Option<PathBuf>) -> (Config, Option<String>) {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(path) = explicit {
        candidates.push(path);
    }
    candidates.extend(DEFAULT_PATHS.iter().map(PathBuf::from));

    for path in &candidates {
        match fs::read_to_string(path) {
            Ok(text) => {
                return match toml::from_str::<Config>(&text) {
                    Ok(cfg) => (cfg.sanitized(), None),
                    Err(e) => (
                        Config::default(),
                        Some(format!("Config {} tidak valid, memakai default: {e}", path.display())),
                    ),
                };
            }
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => {
                return (
                    Config::default(),
                    Some(format!("Gagal membaca {}: {e}", path.display())),
                );
            }
        }
    }

    (
        Config::default(),
        Some("config.toml tidak ditemukan, memakai default. Jalankan: bymax-monitor /path/config.toml".to_string()),
    )
}