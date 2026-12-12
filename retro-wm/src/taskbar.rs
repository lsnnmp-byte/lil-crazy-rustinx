//! Taskbar with app icons, window list, system tray, clock, start button

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::Result;
use smithay::{
    desktop::layer_map_for_output,
    reexports::{
        wayland_protocols::wlr::layer_shell::v1::server::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        wayland_server::protocol::wl_surface,
    },
    utils::{Logical, Point, Rectangle, Size},
    wayland::shell::wlr_layer::{Layer, LayerShell, LayerSurface, LayerSurfaceConfigure},
};

use crate::{
    animation::AnimationManager,
    config::Config,
    render::{TaskbarRenderer, Renderer},
    window::RetroWindow,
    start_menu::StartMenu,
};

pub struct Taskbar {
    pub layer_surface: Option<LayerSurface>,
    pub config: TaskbarConfig,
    pub windows: HashMap<u64, TaskbarWindow>,
    pub pinned_apps: Vec<PinnedApp>,
    pub start_button: StartButton,
    pub system_tray: SystemTrayArea,
    pub clock: Clock,
    pub workspace_indicator: WorkspaceIndicator,
    pub visible: bool,
    pub animation: Option<Animation>,
    pub geometry: Rectangle<i32, Logical>,
}

#[derive(Debug, Clone)]
pub struct TaskbarConfig {
    pub height: i32,
    pub position: TaskbarPosition,
    pub auto_hide: bool,
    pub show_window_titles: bool,
    pub group_similar: bool,
    pub icon_size: Size<i32, Logical>,
    pub padding: i32,
    pub spacing: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskbarPosition {
    Bottom,
    Top,
    Left,
    Right,
}

impl Default for TaskbarConfig {
    fn default() -> Self {
        Self {
            height: 48,
            position: TaskbarPosition::Bottom,
            auto_hide: false,
            show_window_titles: true,
            group_similar: true,
            icon_size: Size::from((32, 32)),
            padding: 8,
            spacing: 4,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TaskbarWindow {
    pub window_id: u64,
    pub title: String,
    pub app_id: String,
    pub icon: Option<Vec<u8>>,
    pub minimized: bool,
    pub active: bool,
    pub workspace: usize,
    pub geometry: Rectangle<i32, Logical>,
    pub animation: Option<Animation>,
}

#[derive(Debug, Clone)]
pub struct PinnedApp {
    pub app_id: String,
    pub name: String,
    pub icon: Option<Vec<u8>>,
    pub exec: String,
    pub geometry: Rectangle<i32, Logical>,
}

#[derive(Debug, Clone)]
pub struct StartButton {
    pub geometry: Rectangle<i32, Logical>,
    pub hovered: bool,
    pub pressed: bool,
    pub animation: Option<Animation>,
}

#[derive(Debug, Clone)]
pub struct SystemTrayArea {
    pub geometry: Rectangle<i32, Logical>,
    pub items: Vec<SystemTrayItem>,
    pub expanded: bool,
}

#[derive(Debug, Clone)]
pub struct SystemTrayItem {
    pub id: String,
    pub title: String,
    pub icon: Option<Vec<u8>>,
    pub menu: Vec<MenuItem>,
    pub geometry: Rectangle<i32, Logical>,
}

#[derive(Debug, Clone)]
pub struct MenuItem {
    pub label: String,
    pub icon: Option<Vec<u8>>,
    pub action: MenuAction,
    pub enabled: bool,
    pub checkable: bool,
    pub checked: bool,
}

#[derive(Debug, Clone)]
pub enum MenuAction {
    Command(String),
    Toggle(String),
    Submenu(Vec<MenuItem>),
    Quit,
}

#[derive(Debug, Clone)]
pub struct Clock {
    pub geometry: Rectangle<i32, Logical>,
    pub format: String,
    pub show_seconds: bool,
    pub show_date: bool,
    pub time: String,
    pub date: String,
}

#[derive(Debug, Clone)]
pub struct WorkspaceIndicator {
    pub geometry: Rectangle<i32, Logical>,
    pub workspaces: Vec<WorkspaceButton>,
    pub current: usize,
}

#[derive(Debug, Clone)]
pub struct WorkspaceButton {
    pub index: usize,
    pub name: String,
    pub has_windows: bool,
    pub active: bool,
    pub geometry: Rectangle<i32, Logical>,
}

impl Taskbar {
    pub fn new(display_handle: smithay::reexports::wayland_server::DisplayHandle) -> Self {
        Self {
            layer_surface: None,
            config: TaskbarConfig::default(),
            windows: HashMap::new(),
            pinned_apps: Vec::new(),
            start_button: StartButton {
                geometry: Rectangle::from_loc_and_size((0, 0), (48, 48)),
                hovered: false,
                pressed: false,
                animation: None,
            },
            system_tray: SystemTrayArea {
                geometry: Rectangle::from_loc_and_size((0, 0), (0, 48)),
                items: Vec::new(),
                expanded: false,
            },
            clock: Clock {
                geometry: Rectangle::from_loc_and_size((0, 0), (120, 48)),
                format: "%H:%M".to_string(),
                show_seconds: false,
                show_date: true,
                time: String::new(),
                date: String::new(),
            },
            workspace_indicator: WorkspaceIndicator {
                geometry: Rectangle::from_loc_and_size((0, 0), (200, 48)),
                workspaces: Vec::new(),
                current: 0,
            },
            visible: true,
            animation: None,
            geometry: Rectangle::from_loc_and_size((0, 0), (1920, 48)),
        }
    }
    
    pub fn handle_layer_surface(&mut self, surface: LayerSurface) {
        if surface.namespace() == "taskbar" {
            surface.set_layer(Layer::Bottom);
            surface.set_anchor(
                smithay::wayland::shell::wlr_layer::Anchor::LEFT
                    | smithay::wayland::shell::wlr_layer::Anchor::RIGHT
                    | smithay::wayland::shell::wlr_layer::Anchor::BOTTOM,
            );
            surface.set_exclusive_zone(self.config.height);
            self.layer_surface = Some(surface);
        }
    }
    
    pub fn add_window(&mut self, window: &RetroWindow) {
        let tb_window = TaskbarWindow {
            window_id: window.id,
            title: window.title.clone(),
            app_id: window.app_id.clone(),
            icon: window.decoration.icon.clone(),
            minimized: window.state == crate::window::WindowState::Minimized,
            active: false,
            workspace: window.workspace,
            geometry: Rectangle::from_loc_and_size((0, 0), (160, self.config.height)),
            animation: None,
        };
        self.windows.insert(window.id, tb_window);
        self.relayout();
    }
    
    pub fn remove_window(&mut self, window: &RetroWindow) {
        self.windows.remove(&window.id);
        self.relayout();
    }
    
    pub fn update_window(&mut self, window: &RetroWindow) {
        if let Some(tb_window) = self.windows.get_mut(&window.id) {
            tb_window.title = window.title.clone();
            tb_window.minimized = window.state == crate::window::WindowState::Minimized;
            tb_window.workspace = window.workspace;
        }
    }
    
    pub fn set_active_window(&mut self, window_id: Option<u64>) {
        for (id, tb_window) in &mut self.windows {
            tb_window.active = Some(*id) == window_id;
        }
    }
    
    pub fn relayout(&mut self) {
        let mut x = self.config.padding;
        let y = self.config.padding;
        let item_h = self.config.height - 2 * self.config.padding;
        
        // Start button
        self.start_button.geometry = Rectangle::from_loc_and_size(
            (x, y),
            (item_h, item_h),
        );
        x += item_h + self.config.spacing;
        
        // Workspace indicator
        let ws_count = 10; // From config
        let ws_btn_w = 36;
        self.workspace_indicator.geometry = Rectangle::from_loc_and_size(
            (x, y),
            (ws_count * ws_btn_w, item_h),
        );
        
        // Update workspace buttons
        self.workspace_indicator.workspaces.clear();
        for i in 0..ws_count {
            self.workspace_indicator.workspaces.push(WorkspaceButton {
                index: i,
                name: format!("{}", i + 1),
                has_windows: self.windows.values().any(|w| w.workspace == i),
                active: i == self.workspace_indicator.current,
                geometry: Rectangle::from_loc_and_size(
                    (x + i as i32 * ws_btn_w, y),
                    (ws_btn_w, item_h),
                ),
            });
        }
        x += ws_count as i32 * ws_btn_w + self.config.spacing;
        
        // Pinned apps
        for pinned in &mut self.pinned_apps {
            pinned.geometry = Rectangle::from_loc_and_size(
                (x, y),
                (item_h, item_h),
            );
            x += item_h + self.config.spacing;
        }
        
        // Running windows (current workspace only)
        let current_ws = self.workspace_indicator.current;
        for tb_window in self.windows.values_mut() {
            if tb_window.workspace == current_ws || tb_window.minimized {
                let w = if self.config.show_window_titles { 160 } else { item_h };
                tb_window.geometry = Rectangle::from_loc_and_size(
                    (x, y),
                    (w, item_h),
                );
                x += w + self.config.spacing;
            }
        }
        
        // System tray (right side)
        let tray_x = self.geometry.size.w - self.config.padding;
        let mut tray_width = 0;
        for item in self.system_tray.items.iter().rev() {
            tray_width += item_h + self.config.spacing;
        }
        self.system_tray.geometry = Rectangle::from_loc_and_size(
            (tray_x - tray_width, y),
            (tray_width, item_h),
        );
        
        // Clock (left of system tray)
        self.clock.geometry = Rectangle::from_loc_and_size(
            (tray_x - tray_width - self.clock.geometry.size.w - self.config.spacing, y),
            (self.clock.geometry.size.w, item_h),
        );
        
        // Update clock
        self.update_clock();
    }
    
    fn update_clock(&mut self) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        let datetime = chrono::DateTime::<chrono::Local>::from(
            std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(now)
        );
        
        self.clock.time = datetime.format(&self.clock.format).to_string();
        if self.clock.show_date {
            self.clock.date = datetime.format("%a %b %d").to_string();
        }
    }
    
    pub fn toggle_visibility(&mut self) {
        self.visible = !self.visible;
        if let Some(surface) = &self.layer_surface {
            if self.visible {
                surface.set_exclusive_zone(self.config.height);
            } else {
                surface.set_exclusive_zone(0);
            }
        }
        self.animate_visibility();
    }
    
    fn animate_visibility(&mut self) {
        let target_y = if self.visible {
            self.geometry.loc.y
        } else {
            self.geometry.loc.y + self.geometry.size.h
        };
        
        self.animation = Some(Animation::new(
            self.geometry.loc.y,
            target_y,
            Duration::from_millis(200),
            Animation::ease_out_cubic,
        ));
    }
    
    pub fn handle_pointer_enter(&mut self, pos: Point<f64, Logical>) {
        // Check start button
        self.start_button.hovered = self.start_button.geometry.to_f64().contains(pos);
        
        // Check workspace buttons
        for btn in &mut self.workspace_indicator.workspaces {
            btn.active = btn.geometry.to_f64().contains(pos);
        }
        
        // Check window buttons
        for tb_window in self.windows.values_mut() {
            // Hover handling
        }
        
        // Check system tray
        for item in &mut self.system_tray.items {
            // Hover handling
        }
    }
    
    pub fn handle_pointer_leave(&mut self) {
        self.start_button.hovered = false;
        self.start_button.pressed = false;
        for btn in &mut self.workspace_indicator.workspaces {
            btn.active = btn.index == self.workspace_indicator.current;
        }
    }
    
    pub fn handle_pointer_press(&mut self, pos: Point<f64, Logical>) -> Option<TaskbarAction> {
        if self.start_button.geometry.to_f64().contains(pos) {
            self.start_button.pressed = true;
            return Some(TaskbarAction::ToggleStartMenu);
        }
        
        // Workspace buttons
        for btn in &self.workspace_indicator.workspaces {
            if btn.geometry.to_f64().contains(pos) {
                return Some(TaskbarAction::SwitchWorkspace(btn.index));
            }
        }
        
        // Window buttons
        for (id, tb_window) in &self.windows {
            if tb_window.geometry.to_f64().contains(pos) {
                return Some(TaskbarAction::ActivateWindow(*id));
            }
        }
        
        // Pinned apps
        for pinned in &self.pinned_apps {
            if pinned.geometry.to_f64().contains(pos) {
                return Some(TaskbarAction::LaunchApp(pinned.exec.clone()));
            }
        }
        
        // System tray items
        for item in &self.system_tray.items {
            if item.geometry.to_f64().contains(pos) {
                return Some(TaskbarAction::ShowTrayMenu(item.id.clone()));
            }
        }
        
        None
    }
    
    pub fn handle_pointer_release(&mut self, pos: Point<f64, Logical>) {
        self.start_button.pressed = false;
    }
    
    pub fn render(&self, renderer: &mut Renderer, animation_mgr: &AnimationManager) {
        if !self.visible {
            return;
        }
        
        let y = if let Some(anim) = &self.animation {
            anim.current()
        } else {
            self.geometry.loc.y
        };
        
        // Background
        renderer.draw_rect(
            Rectangle::from_loc_and_size((self.geometry.loc.x, y), self.geometry.size),
            self.config.background_color(),
        );
        
        // Start button
        renderer.draw_start_button(&self.start_button, y);
        
        // Workspace indicator
        renderer.draw_workspace_indicator(&self.workspace_indicator, y);
        
        // Pinned apps
        for pinned in &self.pinned_apps {
            renderer.draw_pinned_app(pinned, y);
        }
        
        // Window buttons
        for tb_window in self.windows.values() {
            if tb_window.workspace == self.workspace_indicator.current || tb_window.minimized {
                renderer.draw_window_button(tb_window, y);
            }
        }
        
        // System tray
        renderer.draw_system_tray(&self.system_tray, y);
        
        // Clock
        renderer.draw_clock(&self.clock, y);
    }
}

#[derive(Debug, Clone)]
pub enum TaskbarAction {
    ToggleStartMenu,
    SwitchWorkspace(usize),
    ActivateWindow(u64),
    LaunchApp(String),
    ShowTrayMenu(String),
    ShowClockMenu,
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
        Self {
            start,
            target,
            duration,
            elapsed: Duration::ZERO,
            easing,
        }
    }
    
    fn update(&mut self, dt: Duration) -> bool {
        self.elapsed += dt;
        if self.elapsed >= self.duration {
            false
        } else {
            true
        }
    }
    
    fn current(&self) -> f64 {
        let t = (self.elapsed.as_secs_f64() / self.duration.as_secs_f64()).min(1.0);
        let eased = (self.easing)(t);
        self.start + (self.target - self.start) * eased
    }
    
    fn ease_out_cubic(t: f64) -> f64 {
        1.0 - (1.0 - t).powi(3)
    }
    
    fn ease_in_cubic(t: f64) -> f64 {
        t.powi(3)
    }
}

impl Default for Animation {
    fn default() -> Self {
        Self::new(0.0, 1.0, Duration::from_millis(100), Self::ease_out_cubic)
    }
}