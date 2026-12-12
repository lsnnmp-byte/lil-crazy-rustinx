//! RetroOS Shell - Desktop shell integration

use std::sync::{Arc, Mutex};

use smithay::{
    desktop::{layer_map_for_output, space::SpaceElement, Window, WindowSurface},
    reexports::wayland_server::{DisplayHandle, protocol::wl_surface},
    utils::{Logical, Point, Rectangle, Size},
    wayland::shell::{
        wlr_layer::{Layer, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
        xdg::{XdgToplevel, XdgPopup},
    },
};

use crate::{
    state::RetroState,
    window::RetroWindow,
    taskbar::Taskbar,
    start_menu::StartMenu,
    system_tray::SystemTray,
};

pub struct RetroShell {
    pub display_handle: DisplayHandle,
    pub layer_surfaces: Vec<LayerSurface>,
}

impl RetroShell {
    pub fn new(display_handle: DisplayHandle) -> Self {
        Self {
            display_handle,
            layer_surfaces: Vec::new(),
        }
    }
    
    pub fn handle_layer_surface(&mut self, surface: LayerSurface) {
        self.layer_surfaces.push(surface.clone());
        
        match surface.namespace().as_str() {
            "taskbar" => {
                // Handled by taskbar
            }
            "start_menu" => {
                // Handled by start menu
            }
            "system_tray" => {
                // Handled by system tray
            }
            "wallpaper" => {
                surface.set_layer(Layer::Background);
                surface.set_anchor(
                    smithay::wayland::shell::wlr_layer::Anchor::LEFT
                        | smithay::wayland::shell::wlr_layer::Anchor::RIGHT
                        | smithay::wayland::shell::wlr_layer::Anchor::TOP
                        | smithay::wayland::shell::wlr_layer::Anchor::BOTTOM,
                );
                surface.set_exclusive_zone(0);
            }
            "overlay" => {
                surface.set_layer(Layer::Overlay);
            }
            _ => {}
        }
    }
    
    pub fn arrange_layers(&mut self, output: &smithay::output::Output) {
        let mut layer_map = layer_map_for_output(output);
        
        for surface in &self.layer_surfaces {
            if surface.outputs().contains(&output.wl_output()) {
                layer_map.add_layer(surface);
            }
        }
        
        layer_map.arrange();
    }
}

impl LayerShellHandler for RetroState {
    fn layer_shell_state(&mut self) -> &mut smithay::wayland::shell::wlr_layer::LayerShellState {
        &mut self.layer_shell_state
    }
    
    fn new_layer_surface(&mut self, surface: LayerSurface) {
        self.shell.handle_layer_surface(surface);
    }
}

impl XdgShellHandler for RetroState {
    fn xdg_shell_state(&mut self) -> &mut smithay::wayland::shell::xdg::XdgShellState {
        &mut self.xdg_shell_state
    }
    
    fn new_toplevel(&mut self, toplevel: XdgToplevel) {
        let window = RetroWindow::new(toplevel, self.display_handle.clone());
        self.handle_new_window(window);
    }
    
    fn new_popup(&mut self, popup: XdgPopup) {
        // Handle popups (context menus, tooltips)
    }
}

// Desktop shell integration
pub struct DesktopShell {
    pub display_handle: DisplayHandle,
    pub backgrounds: HashMap<String, Background>,
    pub panels: HashMap<String, Panel>,
}

#[derive(Debug, Clone)]
pub struct Background {
    pub output: String,
    pub mode: BackgroundMode,
    pub image: Option<String>,
    pub color: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundMode {
    Fill,
    Fit,
    Stretch,
    Center,
    Tile,
    Solid,
}

#[derive(Debug, Clone)]
pub struct Panel {
    pub output: String,
    pub layer: Layer,
    pub anchor: smithay::wayland::shell::wlr_layer::Anchor,
    pub exclusive_zone: i32,
    pub size: Size<i32, Logical>,
}

use std::collections::HashMap;

impl DesktopShell {
    pub fn new(display_handle: DisplayHandle) -> Self {
        Self {
            display_handle,
            backgrounds: HashMap::new(),
            panels: HashMap::new(),
        }
    }
    
    pub fn set_background(&mut self, output: &str, mode: BackgroundMode, image: Option<String>, color: [f32; 4]) {
        self.backgrounds.insert(output.to_string(), Background {
            output: output.to_string(),
            mode,
            image,
            color,
        });
    }
    
    pub fn add_panel(&mut self, name: &str, panel: Panel) {
        self.panels.insert(name.to_string(), panel);
    }
}

// Screencopy support for screen recording/sharing
pub struct ScreenCopyManager {
    pub display_handle: DisplayHandle,
    pub active_sessions: HashMap<u32, ScreenCopySession>,
}

#[derive(Debug, Clone)]
pub struct ScreenCopySession {
    pub id: u32,
    pub output: Option<String>,
    pub cursor: bool,
    pub damage: bool,
}

impl ScreenCopyManager {
    pub fn new(display_handle: DisplayHandle) -> Self {
        Self {
            display_handle,
            active_sessions: HashMap::new(),
        }
    }
    
    pub fn create_session(&mut self, output: Option<String>, cursor: bool, damage: bool) -> u32 {
        let id = rand::random();
        self.active_sessions.insert(id, ScreenCopySession { id, output, cursor, damage });
        id
    }
    
    pub fn destroy_session(&mut self, id: u32) {
        self.active_sessions.remove(&id);
    }
}

// Foreign toplevel management (for taskbar integration with other compositors)
pub struct ForeignToplevelManager {
    pub toplevels: HashMap<String, ForeignToplevel>,
}

#[derive(Debug, Clone)]
pub struct ForeignToplevel {
    pub app_id: String,
    pub title: String,
    pub states: Vec<ForeignToplevelState>,
    pub parent: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForeignToplevelState {
    Activated,
    Maximized,
    Minimized,
    Fullscreen,
    Tiled,
}

impl ForeignToplevelManager {
    pub fn new() -> Self {
        Self { toplevels: HashMap::new() }
    }
    
    pub fn add(&mut self, handle: String, toplevel: ForeignToplevel) {
        self.toplevels.insert(handle, toplevel);
    }
    
    pub fn remove(&mut self, handle: &str) {
        self.toplevels.remove(handle);
    }
    
    pub fn update_title(&mut self, handle: &str, title: String) {
        if let Some(t) = self.toplevels.get_mut(handle) {
            t.title = title;
        }
    }
    
    pub fn update_state(&mut self, handle: &str, state: ForeignToplevelState, set: bool) {
        if let Some(t) = self.toplevels.get_mut(handle) {
            if set {
                if !t.states.contains(&state) {
                    t.states.push(state);
                }
            } else {
                t.states.retain(|s| *s != state);
            }
        }
    }
}

// Idle management
pub struct IdleManager {
    pub display_handle: DisplayHandle,
    pub inhibitors: HashMap<String, IdleInhibitor>,
}

#[derive(Debug, Clone)]
pub struct IdleInhibitor {
    pub id: String,
    pub surface: wl_surface::WlSurface,
    pub reason: String,
}

impl IdleManager {
    pub fn new(display_handle: DisplayHandle) -> Self {
        Self {
            display_handle,
            inhibitors: HashMap::new(),
        }
    }
    
    pub fn inhibit(&mut self, id: String, surface: wl_surface::WlSurface, reason: String) {
        self.inhibitors.insert(id, IdleInhibitor { id, surface, reason });
    }
    
    pub fn uninhibit(&mut self, id: &str) {
        self.inhibitors.remove(id);
    }
    
    pub fn is_inhibited(&self) -> bool {
        !self.inhibitors.is_empty()
    }
}

// Screencast portal support
pub struct ScreencastPortal {
    pub display_handle: DisplayHandle,
    pub sessions: HashMap<String, ScreencastSession>,
}

#[derive(Debug, Clone)]
pub struct ScreencastSession {
    pub handle: String,
    pub source_types: Vec<ScreencastSourceType>,
    pub cursor_mode: CursorMode,
    pub persist_mode: PersistMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreencastSourceType {
    Monitor,
    Window,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMode {
    Hidden,
    Embedded,
    Metadata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistMode {
    Transient,
    Persistent,
}

impl ScreencastPortal {
    pub fn new(display_handle: DisplayHandle) -> Self {
        Self {
            display_handle,
            sessions: HashMap::new(),
        }
    }
    
    pub fn create_session(&mut self, handle: String) -> ScreencastSession {
        let session = ScreencastSession {
            handle: handle.clone(),
            source_types: vec![ScreencastSourceType::Monitor, ScreencastSourceType::Window],
            cursor_mode: CursorMode::Embedded,
            persist_mode: PersistMode::Transient,
        };
        self.sessions.insert(handle, session.clone());
        session
    }
}