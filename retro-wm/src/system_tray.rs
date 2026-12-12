//! System Tray - WiFi, Bluetooth, Battery, Volume, Notifications, Settings

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::Result;
use dbus::blocking::Connection;
use smithay::{
    reexports::{
        wayland_protocols::wlr::layer_shell::v1::server::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        wayland_server::protocol::wl_surface,
    },
    utils::{Logical, Point, Rectangle, Size},
    wayland::shell::wlr_layer::{Layer, LayerSurface, LayerSurfaceConfigure},
};

use crate::{
    animation::AnimationManager,
    config::Config,
    render::{SystemTrayRenderer, Renderer},
};

pub struct SystemTray {
    pub layer_surface: Option<LayerSurface>,
    pub config: SystemTrayConfig,
    pub items: HashMap<String, TrayItem>,
    pub wifi: WifiManager,
    pub bluetooth: BluetoothManager,
    pub battery: BatteryManager,
    pub volume: VolumeManager,
    pub notifications: NotificationManager,
    pub clock: Clock,
    pub settings_button: SettingsButton,
    pub power_button: PowerButton,
    pub expanded: bool,
    pub geometry: Rectangle<i32, Logical>,
    pub animation: Option<Animation>,
}

#[derive(Debug, Clone)]
pub struct SystemTrayConfig {
    pub height: i32,
    pub item_spacing: i32,
    pub item_padding: i32,
    pub icon_size: Size<i32, Logical>,
    pub popup_width: i32,
    pub animation_duration: u64,
}

