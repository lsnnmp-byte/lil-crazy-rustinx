//! Start Menu (Super key) - Apps, Settings, Power, Search

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use anyhow::Result;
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
    render::{StartMenuRenderer, Renderer},
    system_tray::SystemTray,
};

pub struct StartMenu {
    pub layer_surface: Option<LayerSurface>,
    pub config: StartMenuConfig,
    pub apps: Vec<AppEntry>,
    pub categories: Vec<AppCategory>,
    pub recent_apps: Vec<AppEntry>,
    pub search_query: String,
    pub filtered_apps: Vec<AppEntry>,
    pub selected_index: usize,
    pub hovered_category: Option<usize>,
    pub hovered_app: Option<usize>,
    pub show_power_menu: bool,
    pub show_settings: bool,
    pub geometry: Rectangle<i32, Logical>,
    pub animation: Option<Animation>,
    pub open: bool,
}

#[derive(Debug, Clone)]
pub struct StartMenuConfig {
    pub width: i32,
    pub height: i32,
    pub margin: i32,
    pub padding: i32,
    pub category_width: i32,
    pub app_icon_size: Size<i32, Logical>,
    pub animation_duration: u64,
    pub blur_background: bool,
}

impl Default for StartMenuConfig {
    fn default() -> Self {
        Self {
            width: 500,
            height: 600,
            margin: 16,
            padding: 16,
            category_width: 180,
            app_icon_size: Size::from((48, 48)),
            animation_duration: 200,
            blur_background: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub comment: Option<String>,
    pub icon: Option<Vec<u8>>,
    pub exec: String,
    pub terminal: bool,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    pub startup_notify: bool,
    pub no_display: bool,
    pub geometry: Rectangle<i32, Logical>,
    pub score: f32, // For search ranking
}

#[derive(Debug, Clone)]
pub struct AppCategory {
    pub name: String,
    pub icon: Option<Vec<u8>>,
    pub apps: Vec<AppEntry>,
    pub expanded: bool,
    pub geometry: Rectangle<i32, Logical>,
}

impl StartMenu {
    pub fn new(display_handle: smithay::reexports::wayland_server::DisplayHandle) -> Self {
        Self {
            layer_surface: None,
            config: StartMenuConfig::default(),
            apps: Vec::new(),
            categories: Vec::new(),
            recent_apps: Vec::new(),
            search_query: String::new(),
            filtered_apps: Vec::new(),
            selected_index: 0,
            hovered_category: None,
            hovered_app: None,
            show_power_menu: false,
            show_settings: false,
            geometry: Rectangle::from_loc_and_size((0, 0), (500, 600)),
            animation: None,
            open: false,
        }
    }
    
    pub fn handle_layer_surface(&mut self, surface: LayerSurface) {
        if surface.namespace() == "start_menu" {
            surface.set_layer(Layer::Top);
            surface.set_anchor(
                smithay::wayland::shell::wlr_layer::Anchor::LEFT
                    | smithay::wayland::shell::wlr_layer::Anchor::BOTTOM,
            );
            surface.set_exclusive_zone(0);
            surface.set_keyboard_interactivity(smithay::wayland::shell::wlr_layer::KeyboardInteractivity::Exclusive);
            self.layer_surface = Some(surface);
        }
    }
    
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.animate_open();
            self.populate_apps();
        } else {
            self.animate_close();
        }
    }
    
    pub fn is_open(&self) -> bool {
        self.open
    }
    
    pub fn animate_open(&mut self) {
        let start_y = self.geometry.loc.y + self.geometry.size.h;
        let target_y = self.geometry.loc.y;
        self.animation = Some(Animation::new(
            start_y as f64,
            target_y as f64,
            Duration::from_millis(self.config.animation_duration),
            Animation::ease_out_cubic,
        ));
    }
    
    pub fn animate_close(&mut self) {
        let start_y = self.geometry.loc.y;
        let target_y = self.geometry.loc.y + self.geometry.size.h;
        self.animation = Some(Animation::new(
            start_y as f64,
            target_y as f64,
            Duration::from_millis(self.config.animation_duration),
            Animation::ease_in_cubic,
        ));
    }
    
