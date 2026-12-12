//! Pembacaan counter jaringan dari /proc/net/dev dan perhitungan kecepatan.
//! Kecepatan dihitung dari selisih byte antar-sampel, bukan angka kumulatif.

use std::fs;
use std::time::Instant;

#[derive(Debug, Clone, Default)]
pub struct NetworkInfo {
    pub interface: String,
    /// False jika interface tidak ditemukan atau /proc/net/dev tidak bisa dibaca.
    pub available: bool,
    /// RX: byte per detik yang diterima server (download).
    pub rx_bps: f64,
    /// TX: byte per detik yang dikirim server (upload).
    pub tx_bps: f64,
    pub rx_total: u64,
    pub tx_total: u64,
}

#[derive(Debug, Clone, Copy)]
struct Counters {
    rx: u64,
    tx: u64,
}

pub struct NetworkMonitor {
    interface: String,
    last: Option<(Counters, Instant)>,
}

impl NetworkMonitor {
    pub fn new(interface: String) -> Self {
        Self { interface, last: None }
    }

    pub fn sample(&mut self) -> NetworkInfo {
        let now = Instant::now();
        let mut info = NetworkInfo {
            interface: self.interface.clone(),
            ..Default::default()
        };

        let current = match read_counters(&self.interface) {
            Ok(Some(c)) => c,
            // Interface hilang atau file tidak bisa dibaca: tampilkan N/A, jangan crash.
            _ => {
                self.last = None;
                return info;
            }
        };

        info.available = true;
        info.rx_total = current.rx;
        info.tx_total = current.tx;

        if let Some((prev, prev_time)) = self.last {
            let elapsed = now.duration_since(prev_time).as_secs_f64();
            if elapsed > 0.0 {
                info.rx_bps = byte_rate(prev.rx, current.rx, elapsed);
                info.tx_bps = byte_rate(prev.tx, current.tx, elapsed);
            }
        }

        self.last = Some((current, now));
        info
    }
}

/// Kecepatan dalam byte per detik. Jika counter turun (reset atau reboot), hasilnya 0.
fn byte_rate(prev: u64, current: u64, secs: f64) -> f64 {
    if current < prev {
        return 0.0;
    }
    (current - prev) as f64 / secs
}

/// Membaca counter RX dan TX untuk satu interface dari /proc/net/dev.
/// Format: "iface: rx_bytes rx_packets ... (8 kolom RX) tx_bytes ..."
fn read_counters(interface: &str) -> std::io::Result<Option<Counters>> {
    let text = fs::read_to_string("/proc/net/dev")?;

    for line in text.lines().skip(2) {
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        if name.trim() != interface {
            continue;
        }

        let fields: Vec<u64> = rest
            .split_whitespace()
            .map(|v| v.parse().unwrap_or(0))
            .collect();

        if fields.len() < 9 {
            return Ok(None);
        }

        return Ok(Some(Counters {
            rx: fields[0],
            tx: fields[8],
        }));
    }

    Ok(None)
}