impl Default for SystemTrayConfig {
    fn default() -> Self {
        Self {
            height: 32,
            item_spacing: 4,
            item_padding: 8,
            icon_size: Size::from((24, 24)),
            popup_width: 320,
            animation_duration: 150,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TrayItem {
    pub id: String,
    pub title: String,
    pub icon: Option<Vec<u8>>,
    pub menu: Vec<MenuItem>,
    pub status: ItemStatus,
    pub geometry: Rectangle<i32, Logical>,
    pub popup: Option<TrayPopup>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemStatus {
    Normal,
    Warning,
    Error,
    Connected,
    Disconnected,
}

#[derive(Debug, Clone)]
pub struct MenuItem {
    pub label: String,
    pub icon: Option<Vec<u8>>,
    pub action: MenuAction,
    pub enabled: bool,
    pub checkable: bool,
    pub checked: bool,
    pub submenu: Option<Vec<MenuItem>>,
}

#[derive(Debug, Clone)]
pub enum MenuAction {
    Command(String),
    Toggle(String),
    Submenu(String),
    OpenSettings(String),
    Quit,
    None,
}

#[derive(Debug, Clone)]
pub struct TrayPopup {
    pub geometry: Rectangle<i32, Logical>,
    pub items: Vec<MenuItem>,
    pub selected: usize,
}

impl SystemTray {
    pub fn new(display_handle: smithay::reexports::wayland_server::DisplayHandle) -> Self {
        Self {
            layer_surface: None,
            config: SystemTrayConfig::default(),
            items: HashMap::new(),
            wifi: WifiManager::new(),
            bluetooth: BluetoothManager::new(),
            battery: BatteryManager::new(),
            volume: VolumeManager::new(),
            notifications: NotificationManager::new(),
            clock: Clock::new(),
            settings_button: SettingsButton::new(),
            power_button: PowerButton::new(),
            expanded: false,
            geometry: Rectangle::from_loc_and_size((0, 0), (0, 32)),
            animation: None,
        }
    }
    
    pub fn handle_layer_surface(&mut self, surface: LayerSurface) {
        if surface.namespace() == "system_tray" {
            surface.set_layer(Layer::Overlay);
            surface.set_anchor(
                smithay::wayland::shell::wlr_layer::Anchor::RIGHT
                    | smithay::wayland::shell::wlr_layer::Anchor::TOP,
            );
            surface.set_exclusive_zone(0);
            surface.set_keyboard_interactivity(smithay::wayland::shell::wlr_layer::KeyboardInteractivity::OnDemand);
            self.layer_surface = Some(surface);
        }
    }
    
    pub fn update(&mut self) {
        self.wifi.update();
        self.bluetooth.update();
        self.battery.update();
        self.volume.update();
        self.clock.update();
        self.notifications.update();
        
        self.build_items();
    }
    
    fn build_items(&mut self) {
        self.items.clear();
        
        // WiFi
        self.items.insert("wifi".to_string(), TrayItem {
            id: "wifi".to_string(),
            title: self.wifi.current_ssid.clone().unwrap_or("WiFi".to_string()),
            icon: self.wifi.icon(),
            menu: self.wifi.build_menu(),
            status: self.wifi.status(),
            geometry: Rectangle::default(),
            popup: None,
        });
        
        // Bluetooth
        self.items.insert("bluetooth".to_string(), TrayItem {
            id: "bluetooth".to_string(),
            title: "Bluetooth".to_string(),
            icon: self.bluetooth.icon(),
            menu: self.bluetooth.build_menu(),
            status: self.bluetooth.status(),
            geometry: Rectangle::default(),
            popup: None,
        });
        
        // Battery
        self.items.insert("battery".to_string(), TrayItem {
            id: "battery".to_string(),
            title: format!("{}%", self.battery.percentage),
            icon: self.battery.icon(),
            menu: self.battery.build_menu(),
            status: self.battery.status(),
            geometry: Rectangle::default(),
            popup: None,
        });
        
        // Volume
        self.items.insert("volume".to_string(), TrayItem {
            id: "volume".to_string(),
            title: format!("{}%", self.volume.volume),
            icon: self.volume.icon(),
            menu: self.volume.build_menu(),
            status: ItemStatus::Normal,
            geometry: Rectangle::default(),
            popup: None,
        });
        
        // Notifications
        let notif_count = self.notifications.unread_count();
        self.items.insert("notifications".to_string(), TrayItem {
            id: "notifications".to_string(),
            title: if notif_count > 0 { format!("{}", notif_count) } else { "Notifications".to_string() },
            icon: self.notifications.icon(),
            menu: self.notifications.build_menu(),
            status: if notif_count > 0 { ItemStatus::Warning } else { ItemStatus::Normal },
            geometry: Rectangle::default(),
            popup: None,
        });
        
        // Settings
        self.items.insert("settings".to_string(), TrayItem {
            id: "settings".to_string(),
            title: "Settings".to_string(),
            icon: self.settings_button.icon(),
            menu: self.settings_button.build_menu(),
            status: ItemStatus::Normal,
            geometry: Rectangle::default(),
            popup: None,
        });
        
        // Power
        self.items.insert("power".to_string(), TrayItem {
            id: "power".to_string(),
            title: "Power".to_string(),
            icon: self.power_button.icon(),
            menu: self.power_button.build_menu(),
            status: ItemStatus::Normal,
            geometry: Rectangle::default(),
            popup: None,
        });
    }
    
    pub fn relayout(&mut self, taskbar_width: i32) {
        let mut x = taskbar_width - self.config.item_padding;
        let y = self.config.item_padding;
        let item_h = self.config.height - 2 * self.config.item_padding;
        
        // Layout from right to left
        let order = ["power", "settings", "notifications", "volume", "battery", "bluetooth", "wifi"];
        
        for id in order {
            if let Some(item) = self.items.get_mut(id) {
                let w = item_h + 2 * self.config.item_padding;
                x -= w;
                item.geometry = Rectangle::from_loc_and_size(
                    (x, y),
                    (w, item_h),
                );
                x -= self.config.item_spacing;
            }
        }
        
        self.geometry = Rectangle::from_loc_and_size(
            (x, 0),
            (taskbar_width - x, self.config.height),
        );
    }
    
    pub fn handle_pointer(&mut self, pos: Point<f64, Logical>, pressed: bool) -> Option<SystemTrayAction> {
        for (id, item) in &self.items {
            if item.geometry.to_f64().contains(pos) {
                if pressed {
                    // Toggle popup
                    if item.popup.is_some() {
                        item.popup = None;
                    } else {
                        item.popup = Some(TrayPopup {
                            geometry: Rectangle::from_loc_and_size(
                                (item.geometry.loc.x - self.config.popup_width + item.geometry.size.w, item.geometry.loc.y + item.geometry.size.h),
                                (self.config.popup_width, 0), // Height calculated from items
                                item.menu.clone(),
                                selected: 0,
                            });
                        }
                    }
                    return Some(SystemTrayAction::TogglePopup(id.clone()));
                }
                return Some(SystemTrayAction::Hover(id.clone()));
            }
        }
        
        // Check popups
        for (id, item) in &mut self.items {
            if let Some(popup) = &item.popup {
                if popup.geometry.to_f64().contains(pos) {
                    // Handle menu selection
                    for (i, menu_item) in popup.items.iter().enumerate() {
                        let item_geo = Rectangle::from_loc_and_size(
                            (popup.geometry.loc.x, popup.geometry.loc.y + i as i32 * 32),
                            (popup.geometry.size.w, 32),
                        );
                        if item_geo.to_f64().contains(pos) && pressed {
                            return Some(SystemTrayAction::MenuAction(id.clone(), menu_item.action.clone()));
                        }
                    }
                }
            }
        }
        
        None
    }
    
    pub fn render(&self, renderer: &mut Renderer, animation_mgr: &AnimationManager) {
        for item in self.items.values() {
            renderer.draw_tray_item(item);
            
            if let Some(popup) = &item.popup {
                renderer.draw_tray_popup(popup);
            }
        }
        
        // Clock (separate, on the left of tray)
        renderer.draw_clock(&self.clock, self.clock.geometry);
    }
}

#[derive(Debug, Clone)]
pub enum SystemTrayAction {
    TogglePopup(String),
    Hover(String),
    MenuAction(String, MenuAction),
}

// WiFi Manager using NetworkManager D-Bus
pub struct WifiManager {
    pub enabled: bool,
    pub connected: bool,
    pub current_ssid: Option<String>,
    pub signal_strength: i32,
    pub networks: Vec<WifiNetwork>,
    pub connection: Option<Connection>,
}

#[derive(Debug, Clone)]
pub struct WifiNetwork {
    pub ssid: String,
    pub bssid: String,
    pub signal: i32,
    pub security: String,
    pub connected: bool,
    pub saved: bool,
}

impl WifiManager {
    pub fn new() -> Self {
        let connection = Connection::new_system().ok();
        
        Self {
            enabled: true,
            connected: false,
            current_ssid: None,
            signal_strength: 0,
            networks: Vec::new(),
            connection,
        }
    }
    
    pub fn update(&mut self) {
        if let Some(conn) = &self.connection {
            // Query NetworkManager via D-Bus
            // This is a simplified version - real implementation would use NM D-Bus API
            self.scan_networks();
        }
    }
    
    fn scan_networks(&mut self) {
        // Simulated - real implementation uses NM D-Bus
        self.networks = vec![
            WifiNetwork { ssid: "HomeNetwork".into(), bssid: "aa:bb:cc:dd:ee:ff".into(), signal: 85, security: "WPA2".into(), connected: true, saved: true },
            WifiNetwork { ssid: "GuestNetwork".into(), bssid: "11:22:33:44:55:66".into(), signal: 45, security: "WPA2".into(), connected: false, saved: true },
            WifiNetwork { ssid: "CoffeeShop".into(), bssid: "77:88:99:aa:bb:cc".into(), signal: 60, security: "Open".into(), connected: false, saved: false },
        ];
        
        self.current_ssid = self.networks.iter().find(|n| n.connected).map(|n| n.ssid.clone());
        self.connected = self.current_ssid.is_some();
        self.signal_strength = self.networks.iter().find(|n| n.connected).map(|n| n.signal).unwrap_or(0);
    }
    
    pub fn icon(&self) -> Option<Vec<u8>> {
        // Return appropriate icon based on signal strength
        let icon_name = if !self.enabled {
            "network-wireless-disabled"
        } else if !self.connected {
            "network-wireless-offline"
        } else if self.signal_strength > 75 {
            "network-wireless-signal-excellent"
        } else if self.signal_strength > 50 {
            "network-wireless-signal-good"
        } else if self.signal_strength > 25 {
            "network-wireless-signal-ok"
        } else {
            "network-wireless-signal-weak"
        };
        load_icon(icon_name)
    }
    
    pub fn status(&self) -> ItemStatus {
        if !self.enabled { ItemStatus::Error }
        else if self.connected { ItemStatus::Connected }
        else { ItemStatus::Disconnected }
    }
    
    pub fn build_menu(&self) -> Vec<MenuItem> {
        let mut items = vec![
            MenuItem {
                label: if self.enabled { "Disable WiFi" } else { "Enable WiFi" }.to_string(),
                icon: load_icon(if self.enabled { "network-wireless" } else { "network-wireless-disabled" }),
                action: MenuAction::Toggle("wifi_enabled".to_string()),
                enabled: true,
                checkable: true,
                checked: self.enabled,
                submenu: None,
            },
            MenuItem {
                label: "Select Network".to_string(),
                icon: load_icon("network-wireless"),
                action: MenuAction::Submenu("wifi_networks".to_string()),
                enabled: self.enabled,
                checkable: false,
                checked: false,
                submenu: None,
            },
        ];
        
        // Add networks as submenu
        let mut network_items = Vec::new();
        for net in &self.networks {
            network_items.push(MenuItem {
                label: format!("{} {}%", net.ssid, net.signal),
                icon: load_icon("network-wireless"),
                action: if net.connected {
                    MenuAction::Command(format!("nmcli con down {}", net.ssid))
                } else if net.saved {
                    MenuAction::Command(format!("nmcli con up {}", net.ssid))
                } else {
                    MenuAction::Command(format!("nmcli dev wifi connect {}", net.ssid))
                },
                enabled: self.enabled,
                checkable: true,
                checked: net.connected,
                submenu: None,
            });
        }
        
        if !network_items.is_empty() {
            items.push(MenuItem {
                label: "Networks".to_string(),
                icon: None,
                action: MenuAction::Submenu("wifi_networks".to_string()),
                enabled: self.enabled,
                checkable: false,
                checked: false,
                submenu: Some(network_items),
            });
        }
        
        items.push(MenuItem {
            label: "Network Settings".to_string(),
            icon: load_icon("preferences-system-network"),
            action: MenuAction::OpenSettings("network".to_string()),
            enabled: true,
            checkable: false,
            checked: false,
            submenu: None,
        });
        
        items
    }
}

// Bluetooth Manager
pub struct BluetoothManager {
    pub enabled: bool,
    pub powered: bool,
    pub discoverable: bool,
    pub devices: Vec<BluetoothDevice>,
    pub connection: Option<Connection>,
}

#[derive(Debug, Clone)]
pub struct BluetoothDevice {
    pub name: String,
    pub address: String,
    pub connected: bool,
    pub paired: bool,
    pub device_type: String,
}

impl BluetoothManager {
    pub fn new() -> Self {
        Self {
            enabled: true,
            powered: true,
            discoverable: false,
            devices: Vec::new(),
            connection: Connection::new_system().ok(),
        }
    }
    
    pub fn update(&mut self) {
        // Query BlueZ via D-Bus
    }
    
    pub fn icon(&self) -> Option<Vec<u8>> {
        let name = if !self.enabled { "bluetooth-disabled" }
        else if !self.powered { "bluetooth-off" }
        else { "bluetooth" };
        load_icon(name)
    }
    
    pub fn status(&self) -> ItemStatus {
        if !self.enabled { ItemStatus::Error }
        else if self.devices.iter().any(|d| d.connected) { ItemStatus::Connected }
        else { ItemStatus::Normal }
    }
    
    pub fn build_menu(&self) -> Vec<MenuItem> {
        vec![
            MenuItem { label: "Enable Bluetooth".into(), icon: load_icon("bluetooth"), action: MenuAction::Toggle("bluetooth_enabled".into()), enabled: true, checkable: true, checked: self.enabled, submenu: None },
            MenuItem { label: "Make Discoverable".into(), icon: load_icon("bluetooth"), action: MenuAction::Toggle("bluetooth_discoverable".into()), enabled: self.enabled, checkable: true, checked: self.discoverable, submenu: None },
            MenuItem { label: "Bluetooth Settings".into(), icon: load_icon("preferences-system-bluetooth"), action: MenuAction::OpenSettings("bluetooth".into()), enabled: true, checkable: false, checked: false, submenu: None },
        ]
    }
}

// Battery Manager
pub struct BatteryManager {
    pub percentage: i32,
    pub charging: bool,
    pub time_remaining: Option<Duration>,
    pub health: BatteryHealth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryHealth {
    Good,
    Fair,
    Poor,
    Unknown,
}

impl BatteryManager {
    pub fn new() -> Self {
        Self {
            percentage: 100,
            charging: false,
            time_remaining: None,
            health: BatteryHealth::Good,
        }
    }
    
    pub fn update(&mut self) {
        // Read from /sys/class/power_supply/BAT0
        if let Ok(capacity) = std::fs::read_to_string("/sys/class/power_supply/BAT0/capacity") {
            self.percentage = capacity.trim().parse().unwrap_or(100);
        }
        if let Ok(status) = std::fs::read_to_string("/sys/class/power_supply/BAT0/status") {
            self.charging = status.trim() == "Charging";
        }
    }
    
    pub fn icon(&self) -> Option<Vec<u8>> {
        let name = if self.charging {
            "battery-charging"
        } else if self.percentage > 90 {
            "battery-full"
        } else if self.percentage > 60 {
            "battery-good"
        } else if self.percentage > 30 {
            "battery-low"
        } else if self.percentage > 10 {
            "battery-caution"
        } else {
            "battery-empty"
        };
        load_icon(name)
    }
    
    pub fn status(&self) -> ItemStatus {
        if self.percentage < 10 { ItemStatus::Error }
        else if self.percentage < 30 { ItemStatus::Warning }
        else { ItemStatus::Normal }
    }
    
    pub fn build_menu(&self) -> Vec<MenuItem> {
        vec![
            MenuItem { label: format!("Battery: {}%{}", self.percentage, if self.charging { " (Charging)" } else { "" }), icon: self.icon(), action: MenuAction::None, enabled: false, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Power Settings".into(), icon: load_icon("preferences-system-power"), action: MenuAction::OpenSettings("power".into()), enabled: true, checkable: false, checked: false, submenu: None },
        ]
    }
}

// Volume Manager (PipeWire/WirePlumber)
pub struct VolumeManager {
    pub volume: i32,
    pub muted: bool,
    pub default_sink: String,
    pub sinks: Vec<AudioSink>,
}

#[derive(Debug, Clone)]
pub struct AudioSink {
    pub name: String,
    pub description: String,
    pub volume: i32,
    pub muted: bool,
    pub default: bool,
}

impl VolumeManager {
    pub fn new() -> Self {
        Self {
            volume: 75,
            muted: false,
            default_sink: String::new(),
            sinks: Vec::new(),
        }
    }
    
    pub fn update(&mut self) {
        // Use wpctl or pactl to get volume info
        if let Ok(output) = std::process::Command::new("wpctl").args(["get-volume", "@DEFAULT_AUDIO_SINK@"]).output() {
            let out = String::from_utf8_lossy(&output.stdout);
            // Parse: "Volume: 0.75" or "Volume: 0.75 [MUTED]"
            if let Some(vol_str) = out.split_whitespace().nth(1) {
                self.volume = (vol_str.parse::<f32>().unwrap_or(0.75) * 100.0) as i32;
                self.muted = out.contains("[MUTED]");
            }
        }
    }
    
    pub fn icon(&self) -> Option<Vec<u8>> {
        let name = if self.muted {
            "audio-volume-muted"
        } else if self.volume > 66 {
            "audio-volume-high"
        } else if self.volume > 33 {
            "audio-volume-medium"
        } else if self.volume > 0 {
            "audio-volume-low"
        } else {
            "audio-volume-muted"
        };
        load_icon(name)
    }
    
    pub fn build_menu(&self) -> Vec<MenuItem> {
        vec![
            MenuItem { label: format!("Volume: {}%{}", self.volume, if self.muted { " (Muted)" } else { "" }), icon: self.icon(), action: MenuAction::None, enabled: false, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Mute".into(), icon: load_icon("audio-volume-muted"), action: MenuAction::Toggle("audio_muted".into()), enabled: true, checkable: true, checked: self.muted, submenu: None },
            MenuItem { label: "Sound Settings".into(), icon: load_icon("preferences-sound"), action: MenuAction::OpenSettings("sound".into()), enabled: true, checkable: false, checked: false, submenu: None },
        ]
    }
}

// Notification Manager
pub struct NotificationManager {
    pub notifications: Vec<Notification>,
    pub history: Vec<Notification>,
    pub do_not_disturb: bool,
}

#[derive(Debug, Clone)]
pub struct Notification {
    pub id: u32,
    pub app_name: String,
    pub app_icon: Option<Vec<u8>>,
    pub summary: String,
    pub body: String,
    pub icon: Option<Vec<u8>>,
    pub urgency: Urgency,
    pub timestamp: SystemTime,
    pub actions: Vec<NotificationAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    Low,
    Normal,
    Critical,
}

#[derive(Debug, Clone)]
pub struct NotificationAction {
    pub label: String,
    pub action: String,
}

impl NotificationManager {
    pub fn new() -> Self {
        Self {
            notifications: Vec::new(),
            history: Vec::new(),
            do_not_disturb: false,
        }
    }
    
    pub fn update(&mut self) {
        // Listen on D-Bus for notifications (org.freedesktop.Notifications)
    }
    
    pub fn unread_count(&self) -> usize {
        self.notifications.iter().filter(|n| !n.body.is_empty()).count()
    }
    
    pub fn icon(&self) -> Option<Vec<u8>> {
        if self.do_not_disturb {
            load_icon("notifications-off")
        } else if self.unread_count() > 0 {
            load_icon("notifications-active")
        } else {
            load_icon("notifications")
        }
    }
    
    pub fn build_menu(&self) -> Vec<MenuItem> {
        let mut items = vec![
            MenuItem { label: if self.do_not_disturb { "Disable Do Not Disturb" } else { "Enable Do Not Disturb" }.into(), icon: load_icon(if self.do_not_disturb { "notifications-off" } else { "notifications" }), action: MenuAction::Toggle("dnd".into()), enabled: true, checkable: true, checked: self.do_not_disturb, submenu: None },
            MenuItem { label: "Clear All".into(), icon: load_icon("edit-clear"), action: MenuAction::Command("notify-send --clear".into()), enabled: !self.notifications.is_empty(), checkable: false, checked: false, submenu: None },
            MenuItem { label: "Notification Settings".into(), icon: load_icon("preferences-system-notifications"), action: MenuAction::OpenSettings("notifications".into()), enabled: true, checkable: false, checked: false, submenu: None },
        ];
        
        // Recent notifications
        for notif in self.notifications.iter().rev().take(5) {
            items.push(MenuItem {
                label: format!("{}: {}", notif.app_name, notif.summary),
                icon: notif.app_icon.clone(),
                action: MenuAction::None,
                enabled: false,
                checkable: false,
                checked: false,
                submenu: None,
            });
        }
        
        items
    }
}

// Clock
pub struct Clock {
    pub format: String,
    pub show_seconds: bool,
    pub show_date: bool,
    pub time: String,
    pub date: String,
    pub geometry: Rectangle<i32, Logical>,
}

impl Clock {
    pub fn new() -> Self {
        Self {
            format: "%H:%M".to_string(),
            show_seconds: false,
            show_date: true,
            time: String::new(),
            date: String::new(),
            geometry: Rectangle::from_loc_and_size((0, 0), (120, 32)),
        }
    }
    
    pub fn update(&mut self) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let dt = chrono::DateTime::<chrono::Local>::from(std::time::UNIX_EPOCH + Duration::from_secs(now));
        self.time = dt.format(&self.format).to_string();
        if self.show_date {
            self.date = dt.format("%a %b %d").to_string();
        }
    }
}

// Settings Button
pub struct SettingsButton {
    pub geometry: Rectangle<i32, Logical>,
}

impl SettingsButton {
    pub fn new() -> Self {
        Self { geometry: Rectangle::default() }
    }
    
    pub fn icon(&self) -> Option<Vec<u8>> {
        load_icon("preferences-system")
    }
    
    pub fn build_menu(&self) -> Vec<MenuItem> {
        vec![
            MenuItem { label: "Display".into(), icon: load_icon("preferences-desktop-display"), action: MenuAction::OpenSettings("display".into()), enabled: true, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Network".into(), icon: load_icon("preferences-system-network"), action: MenuAction::OpenSettings("network".into()), enabled: true, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Bluetooth".into(), icon: load_icon("preferences-system-bluetooth"), action: MenuAction::OpenSettings("bluetooth".into()), enabled: true, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Power".into(), icon: load_icon("preferences-system-power"), action: MenuAction::OpenSettings("power".into()), enabled: true, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Sound".into(), icon: load_icon("preferences-sound"), action: MenuAction::OpenSettings("sound".into()), enabled: true, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Keyboard".into(), icon: load_icon("preferences-desktop-keyboard"), action: MenuAction::OpenSettings("keyboard".into()), enabled: true, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Appearance".into(), icon: load_icon("preferences-desktop-theme"), action: MenuAction::OpenSettings("appearance".into()), enabled: true, checkable: false, checked: false, submenu: None },
            MenuItem { label: "All Settings".into(), icon: load_icon("preferences-system"), action: MenuAction::OpenSettings("all".into()), enabled: true, checkable: false, checked: false, submenu: None },
        ]
    }
}

// Power Button
pub struct PowerButton {
    pub geometry: Rectangle<i32, Logical>,
}

impl PowerButton {
    pub fn new() -> Self {
        Self { geometry: Rectangle::default() }
    }
    
    pub fn icon(&self) -> Option<Vec<u8>> {
        load_icon("system-shutdown")
    }
    
    pub fn build_menu(&self) -> Vec<MenuItem> {
        vec![
            MenuItem { label: "Lock".into(), icon: load_icon("system-lock-screen"), action: MenuAction::Command("loginctl lock-session".into()), enabled: true, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Logout".into(), icon: load_icon("system-log-out"), action: MenuAction::Command("loginctl terminate-session $XDG_SESSION_ID".into()), enabled: true, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Suspend".into(), icon: load_icon("system-suspend"), action: MenuAction::Command("systemctl suspend".into()), enabled: true, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Hibernate".into(), icon: load_icon("system-hibernate"), action: MenuAction::Command("systemctl hibernate".into()), enabled: true, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Reboot".into(), icon: load_icon("system-reboot"), action: MenuAction::Command("systemctl reboot".into()), enabled: true, checkable: false, checked: false, submenu: None },
            MenuItem { label: "Shutdown".into(), icon: load_icon("system-shutdown"), action: MenuAction::Command("systemctl poweroff".into()), enabled: true, checkable: false, checked: false, submenu: None },
        ]
    }
}

// Icon loading helper
fn load_icon(name: &str) -> Option<Vec<u8>> {
    let dirs = vec![
        "/usr/share/icons/hicolor/24x24/apps",
        "/usr/share/icons/hicolor/24x24/status",
        "/usr/share/icons/hicolor/24x24/devices",
        "/usr/share/icons/Adwaita/24x24/apps",
        "/usr/share/icons/Adwaita/24x24/status",
        "/usr/share/icons/Adwaita/24x24/devices",
        "/usr/share/pixmaps",
    ];
    
    for dir in dirs {
        for ext in ["png", "svg"] {
            let path = std::path::Path::new(dir).join(format!("{}.{}", name, ext));
            if path.exists() {
                return std::fs::read(path).ok();
            }
        }
    }
    None
}

// Animation helper
struct Animation {
    start: f64,
    target: f64,
    duration: Duration,
    elapsed: Duration,
    easing: fn(f64) -> f64,
}

impl Animation {
    fn new(start: f64, target: f64, duration: Duration, easing: fn(f64) -> f64) -> Self {
        Self { start, target, duration, elapsed: Duration::ZERO, easing }
    }
    fn current(&self) -> f64 {
        let t = (self.elapsed.as_secs_f64() / self.duration.as_secs_f64()).min(1.0);
        self.start + (self.target - self.start) * (self.easing)(t)
    }
    fn ease_out_cubic(t: f64) -> f64 { 1.0 - (1.0 - t).powi(3) }
    fn ease_in_cubic(t: f64) -> f64 { t.powi(3) }
}