    pub fn populate_apps(&mut self) {
        // Scan .desktop files from standard locations
        let desktop_dirs = vec![
            PathBuf::from("/usr/share/applications"),
            PathBuf::from("/usr/local/share/applications"),
            dirs::data_local_dir().map(|p| p.join("applications")).unwrap_or_default(),
        ];
        
        let mut apps = Vec::new();
        for dir in desktop_dirs {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    if let Some(app) = Self::parse_desktop_file(&entry.path()) {
                        apps.push(app);
                    }
                }
            }
        }
        
        // Sort by name
        apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        
        // Build categories
        self.build_categories(&apps);
        
        self.apps = apps;
        self.filter_apps();
    }
    
    fn parse_desktop_file(path: &PathBuf) -> Option<AppEntry> {
        let content = std::fs::read_to_string(path).ok()?;
        let mut entry = AppEntry {
            id: path.file_stem()?.to_string_lossy().to_string(),
            name: String::new(),
            generic_name: None,
            comment: None,
            icon: None,
            exec: String::new(),
            terminal: false,
            categories: Vec::new(),
            keywords: Vec::new(),
            startup_notify: true,
            no_display: false,
            geometry: Rectangle::from_loc_and_size((0, 0), (0, 0)),
            score: 0.0,
        };
        
        let mut in_desktop_entry = false;
        for line in content.lines() {
            let line = line.trim();
            if line == "[Desktop Entry]" {
                in_desktop_entry = true;
                continue;
            }
            if line.starts_with('[') && line != "[Desktop Entry]" {
                in_desktop_entry = false;
                continue;
            }
            if !in_desktop_entry {
                continue;
            }
            
            if let Some((key, value)) = line.split_once('=') {
                match key {
                    "Name" => entry.name = value.to_string(),
                    "GenericName" => entry.generic_name = Some(value.to_string()),
                    "Comment" => entry.comment = Some(value.to_string()),
                    "Icon" => entry.icon = Self::load_icon(value),
                    "Exec" => entry.exec = Self::clean_exec(value),
                    "Terminal" => entry.terminal = value == "true",
                    "Categories" => entry.categories = value.split(';').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect(),
                    "Keywords" => entry.keywords = value.split(';').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect(),
                    "StartupNotify" => entry.startup_notify = value == "true",
                    "NoDisplay" => entry.no_display = value == "true",
                    _ => {}
                }
            }
        }
        
        if entry.name.is_empty() || entry.no_display {
            return None;
        }
        
        Some(entry)
    }
    
    fn load_icon(name: &str) -> Option<Vec<u8>> {
        // Search icon theme directories
        let icon_dirs = vec![
            "/usr/share/icons",
            "/usr/local/share/icons",
            "/usr/share/pixmaps",
        ];
        
        let extensions = ["png", "svg", "xpm"];
        let sizes = ["48", "64", "128", "256", "scalable"];
        
        for dir in icon_dirs {
            for size in sizes {
                for ext in &extensions {
                    let path = PathBuf::from(dir).join(size).join("apps").join(format!("{}.{}", name, ext));
                    if path.exists() {
                        return std::fs::read(path).ok();
                    }
                    // Also check hicolor
                    let path = PathBuf::from(dir).join("hicolor").join(size).join("apps").join(format!("{}.{}", name, ext));
                    if path.exists() {
                        return std::fs::read(path).ok();
                    }
                }
            }
        }
        None
    }
    
    fn clean_exec(exec: &str) -> String {
        // Remove field codes like %f, %u, %F, %U, %i, %c, %k
        let mut result = exec.to_string();
        for code in ["%f", "%u", "%F", "%U", "%i", "%c", "%k"] {
            result = result.replace(code, "");
        }
        result.trim().to_string()
    }
    
    fn build_categories(&mut self, apps: &[AppEntry]) {
        let mut category_map: HashMap<String, Vec<AppEntry>> = HashMap::new();
        
        for app in apps {
            if app.categories.is_empty() {
                category_map.entry("Other".to_string()).or_default().push(app.clone());
            } else {
                for cat in &app.categories {
                    let display_name = Self::category_display_name(cat);
                    category_map.entry(display_name).or_default().push(app.clone());
                }
            }
        }
        
        let preferred_order = [
            "Favorites",
            "Accessories",
            "Development",
            "Education",
            "Games",
            "Graphics",
            "Internet",
            "Office",
            "Science",
            "Settings",
            "System",
            "AudioVideo",
            "Other",
        ];
        
        self.categories.clear();
        for name in preferred_order {
            if let Some(apps) = category_map.remove(name) {
                if !apps.is_empty() {
                    self.categories.push(AppCategory {
                        name: name.to_string(),
                        icon: Self::category_icon(name),
                        apps,
                        expanded: true,
                        geometry: Rectangle::from_loc_and_size((0, 0), (0, 0)),
                    });
                }
            }
        }
        
        // Remaining categories alphabetically
        let mut remaining: Vec<_> = category_map.into_iter().collect();
        remaining.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, apps) in remaining {
            if !apps.is_empty() {
                self.categories.push(AppCategory {
                    name,
                    icon: None,
                    apps,
                    expanded: false,
                    geometry: Rectangle::from_loc_and_size((0, 0), (0, 0)),
                });
            }
        }
    }
    
    fn category_display_name(cat: &str) -> String {
        match cat {
            "AudioVideo" => "Sound & Video",
            "Development" => "Programming",
            "Education" => "Education",
            "Game" => "Games",
            "Graphics" => "Graphics",
            "Network" => "Internet",
            "Office" => "Office",
            "Science" => "Science",
            "Settings" => "Settings",
            "System" => "System Tools",
            "Utility" => "Accessories",
            _ => cat,
        }.to_string()
    }
    
    fn category_icon(cat: &str) -> Option<Vec<u8>> {
        let icon_name = match cat {
            "Favorites" => "starred",
            "Accessories" => "accessories",
            "Development" => "development",
            "Education" => "education",
            "Games" => "games",
            "Graphics" => "graphics",
            "Internet" => "network",
            "Office" => "office",
            "Science" => "science",
            "Settings" => "preferences-system",
            "System" => "system",
            "AudioVideo" => "audio-video",
            _ => "applications-other",
        };
        Self::load_icon(icon_name)
    }
    
    pub fn filter_apps(&mut self) {
        if self.search_query.is_empty() {
            self.filtered_apps = self.apps.clone();
        } else {
            let query = self.search_query.to_lowercase();
            self.filtered_apps = self.apps.iter()
                .filter(|app| {
                    app.name.to_lowercase().contains(&query)
                        || app.generic_name.as_ref().map(|n| n.to_lowercase().contains(&query)).unwrap_or(false)
                        || app.comment.as_ref().map(|c| c.to_lowercase().contains(&query)).unwrap_or(false)
                        || app.keywords.iter().any(|k| k.to_lowercase().contains(&query))
                        || app.categories.iter().any(|c| c.to_lowercase().contains(&query))
                })
                .cloned()
                .collect();
            
            // Score results
            for app in &mut self.filtered_apps {
                app.score = Self::score_match(app, &query);
            }
            self.filtered_apps.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
        }
        self.selected_index = 0;
    }
    
    fn score_match(app: &AppEntry, query: &str) -> f32 {
        let name = app.name.to_lowercase();
        if name == query {
            return 1000.0;
        }
        if name.starts_with(query) {
            return 500.0;
        }
        if name.contains(query) {
            return 100.0;
        }
        if app.generic_name.as_ref().map(|n| n.to_lowercase().contains(query)).unwrap_or(false) {
            return 50.0;
        }
        10.0
    }
    
    pub fn handle_key(&mut self, key: smithay::input::keyboard::Keysym, state: smithay::input::keyboard::KeyState) -> Option<StartMenuAction> {
        if !self.open {
            return None;
        }
        
        match key {
            Keysym::Escape => return Some(StartMenuAction::Close),
            Keysym::Return | Keysym::KP_Enter => {
                if let Some(app) = self.filtered_apps.get(self.selected_index) {
                    return Some(StartMenuAction::LaunchApp(app.exec.clone(), app.terminal));
                }
            }
            Keysym::Up => {
                if self.selected_index > 0 {
                    self.selected_index -= 1;
                }
            }
            Keysym::Down => {
                if self.selected_index + 1 < self.filtered_apps.len() {
                    self.selected_index += 1;
                }
            }
            Keysym::Left => {
                // Navigate categories
            }
            Keysym::Right => {
                // Navigate categories
            }
            Keysym::BackSpace => {
                if !self.search_query.is_empty() {
                    self.search_query.pop();
                    self.filter_apps();
                }
            }
            _ => {
                // Text input for search
                if let Some(ch) = keysym_to_char(key) {
                    self.search_query.push(ch);
                    self.filter_apps();
                }
            }
        }
        None
    }
    
    pub fn handle_pointer(&mut self, pos: Point<f64, Logical>, pressed: bool) -> Option<StartMenuAction> {
        // Check categories
        for (i, cat) in self.categories.iter().enumerate() {
            if cat.geometry.to_f64().contains(pos) {
                self.hovered_category = Some(i);
                if pressed {
                    // Toggle category expansion
                    self.categories[i].expanded = !self.categories[i].expanded;
                    self.relayout();
                }
                return None;
            }
        }
        
        // Check apps
        for (i, app) in self.filtered_apps.iter().enumerate() {
            if app.geometry.to_f64().contains(pos) {
                self.hovered_app = Some(i);
                self.selected_index = i;
                if pressed {
                    return Some(StartMenuAction::LaunchApp(app.exec.clone(), app.terminal));
                }
                return None;
            }
        }
        
        // Check power button area
        if self.power_button_geometry().to_f64().contains(pos) {
            if pressed {
                self.show_power_menu = !self.show_power_menu;
            }
            return None;
        }
        
        // Check settings button area
        if self.settings_button_geometry().to_f64().contains(pos) {
            if pressed {
                return Some(StartMenuAction::OpenSettings);
            }
            return None;
        }
        
        // Check search box
        if self.search_box_geometry().to_f64().contains(pos) {
            // Focus search
            return None;
        }
        
        None
    }
    
    fn power_button_geometry(&self) -> Rectangle<i32, Logical> {
        Rectangle::from_loc_and_size(
            (self.geometry.size.w - 60, self.geometry.size.h - 60),
            (48, 48),
        )
    }
    
    fn settings_button_geometry(&self) -> Rectangle<i32, Logical> {
        Rectangle::from_loc_and_size(
            (self.geometry.size.w - 120, self.geometry.size.h - 60),
            (48, 48),
        )
    }
    
    fn search_box_geometry(&self) -> Rectangle<i32, Logical> {
        Rectangle::from_loc_and_size(
            (self.config.padding, self.config.padding),
            (self.config.category_width - 2 * self.config.padding, 40),
        )
    }
    
    pub fn relayout(&mut self) {
        let mut y = self.config.padding + 50; // After search box
        
        // Categories sidebar
        for (i, cat) in self.categories.iter_mut().enumerate() {
            cat.geometry = Rectangle::from_loc_and_size(
                (self.config.padding, y),
                (self.config.category_width - 2 * self.config.padding, 36),
            );
            y += 40;
            
            if cat.expanded {
                for app in &mut cat.apps {
                    app.geometry = Rectangle::from_loc_and_size(
                        (self.config.padding + 20, y),
                        (self.config.category_width - 2 * self.config.padding - 20, 36),
                    );
                    y += 40;
                }
            }
        }
        
        // Main app grid (filtered results)
        let grid_x = self.config.category_width + self.config.padding;
        let grid_w = self.geometry.size.w - grid_x - self.config.padding;
        let col_w = 120;
        let row_h = 100;
        let cols = (grid_w / col_w).max(1);
        
        let mut col = 0;
        let mut row = 0;
        for app in &mut self.filtered_apps {
            app.geometry = Rectangle::from_loc_and_size(
                (grid_x + col * col_w, self.config.padding + row * row_h),
                (col_w - 8, row_h - 8),
            );
            col += 1;
            if col >= cols {
                col = 0;
                row += 1;
            }
        }
    }
    
    pub fn render(&self, renderer: &mut Renderer, animation_mgr: &AnimationManager) {
        if !self.open {
            return;
        }
        
        let y = if let Some(anim) = &self.animation {
            anim.current() as i32
        } else {
            self.geometry.loc.y
        };
        
        // Background with blur
        if self.config.blur_background {
            renderer.draw_blur_background(self.geometry);
        }
        renderer.draw_rect(self.geometry, self.config.background_color());
        
        // Search box
        renderer.draw_search_box(&self.search_query, self.search_box_geometry(), y);
        
        // Categories
        for (i, cat) in self.categories.iter().enumerate() {
            let highlighted = self.hovered_category == Some(i);
            renderer.draw_category(cat, highlighted, y);
        }
        
        // App grid
        for (i, app) in self.filtered_apps.iter().enumerate() {
            let selected = i == self.selected_index;
            let hovered = self.hovered_app == Some(i);
            renderer.draw_app_entry(app, selected, hovered, y);
        }
        
        // Power button
        renderer.draw_power_button(self.power_button_geometry(), self.show_power_menu, y);
        
        // Settings button
        renderer.draw_settings_button(self.settings_button_geometry(), y);
        
        // Power menu if open
        if self.show_power_menu {
            renderer.draw_power_menu(self.power_menu_geometry(), y);
        }
    }
    
    fn power_menu_geometry(&self) -> Rectangle<i32, Logical> {
        Rectangle::from_loc_and_size(
            (self.geometry.size.w - 200, self.geometry.size.h - 250),
            (180, 200),
        )
    }
}

