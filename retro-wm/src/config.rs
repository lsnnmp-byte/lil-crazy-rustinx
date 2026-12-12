//! Configuration system for RetroOS

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use anyhow::Result;
use config::{Config, ConfigError, Environment, File, FileFormat};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use toml;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub general: GeneralConfig,
    pub window: WindowConfig,
    pub taskbar: TaskbarConfig,
    pub start_menu: StartMenuConfig,
    pub system_tray: SystemTrayConfig,
    pub workspace: WorkspaceConfig,
    pub input: InputConfig,
    pub appearance: AppearanceConfig,
    pub animations: AnimationConfig,
    pub xwayland: XWaylandConfig,
    pub seat: SeatConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub log_level: String,
    pub auto_start: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowConfig {
    pub border_width: i32,
    pub titlebar_height: i32,
    pub button_size: (i32, i32),
    pub gap: i32,
    pub snap_distance: i32,
    pub focus_follows_mouse: bool,
    pub click_to_focus: bool,
    pub raise_on_focus: bool,
    pub smart_borders: bool,
    pub round_corners: bool,
    pub corner_radius: i32,
    pub drop_shadow: bool,
    pub shadow_size: i32,
    pub shadow_opacity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskbarConfig {
    pub enabled: bool,
    pub position: TaskbarPosition,
    pub height: i32,
    pub auto_hide: bool,
    pub show_window_titles: bool,
    pub group_similar: bool,
    pub icon_size: (i32, i32),
    pub padding: i32,
    pub spacing: i32,
    pub clock_format: String,
    pub clock_show_seconds: bool,
    pub clock_show_date: bool,
    pub workspace_indicator: bool,
    pub pinned_apps: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskbarPosition {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartMenuConfig {
    pub enabled: bool,
    pub width: i32,
    pub height: i32,
    pub margin: i32,
    pub padding: i32,
    pub category_width: i32,
    pub app_icon_size: (i32, i32),
    pub animation_duration: u64,
    pub blur_background: bool,
    pub show_recent: bool,
    pub recent_count: usize,
    pub show_power: bool,
    pub show_settings: bool,
    pub search_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemTrayConfig {
    pub enabled: bool,
    pub height: i32,
    pub item_spacing: i32,
    pub item_padding: i32,
    pub icon_size: (i32, i32),
    pub popup_width: i32,
    pub animation_duration: u64,
    pub show_wifi: bool,
    pub show_bluetooth: bool,
    pub show_battery: bool,
    pub show_volume: bool,
    pub show_notifications: bool,
    pub show_clock: bool,
    pub show_power: bool,
    pub show_settings: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceConfig {
    pub count: usize,
    pub names: Vec<String>,
    pub default_layout: Layout,
    pub persistent: bool,
    pub wrap_navigation: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    Tiling,
    Floating,
    Monocle,
    Deck,
    Grid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputConfig {
    pub keyboard: KeyboardConfig,
    pub pointer: PointerConfig,
    pub touch: TouchConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardConfig {
    pub layout: String,
    pub variant: Option<String>,
    pub options: Vec<String>,
    pub repeat_rate: i32,
    pub repeat_delay: i32,
    pub numlock_on: bool,
    pub capslock_behavior: CapsLockBehavior,
    pub compose_key: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CapsLockBehavior {
    Default,
    Escape,
    Ctrl,
    Super,
    Disabled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PointerConfig {
    pub acceleration: f32,
    pub sensitivity: f32,
    pub natural_scroll: bool,
    pub tap_to_click: bool,
    pub tap_and_drag: bool,
    pub disable_while_typing: bool,
    pub left_handed: bool,
    pub scroll_method: ScrollMethod,
    pub scroll_button: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScrollMethod {
    TwoFinger,
    Edge,
    Button,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TouchConfig {
    pub enabled: bool,
    pub tap_to_click: bool,
    pub tap_and_drag: bool,
    pub drag_lock: bool,
    pub rotation: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppearanceConfig {
    pub theme: String,
    pub theme_variant: ThemeVariant,
    pub font_family: String,
    pub font_size: f32,
    pub monospace_font: String,
    pub monospace_size: f32,
    pub icon_theme: String,
    pub cursor_theme: String,
    pub cursor_size: i32,
    pub enable_blur: bool,
    pub blur_sigma: f32,
    pub corner_radius: i32,
    pub window_opacity: f32,
    pub inactive_opacity: f32,
    pub wallpaper: Option<WallpaperConfig>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeVariant {
    Light,
    Dark,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimationConfig {
    pub enabled: bool,
    pub duration: u64,
    pub easing: EasingType,
    pub window_open: bool,
    pub window_close: bool,
    pub window_minimize: bool,
    pub window_maximize: bool,
    pub workspace_switch: bool,
    pub taskbar_show: bool,
    pub start_menu: bool,
    pub tooltip: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EasingType {
    Linear,
    EaseInOutCubic,
    EaseOutCubic,
    EaseInCubic,
    EaseOutExpo,
    EaseInOutExpo,
    Spring,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XWaylandConfig {
    pub enabled: bool,
    pub lazy: bool,
    pub scale: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeatConfig {
    pub name: String,
    pub keyboard: String,
    pub pointer: String,
    pub touch: String,
}

impl Default for Config {
    fn default() -> Self {
        let proj_dirs = ProjectDirs::from("org", "RetroOS", "retro-wm")
            .expect("Could not determine config directories");
        
        Self {
            general: GeneralConfig {
                config_dir: proj_dirs.config_dir().to_path_buf(),
                data_dir: proj_dirs.data_dir().to_path_buf(),
                cache_dir: proj_dirs.cache_dir().to_path_buf(),
                log_level: "info".to_string(),
                auto_start: vec![],
            },
            window: WindowConfig {
                border_width: 2,
                titlebar_height: 32,
                button_size: (28, 28),
                gap: 8,
                snap_distance: 20,
                focus_follows_mouse: false,
                click_to_focus: true,
                raise_on_focus: true,
                smart_borders: true,
                round_corners: true,
                corner_radius: 8,
                drop_shadow: true,
                shadow_size: 16,
                shadow_opacity: 0.3,
            },
            taskbar: TaskbarConfig {
                enabled: true,
                position: TaskbarPosition::Bottom,
                height: 48,
                auto_hide: false,
                show_window_titles: true,
                group_similar: true,
                icon_size: (32, 32),
                padding: 8,
                spacing: 4,
                clock_format: "%H:%M".to_string(),
                clock_show_seconds: false,
                clock_show_date: true,
                workspace_indicator: true,
                pinned_apps: vec![
                    "org.gnome.Nautilus".to_string(),
                    "org.gnome.Terminal".to_string(),
                    "chromium".to_string(),
                    "firefox".to_string(),
                    "code".to_string(),
                    "org.gnome.TextEditor".to_string(),
                    "org.gnome.Calculator".to_string(),
                    "org.gnome.gedit".to_string(),
                ],
            },
            start_menu: StartMenuConfig {
                enabled: true,
                width: 500,
                height: 600,
                margin: 16,
                padding: 16,
                category_width: 180,
                app_icon_size: (48, 48),
                animation_duration: 200,
                blur_background: true,
                show_recent: true,
                recent_count: 10,
                show_power: true,
                show_settings: true,
                search_enabled: true,
            },
            system_tray: SystemTrayConfig {
                enabled: true,
                height: 32,
                item_spacing: 4,
                item_padding: 8,
                icon_size: (24, 24),
                popup_width: 320,
                animation_duration: 150,
                show_wifi: true,
                show_bluetooth: true,
                show_battery: true,
                show_volume: true,
                show_notifications: true,
                show_clock: true,
                show_power: true,
                show_settings: true,
            },
            workspace: WorkspaceConfig {
                count: 10,
                names: (1..=10).map(|i| format!("Workspace {}", i)).collect(),
                default_layout: Layout::Tiling,
                persistent: true,
                wrap_navigation: true,
            },
            input: InputConfig {
                keyboard: KeyboardConfig {
                    layout: "us".to_string(),
                    variant: None,
                    options: vec![],
                    repeat_rate: 25,
                    repeat_delay: 600,
                    numlock_on: true,
                    capslock_behavior: CapsLockBehavior::Default,
                    compose_key: Some("ralt".to_string()),
                },
                pointer: PointerConfig {
                    acceleration: 0.0,
                    sensitivity: 1.0,
                    natural_scroll: false,
                    tap_to_click: true,
                    tap_and_drag: true,
                    disable_while_typing: true,
                    left_handed: false,
                    scroll_method: ScrollMethod::TwoFinger,
                    scroll_button: None,
                },
                touch: TouchConfig {
                    enabled: true,
                    tap_to_click: true,
                    tap_and_drag: true,
                    drag_lock: false,
                    rotation: 0.0,
                },
            },
            appearance: AppearanceConfig {
                theme: "catppuccin-mocha".to_string(),
                theme_variant: ThemeVariant::Dark,
                font_family: "JetBrains Mono".to_string(),
                font_size: 11.0,
                monospace_font: "JetBrains Mono".to_string(),
                monospace_size: 11.0,
                icon_theme: "Papirus-Dark".to_string(),
                cursor_theme: "Bibata-Modern-Classic".to_string(),
                cursor_size: 24,
                enable_blur: true,
                blur_sigma: 30.0,
                corner_radius: 8,
                window_opacity: 1.0,
                inactive_opacity: 0.9,
                wallpaper: Some(WallpaperConfig::default()),
            },
            animations: AnimationConfig {
                enabled: true,
                duration: 150,
                easing: EasingType::EaseOutCubic,
                window_open: true,
                window_close: true,
                window_minimize: true,
                window_maximize: true,
                workspace_switch: true,
                taskbar_show: true,
                start_menu: true,
                tooltip: true,
            },
            xwayland: XWaylandConfig {
                enabled: true,
                lazy: true,
                scale: 1.0,
            },
            seat: SeatConfig {
                name: "seat0".to_string(),
                keyboard: "default".to_string(),
                pointer: "default".to_string(),
                touch: "default".to_string(),
            },
        }
    }
}

impl Config {
    pub fn load() -> Result<Self> {
        let proj_dirs = ProjectDirs::from("org", "RetroOS", "retro-wm")
            .expect("Could not determine config directories");
        
        let config_dir = proj_dirs.config_dir();
        std::fs::create_dir_all(config_dir)?;
        
        let config_file = config_dir.join("config.toml");
        
        let mut builder = Config::builder()
            .add_source(File::from(config_file).required(false))
            .add_source(Environment::with_prefix("RETRO_WM").separator("__"))
            .set_default("general.config_dir", config_dir.to_string_lossy().to_string())?
            .set_default("general.data_dir", proj_dirs.data_dir().to_string_lossy().to_string())?
            .set_default("general.cache_dir", proj_dirs.cache_dir().to_string_lossy().to_string())?;
        
        // Set all defaults
        let defaults = Self::default();
        let defaults_toml = toml::to_string(&defaults)?;
        for (key, value) in toml::from_str::<toml::Value>(&defaults_toml)?.as_table().unwrap() {
            builder = builder.set_default(key, value.clone())?;
        }
        
        let config = builder.build()?;
        let mut cfg: Config = config.try_deserialize()?;
        
        // Ensure directories exist
        std::fs::create_dir_all(&cfg.general.config_dir)?;
        std::fs::create_dir_all(&cfg.general.data_dir)?;
        std::fs::create_dir_all(&cfg.general.cache_dir)?;
        
        Ok(cfg)
    }
    
    pub fn save(&self) -> Result<()> {
        let proj_dirs = ProjectDirs::from("org", "RetroOS", "retro-wm")
            .expect("Could not determine config directories");
        
        let config_file = proj_dirs.config_dir().join("config.toml");
        let toml = toml::to_string_pretty(self)?;
        std::fs::write(config_file, toml)?;
        Ok(())
    }
    
    pub fn get_theme(&self) -> crate::render::Theme {
        // Load theme from file or return built-in
        crate::render::Theme::default()
    }
}

// Keybindings configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keybindings {
    pub bindings: HashMap<String, Action>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Action {
    Spawn { command: String },
    KillWindow,
    ToggleFullscreen,
    ToggleMaximize,
    Minimize,
    Move { x: i32, y: i32 },
    Resize { w: i32, h: i32 },
    MoveToWorkspace { workspace: usize },
    MoveToWorkspaceRelative { delta: i32 },
    SwitchWorkspace { workspace: usize },
    SwitchWorkspaceRelative { delta: i32 },
    SwitchToLastWorkspace,
    ToggleTiling,
    ToggleFloating,
    ToggleStartMenu,
    ToggleTaskbar,
    ShowRunDialog,
    LockSession,
    Logout,
    Suspend,
    Reboot,
    Shutdown,
    ReloadConfig,
    QuitWM,
}

impl Default for Keybindings {
    fn default() -> Self {
        let mut bindings = HashMap::new();
        
        // Window management
        bindings.insert("Super+Q".to_string(), Action::KillWindow);
        bindings.insert("Super+F".to_string(), Action::ToggleFullscreen);
        bindings.insert("Super+M".to_string(), Action::ToggleMaximize);
        bindings.insert("Super+N".to_string(), Action::Minimize);
        bindings.insert("Super+Shift+F".to_string(), Action::ToggleFloating);
        
        // Workspace navigation
        for i in 1..=10 {
            bindings.insert(format!("Super+{}", i % 10), Action::SwitchWorkspace { workspace: i - 1 });
            bindings.insert(format!("Super+Shift+{}", i % 10), Action::MoveToWorkspace { workspace: i - 1 });
        }
        bindings.insert("Super+Tab".to_string(), Action::SwitchToLastWorkspace);
        bindings.insert("Super+Left".to_string(), Action::SwitchWorkspaceRelative { delta: -1 });
        bindings.insert("Super+Right".to_string(), Action::SwitchWorkspaceRelative { delta: 1 });
        bindings.insert("Super+Shift+Left".to_string(), Action::MoveToWorkspaceRelative { delta: -1 });
        bindings.insert("Super+Shift+Right".to_string(), Action::MoveToWorkspaceRelative { delta: 1 });
        
        // System
        bindings.insert("Super".to_string(), Action::ToggleStartMenu);
        bindings.insert("Super+R".to_string(), Action::ShowRunDialog);
        bindings.insert("Super+Shift+R".to_string(), Action::ReloadConfig);
        bindings.insert("Super+Shift+Q".to_string(), Action::QuitWM);
        bindings.insert("Super+L".to_string(), Action::LockSession);
        bindings.insert("Super+Shift+L".to_string(), Action::Logout);
        
        // Apps
        bindings.insert("Super+Return".to_string(), Action::Spawn { command: "foot".to_string() });
        bindings.insert("Super+E".to_string(), Action::Spawn { command: "nautilus".to_string() });
        bindings.insert("Super+B".to_string(), Action::Spawn { command: "firefox".to_string() });
        
        Self { bindings }
    }
}