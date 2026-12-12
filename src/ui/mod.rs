//! Komponen UI bersama: state aplikasi, penanganan keyboard, warna, dan format angka.

pub mod dashboard;

use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Overview,
    Processes,
    Backup,
}

impl Focus {
    pub fn next(self) -> Self {
        match self {
            Self::Overview => Self::Processes,
            Self::Processes => Self::Backup,
            Self::Backup => Self::Overview,
        }
    }
}

pub struct AppState {
    pub focus: Focus,
    pub selected: usize,
    pub notice: Option<String>,
    pub should_quit: bool,
    pub refresh_requested: bool,
}

impl AppState {
    pub fn new(notice: Option<String>) -> Self {
        Self {
            focus: Focus::Overview,
            selected: 0,
            notice,
            should_quit: false,
            refresh_requested: false,
        }
    }

    /// Menangani satu penekanan tombol. `process_count` dipakai untuk membatasi navigasi.
    pub fn handle_key(&mut self, key: KeyEvent, process_count: usize) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Char('Q') => self.should_quit = true,
            KeyCode::Char('r') | KeyCode::Char('R') => self.refresh_requested = true,
            KeyCode::Char('p') | KeyCode::Char('P') => self.focus = Focus::Processes,
            KeyCode::Char('b') | KeyCode::Char('B') => self.focus = Focus::Backup,
            KeyCode::Tab => self.focus = self.focus.next(),
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::Down => {
                if self.selected + 1 < process_count {
                    self.selected += 1;
                }
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Normal,
    Warning,
    Critical,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Warning => "WARNING",
            Self::Critical => "CRITICAL",
        }
    }
}

/// Menentukan level berdasarkan persentase: di bawah 70 normal, 70–84 warning, 85 ke atas critical.
pub fn level(percent: f64) -> Level {
    if percent >= 85.0 {
        Level::Critical
    } else if percent >= 70.0 {
        Level::Warning
    } else {
        Level::Normal
    }
}

pub fn color(level: Level) -> Color {
    match level {
        Level::Normal => Color::Green,
        Level::Warning => Color::Yellow,
        Level::Critical => Color::Red,
    }
}

/// Bar progres berbasis teks, misalnya untuk setiap core CPU.
pub fn bar(percent: f64, width: usize) -> String {
    let p = percent.clamp(0.0, 100.0);
    let filled = ((p / 100.0) * width as f64).round() as usize;
    format!("[{}{}]", "█".repeat(filled), "░".repeat(width - filled))
}

/// Format byte yang mudah dibaca dengan basis 1024.
pub fn fmt_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;

    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Kecepatan dalam KB/s atau MB/s, ditambah konversi ke Mbps.
pub fn fmt_rate(bytes_per_sec: f64) -> String {
    let kb = bytes_per_sec / 1024.0;
    let mb = kb / 1024.0;
    let mbps = bytes_per_sec * 8.0 / 1_000_000.0;

    let speed = if mb >= 1.0 {
        format!("{mb:.2} MB/s")
    } else {
        format!("{kb:.1} KB/s")
    };
    format!("{speed} ({mbps:.2} Mbps)")
}

/// Format umur backup dalam menit, jam, atau hari.
pub fn fmt_age(age: Duration) -> String {
    let minutes = age.as_secs() / 60;
    if minutes < 60 {
        format!("{minutes} menit")
    } else if minutes < 48 * 60 {
        format!("{} jam", minutes / 60)
    } else {
        format!("{} hari", minutes / (24 * 60))
    }
}