#[derive(Debug, Clone)]
pub enum StartMenuAction {
    Close,
    LaunchApp(String, bool),
    OpenSettings,
    OpenPowerMenu,
    PowerAction(PowerAction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Shutdown,
    Reboot,
    Suspend,
    Hibernate,
    Logout,
    Lock,
}

// Keysym conversion helper
fn keysym_to_char(keysym: smithay::input::keyboard::Keysym) -> Option<char> {
    use smithay::input::keyboard::Keysym;
    match keysym {
        Keysym::a => Some('a'), Keysym::b => Some('b'), Keysym::c => Some('c'),
        Keysym::d => Some('d'), Keysym::e => Some('e'), Keysym::f => Some('f'),
        Keysym::g => Some('g'), Keysym::h => Some('h'), Keysym::i => Some('i'),
        Keysym::j => Some('j'), Keysym::k => Some('k'), Keysym::l => Some('l'),
        Keysym::m => Some('m'), Keysym::n => Some('n'), Keysym::o => Some('o'),
        Keysym::p => Some('p'), Keysym::q => Some('q'), Keysym::r => Some('r'),
        Keysym::s => Some('s'), Keysym::t => Some('t'), Keysym::u => Some('u'),
        Keysym::v => Some('v'), Keysym::w => Some('w'), Keysym::x => Some('x'),
        Keysym::y => Some('y'), Keysym::z => Some('z'),
        Keysym::space => Some(' '),
        Keysym::minus => Some('-'), Keysym::equal => Some('='),
        Keysym::bracketleft => Some('['), Keysym::bracketright => Some(']'),
        Keysym::backslash => Some('\\'), Keysym::semicolon => Some(';'),
        Keysym::apostrophe => Some('\''), Keysym::comma => Some(','),
        Keysym::period => Some('.'), Keysym::slash => Some('/'),
        Keysym::grave => Some('`'),
        Keysym::num0 => Some('0'), Keysym::num1 => Some('1'), Keysym::num2 => Some('2'),
        Keysym::num3 => Some('3'), Keysym::num4 => Some('4'), Keysym::num5 => Some('5'),
        Keysym::num6 => Some('6'), Keysym::num7 => Some('7'), Keysym::num8 => Some('8'),
        Keysym::num9 => Some('9'),
        _ => None,
    }
}

// Animation helper
struct Animation {
    start: f64,
    target: f64,
    duration: std::time::Duration,
    elapsed: std::time::Duration,
    easing: fn(f64) -> f64,
}

impl Animation {
    fn new(start: f64, target: f64, duration: std::time::Duration, easing: fn(f64) -> f64) -> Self {
        Self { start, target, duration, elapsed: std::time::Duration::ZERO, easing }
    }
    
    fn current(&self) -> f64 {
        let t = (self.elapsed.as_secs_f64() / self.duration.as_secs_f64()).min(1.0);
        let eased = (self.easing)(t);
        self.start + (self.target - self.start) * eased
    }
    
    fn ease_out_cubic(t: f64) -> f64 { 1.0 - (1.0 - t).powi(3) }
    fn ease_in_cubic(t: f64) -> f64 { t.powi(3) }
}