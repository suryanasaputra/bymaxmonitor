//! Pemantauan backup. Pemindaian direktori dilakukan berkala.
//! Pemeriksaan integritas berjalan di thread terpisah agar UI tidak macet.

pub mod status;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::BackupConfig;

pub use status::{BackupReport, BackupStatus};
use status::{FileEntry, Integrity, ScanResult};

pub struct BackupMonitor {
    cfg: BackupConfig,
    interval: Duration,
    last_scan: Option<Instant>,
    scan: ScanResult,
    /// Hasil integritas terakhir beserta file yang diperiksa.
    integrity: Option<(FileEntry, Integrity)>,
    /// Pemeriksaan yang sedang berjalan di thread latar belakang.
    pending: Option<(FileEntry, Receiver<Integrity>)>,
}

impl BackupMonitor {
    pub fn new(cfg: BackupConfig, interval: Duration) -> Self {
        let scan = status::scan_dir(&cfg.directory);
        Self {
            cfg,
            interval,
            last_scan: Some(Instant::now()),
            scan,
            integrity: None,
            pending: None,
        }
    }

    /// Mengembalikan status backup terkini. Pemindaian hanya dilakukan
    /// saat interval habis atau ketika `force` bernilai true.
    pub fn poll(&mut self, force: bool) -> BackupReport {
        if self.cfg.enabled
            && (force || self.last_scan.is_none_or(|t| t.elapsed() >= self.interval))
        {
            self.scan = status::scan_dir(&self.cfg.directory);
            self.last_scan = Some(Instant::now());
            self.request_integrity();
        }

        self.drain_integrity();

        let current = self
            .integrity
            .as_ref()
            .and_then(|(file, result)| (self.scan.latest.as_ref() == Some(file)).then_some(result));

        status::evaluate(&self.scan, &self.cfg, current)
    }

    /// Menjalankan pemeriksaan untuk file terbaru jika belum pernah diperiksa.
    fn request_integrity(&mut self) {
        if !self.cfg.check_integrity || self.pending.is_some() {
            return;
        }
        let Some(file) = self.scan.latest.clone() else {
            return;
        };
        if matches!(&self.integrity, Some((checked, _)) if *checked == file) {
            return;
        }

        let (tx, rx) = mpsc::channel();
        let path = file.path.clone();
        thread::spawn(move || {
            let _ = tx.send(status::check_integrity(&path));
        });
        self.pending = Some((file, rx));
    }

    /// Mengambil hasil pemeriksaan yang sudah selesai tanpa memblokir.
    fn drain_integrity(&mut self) {
        let Some((file, rx)) = self.pending.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => self.integrity = Some((file, result)),
            Err(TryRecvError::Empty) => self.pending = Some((file, rx)),
            Err(TryRecvError::Disconnected) => {
                self.integrity = Some((
                    file,
                    Integrity::Error("thread pemeriksaan berhenti tidak terduga".to_string()),
                ));
            }
        }
    }
}

#[allow(dead_code)]
fn _assert_pathbuf_usage(_: PathBuf) {}