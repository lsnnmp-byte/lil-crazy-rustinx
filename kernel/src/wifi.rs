//! WiFi driver framework.
//! Defines the WiFi device interface and a stub virtual WiFi driver.
//! Real WiFi hardware (e.g. RTL8187, Atheros AR9285) requires register-level
//! programming specific to each chip; this framework makes adding drivers
//! straightforward.

use core::sync::atomic::{AtomicU8, Ordering};

pub const WIFI_MAX_SSID: usize = 32;
pub const WIFI_MAX_BSSID: usize = 6;
pub const WIFI_MAX_KEY: usize = 64;

#[repr(u8)]
pub enum WifiState {
    Disabled = 0,
    Disconnected = 1,
    Scanning = 2,
    Connecting = 3,
    Connected = 4,
}

#[repr(C, packed)]
pub struct WifiScanResult {
    pub ssid: [u8; WIFI_MAX_SSID],
    pub ssid_len: u8,
    pub bssid: [u8; WIFI_MAX_BSSID],
    pub channel: u8,
    pub rssi: i8,
    pub security: u8, // 0=open, 1=WPA2, 2=WPA3
}

#[repr(C, packed)]
pub struct WifiConfig {
    pub ssid: [u8; WIFI_MAX_SSID],
    pub ssid_len: u8,
    pub key: [u8; WIFI_MAX_KEY],
    pub key_len: u8,
}

pub trait WifiDriver {
    fn init(&mut self) -> bool;
    fn scan(&mut self) -> bool;
    fn connect(&mut self, cfg: &WifiConfig) -> bool;
    fn disconnect(&mut self) -> bool;
    fn is_connected(&self) -> bool;
    fn send(&mut self, data: &[u8], port: u16) -> bool;
    fn recv(&mut self, buf: &mut [u8], port: u16) -> Option<usize>;
}

/// Stub virtual WiFi driver — no real hardware, but implements the interface.
/// Used for development and testing. Replace with a real driver for actual
/// WiFi hardware.
pub struct VirtualWifi {
    pub state: AtomicU8,
    pub connected_ssid: [u8; WIFI_MAX_SSID],
}

impl VirtualWifi {
    pub fn new() -> Self {
        Self {
            state: AtomicU8::new(WifiState::Disabled as u8),
            connected_ssid: [0; WIFI_MAX_SSID],
        }
    }
}

impl WifiDriver for VirtualWifi {
    fn init(&mut self) -> bool {
        wifi_info("virtual driver initialized");
        self.state.store(WifiState::Disconnected as u8, Ordering::SeqCst);
        true
    }

    fn scan(&mut self) -> bool {
        wifi_info("scanning (virtual) ...");
        self.state.store(WifiState::Scanning as u8, Ordering::SeqCst);
        true
    }

    fn connect(&mut self, cfg: &WifiConfig) -> bool {
        let ssid = core::str::from_utf8(&cfg.ssid[..cfg.ssid_len as usize]).unwrap_or("?");
        let _ = ssid;
        wifi_info("connecting (virtual)");
        self.state.store(WifiState::Connected as u8, Ordering::SeqCst);
        self.connected_ssid = cfg.ssid;
        true
    }

    fn disconnect(&mut self) -> bool {
        wifi_info("disconnecting (virtual)");
        self.state.store(WifiState::Disconnected as u8, Ordering::SeqCst);
        true
    }

    fn is_connected(&self) -> bool {
        self.state.load(Ordering::SeqCst) == WifiState::Connected as u8
    }

    fn send(&mut self, data: &[u8], port: u16) -> bool {
        let _ = port;
        wifi_info("sending (virtual)");
        true
    }

    fn recv(&mut self, buf: &mut [u8], port: u16) -> Option<usize> {
        // No data in virtual mode
        None
    }
}

fn wifi_info(msg: &str) {
    use crate::vga::Writer;
    let mut w = Writer::new();
    w.write_str("[wifi] ");
    w.write_str(msg);
    w.write_str("\n");
}

fn wifi_info_fixed(prefix: &str, suffix: &str) {
    use crate::vga::Writer;
    let mut w = Writer::new();
    w.write_str("[wifi] ");
    w.write_str(prefix);
    w.write_str(suffix);
    w.write_str("\n");
}

pub static mut WIFI: Option<VirtualWifi> = None;

pub fn wifi_init() {
    unsafe {
        WIFI = Some(VirtualWifi::new());
        WIFI.as_mut().unwrap().init();
    }
}
