//! Window management with decorations, state, and animations

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::Result;
use smithay::{
    desktop::{
        space::SpaceElement, Window, WindowSurface, WindowSurfaceType, XdgToplevelSurfaceData,
    },
    input::pointer::{PointerHandle, PointerInnerHandle},
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel::XdgToplevel,
        wayland_server::protocol::wl_surface,
    },
    utils::{Logical, Point, Rectangle, Scale, Size},
    wayland::shell::xdg::XdgToplevel,
};

use crate::{animation::Animation, config::Config, render::WindowRenderer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowState {
    Normal,
    Maximized,
    Minimized,
    Fullscreen,
    Tiled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowEdge {
    None,
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

pub struct WindowDecoration {
    pub title: String,
    pub app_id: String,
    pub icon: Option<Vec<u8>>, // PNG data
    
    // Decoration geometry
    pub titlebar_height: i32,
    pub border_width: i32,
    pub button_size: Size<i32, Logical>,
    
    // Button states
    pub close_hovered: bool,
    pub maximize_hovered: bool,
    pub minimize_hovered: bool,
    pub close_pressed: bool,
    pub maximize_pressed: bool,
    pub minimize_pressed: bool,
    
    // Resize state
    pub resize_edge: WindowEdge,
    pub resize_start_pos: Point<f64, Logical>,
    pub resize_start_geometry: Rectangle<i32, Logical>,
}

impl Default for WindowDecoration {
    fn default() -> Self {
        Self {
            title: String::new(),
            app_id: String::new(),
            icon: None,
            titlebar_height: 32,
            border_width: 2,
            button_size: Size::from((28, 28)),
            close_hovered: false,
            maximize_hovered: false,
            minimize_hovered: false,
            close_pressed: false,
            maximize_pressed: false,
            minimize_pressed: false,
            resize_edge: WindowEdge::None,
            resize_start_pos: Point::from((0.0, 0.0)),
            resize_start_geometry: Rectangle::from_loc_and_size((0, 0), (0, 0)),
        }
    }
}

pub struct RetroWindow {
    pub id: u64,
    pub surface: WindowSurface,
    pub toplevel: XdgToplevel,
    
    // State
    pub state: WindowState,
    pub previous_state: WindowState,
    pub geometry: Rectangle<i32, Logical>,
    pub saved_geometry: Rectangle<i32, Logical>, // For maximize/restore
    
    // Decoration
    pub decoration: WindowDecoration,
    
    // Animation
    pub animation: Option<Animation>,
    pub target_geometry: Rectangle<i32, Logical>,
    
    // Workspace
    pub workspace: usize,
    pub floating: bool,
    pub always_on_top: bool,
    pub skip_taskbar: bool,
    
    // Properties
    pub app_id: String,
    pub title: String,
    pub pid: Option<u32>,
    
    // XWayland
    pub is_xwayland: bool,
    pub x11_window_id: Option<u32>,
}

impl RetroWindow {
    pub fn new(toplevel: XdgToplevel, display_handle: DisplayHandle) -> Self {
        let id = crate::generate_window_id();
        let surface = toplevel.wl_surface().clone();
        
        let app_id = toplevel.app_id().unwrap_or_default().to_string();
        let title = toplevel.title().unwrap_or_default().to_string();
        
        Self {
            id,
            surface: WindowSurface::Xdg(toplevel.wl_surface().clone()),
            toplevel,
            state: WindowState::Normal,
            previous_state: WindowState::Normal,
            geometry: Rectangle::from_loc_and_size((0, 0), (800, 600)),
            saved_geometry: Rectangle::from_loc_and_size((0, 0), (800, 600)),
            decoration: WindowDecoration {
                title: title.clone(),
                app_id: app_id.clone(),
                ..Default::default()
            },
            animation: None,
            target_geometry: Rectangle::from_loc_and_size((0, 0), (800, 600)),
            workspace: 0,
            floating: true,
            always_on_top: false,
            skip_taskbar: false,
            app_id,
            title,
            pid: None,
            is_xwayland: false,
            x11_window_id: None,
        }
    }
    
    pub fn from_xwayland(surface: XWaylandSurface, display_handle: DisplayHandle) -> Self {
        let mut window = Self::new(surface.toplevel().clone(), display_handle);
        window.is_xwayland = true;
        window.x11_window_id = Some(surface.window_id());
        window.app_id = surface.class().unwrap_or("xwayland").to_string();
        window.title = surface.title().unwrap_or("X11 Window").to_string();
        window
    }
    
    // Window actions
    pub fn close(&self) {
        self.toplevel.send_close();
    }
    
    pub fn maximize(&mut self) {
        match self.state {
            WindowState::Maximized => {
                self.restore();
            }
            _ => {
                self.saved_geometry = self.geometry;
                self.state = WindowState::Maximized;
                self.previous_state = WindowState::Normal;
                self.animate_to_maximized();
            }
        }
    }
    
    pub fn minimize(&mut self) {
        if self.state == WindowState::Minimized {
            self.restore();
        } else {
            self.previous_state = self.state;
            self.state = WindowState::Minimized;
            self.animate_minimize();
        }
    }
    
    pub fn restore(&mut self) {
        match self.previous_state {
            WindowState::Maximized => {
                self.state = WindowState::Maximized;
            }
            WindowState::Fullscreen => {
                self.state = WindowState::Fullscreen;
            }
            _ => {
                self.state = WindowState::Normal;
                self.geometry = self.saved_geometry;
                self.animate_to_saved();
            }
        }
    }
    
    pub fn toggle_fullscreen(&mut self) {
        if self.state == WindowState::Fullscreen {
            self.restore();
        } else {
            self.previous_state = self.state;
            self.state = WindowState::Fullscreen;
            self.animate_to_fullscreen();
        }
    }
    
    pub fn start_move(&mut self, pointer_pos: Point<f64, Logical>) {
        if self.state == WindowState::Maximized || self.state == WindowState::Fullscreen {
            return;
        }
        // Handled by compositor drag
    }
    
    pub fn start_resize(&mut self, edge: WindowEdge, pointer_pos: Point<f64, Logical>) {
        if self.state == WindowState::Maximized || self.state == WindowState::Fullscreen {
            return;
        }
        self.decoration.resize_edge = edge;
        self.decoration.resize_start_pos = pointer_pos;
        self.decoration.resize_start_geometry = self.geometry;
    }
    
    pub fn update_resize(&mut self, pointer_pos: Point<f64, Logical>) {
        if self.decoration.resize_edge == WindowEdge::None {
            return;
        }
        
        let delta = pointer_pos - self.decoration.resize_start_pos;
        let mut geo = self.decoration.resize_start_geometry;
        
        match self.decoration.resize_edge {
            WindowEdge::Left => {
                geo.loc.x += delta.x as i32;
                geo.size.w -= delta.x as i32;
            }
            WindowEdge::Right => {
                geo.size.w += delta.x as i32;
            }
            WindowEdge::Top => {
                geo.loc.y += delta.y as i32;
                geo.size.h -= delta.y as i32;
            }
            WindowEdge::Bottom => {
                geo.size.h += delta.y as i32;
            }
            WindowEdge::TopLeft => {
                geo.loc.x += delta.x as i32;
                geo.size.w -= delta.x as i32;
                geo.loc.y += delta.y as i32;
                geo.size.h -= delta.y as i32;
            }
            WindowEdge::TopRight => {
                geo.size.w += delta.x as i32;
                geo.loc.y += delta.y as i32;
                geo.size.h -= delta.y as i32;
            }
            WindowEdge::BottomLeft => {
                geo.loc.x += delta.x as i32;
                geo.size.w -= delta.x as i32;
                geo.size.h += delta.y as i32;
            }
            WindowEdge::BottomRight => {
                geo.size.w += delta.x as i32;
                geo.size.h += delta.y as i32;
            }
            WindowEdge::None => {}
        }
        
        // Constrain minimum size
        geo.size.w = geo.size.w.max(200);
        geo.size.h = geo.size.h.max(150);
        
        self.geometry = geo;
        self.target_geometry = geo;
    }
    
    pub fn end_resize(&mut self) {
        self.decoration.resize_edge = WindowEdge::None;
    }
    
    // Animation helpers
    fn animate_to_maximized(&mut self) {
        let output_geo = self.get_output_geometry();
        self.target_geometry = output_geo;
        self.animation = Some(Animation::new(
            self.geometry,
            output_geo,
            Duration::from_millis(150),
            Animation::ease_out_cubic,
        ));
    }
    
    fn animate_to_saved(&mut self) {
        self.target_geometry = self.saved_geometry;
        self.animation = Some(Animation::new(
            self.geometry,
            self.saved_geometry,
            Duration::from_millis(150),
            Animation::ease_out_cubic,
        ));
    }
    
    fn animate_minimize(&mut self) {
        let taskbar_pos = self.get_taskbar_position();
        let target = Rectangle::from_loc_and_size(taskbar_pos, (0, 0));
        self.animation = Some(Animation::new(
            self.geometry,
            target,
            Duration::from_millis(200),
            Animation::ease_in_cubic,
        ));
    }
    
    fn animate_to_fullscreen(&mut self) {
        let output_geo = self.get_output_geometry();
        self.target_geometry = output_geo;
        self.animation = Some(Animation::new(
            self.geometry,
            output_geo,
            Duration::from_millis(150),
            Animation::ease_out_cubic,
        ));
    }
    
    pub fn update_animation(&mut self, dt: Duration) -> bool {
        if let Some(anim) = &mut self.animation {
            if anim.update(dt) {
                self.geometry = anim.current();
                true
            } else {
                self.geometry = anim.target();
                self.animation = None;
                false
            }
        } else {
            false
        }
    }
    
    // Hit testing for decorations
    pub fn decoration_hit_test(&self, pos: Point<f64, Logical>) -> DecorationHit {
        let geo = self.geometry();
        let deco = &self.decoration;
        
        // Titlebar area
        if pos.y >= geo.loc.y as f64 
            && pos.y <= (geo.loc.y + deco.titlebar_height) as f64
            && pos.x >= geo.loc.x as f64
            && pos.x <= (geo.loc.x + geo.size.w) as f64
        {
            // Check buttons (right to left)
            let btn_w = deco.button_size.w as f64;
            let right = (geo.loc.x + geo.size.w) as f64;
            
            // Close button
            if pos.x >= right - btn_w && pos.x <= right {
                return DecorationHit::Close;
            }
            // Maximize button
            if pos.x >= right - 2.0 * btn_w && pos.x <= right - btn_w {
                return DecorationHit::Maximize;
            }
            // Minimize button
            if pos.x >= right - 3.0 * btn_w && pos.x <= right - 2.0 * btn_w {
                return DecorationHit::Minimize;
            }
            
            // Icon area (left)
            if pos.x <= (geo.loc.x + deco.titlebar_height) as f64 {
                return DecorationHit::Icon;
            }
            
            return DecorationHit::Titlebar;
        }
        
        // Resize edges
        let border = deco.border_width as f64;
        if pos.x >= geo.loc.x as f64 && pos.x <= (geo.loc.x + border) as f64 {
            if pos.y >= geo.loc.y as f64 && pos.y <= (geo.loc.y + border) as f64 {
                return DecorationHit::Resize(WindowEdge::TopLeft);
            }
            if pos.y >= (geo.loc.y + geo.size.h - border) as f64 && pos.y <= (geo.loc.y + geo.size.h) as f64 {
                return DecorationHit::Resize(WindowEdge::BottomLeft);
            }
            return DecorationHit::Resize(WindowEdge::Left);
        }
        if pos.x >= (geo.loc.x + geo.size.w - border) as f64 && pos.x <= (geo.loc.x + geo.size.w) as f64 {
            if pos.y >= geo.loc.y as f64 && pos.y <= (geo.loc.y + border) as f64 {
                return DecorationHit::Resize(WindowEdge::TopRight);
            }
            if pos.y >= (geo.loc.y + geo.size.h - border) as f64 && pos.y <= (geo.loc.y + geo.size.h) as f64 {
                return DecorationHit::Resize(WindowEdge::BottomRight);
            }
            return DecorationHit::Resize(WindowEdge::Right);
        }
        if pos.y >= geo.loc.y as f64 && pos.y <= (geo.loc.y + border) as f64 {
            return DecorationHit::Resize(WindowEdge::Top);
        }
        if pos.y >= (geo.loc.y + geo.size.h - border) as f64 && pos.y <= (geo.loc.y + geo.size.h) as f64 {
            return DecorationHit::Resize(WindowEdge::Bottom);
        }
        
        DecorationHit::Client
    }
    
    fn get_output_geometry(&self) -> Rectangle<i32, Logical> {
        // Get from compositor state
        Rectangle::from_loc_and_size((0, 0), (1920, 1080))
    }
    
    fn get_taskbar_position(&self) -> Point<i32, Logical> {
        Point::from((100, 1040)) // Approximate
    }
    
    pub fn geometry(&self) -> Rectangle<i32, Logical> {
        self.geometry
    }
    
    pub fn surface(&self) -> &wl_surface::WlSurface {
        match &self.surface {
            WindowSurface::Xdg(s) => s,
            WindowSurface::X11(s) => s,
        }
    }
    
    pub fn activate(&self) {
        self.toplevel.activate();
    }
    
    pub fn set_title(&mut self, title: String) {
        self.title = title.clone();
        self.decoration.title = title;
    }
    
    pub fn set_app_id(&mut self, app_id: String) {
        self.app_id = app_id.clone();
        self.decoration.app_id = app_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecorationHit {
    None,
    Titlebar,
    Icon,
    Close,
    Maximize,
    Minimize,
    Resize(WindowEdge),
    Client,
}

impl SpaceElement for RetroWindow {
    fn geometry(&self) -> Rectangle<i32, Logical> {
        self.geometry()
    }
    
    fn bbox(&self) -> Rectangle<i32, Logical> {
        let mut geo = self.geometry();
        // Include decoration
        geo.loc.y -= self.decoration.titlebar_height;
        geo.size.h += self.decoration.titlebar_height;
        geo
    }
    
    fn z_index(&self) -> u8 {
        if self.always_on_top { 255 } else { 0 }
    }
    
    fn output(&self) -> Option<wl_output::WlOutput> {
        None // Multi-output support needed
    }
    
    fn on_commit(&mut self) {
        // Handle surface commit
    }
}

// Window ID generation
use std::sync::atomic::{AtomicU64, Ordering};
static WINDOW_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn generate_window_id() -> u64 {
    WINDOW_ID_COUNTER.fetch_add(1, Ordering::Relaxed)
}