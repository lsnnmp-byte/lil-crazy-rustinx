//! Rendering system for RetroOS compositor

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use anyhow::Result;
use cosmic_text::{FontSystem, SwashCache, Buffer, Attrs, Metrics, Family, Weight, Stretch};
use image::DynamicImage;
use smithay::{
    backend::renderer::{Renderer as SmithayRenderer, ImportDma, ImportMem, Frame, Texture, Transform},
    desktop::space::SpaceElement,
    reexports::wayland_server::protocol::wl_surface,
    utils::{Logical, Point, Rectangle, Scale, Size},
};
use tiny_skia::{Pixmap, Paint, PathBuilder, Stroke, Transform as SkiaTransform, Color, Shader, SpreadMode, GradientStop};

use crate::{
    window::RetroWindow,
    taskbar::Taskbar,
    start_menu::StartMenu,
    system_tray::SystemTray,
    animation::AnimationManager,
    config::Theme,
};

pub struct Renderer {
    pub font_system: FontSystem,
    pub swash_cache: SwashCache,
    pub theme: Theme,
    pub window_renderer: WindowRenderer,
    pub taskbar_renderer: TaskbarRenderer,
    pub start_menu_renderer: StartMenuRenderer,
    pub system_tray_renderer: SystemTrayRenderer,
    pub background_texture: Option<Texture>,
    pub blur_supported: bool,
}

impl Renderer {
    pub fn new() -> Self {
        let mut font_system = FontSystem::new();
        // Load system fonts
        font_system.db_mut().load_system_fonts();
        
        Self {
            font_system,
            swash_cache: SwashCache::new(),
            theme: Theme::default(),
            window_renderer: WindowRenderer::new(),
            taskbar_renderer: TaskbarRenderer::new(),
            start_menu_renderer: StartMenuRenderer::new(),
            system_tray_renderer: SystemTrayRenderer::new(),
            background_texture: None,
            blur_supported: false,
        }
    }
    
    pub fn render_output(
        &mut self,
        output: &smithay::output::Output,
        elements: &[&RetroWindow],
        space: &smithay::desktop::Space<RetroWindow>,
        taskbar: &Taskbar,
        start_menu: &StartMenu,
        system_tray: &SystemTray,
        animation_mgr: &AnimationManager,
    ) -> Result<()> {
        let renderer = output.renderer().context("No renderer for output")?;
        let mut frame = renderer.render(output, None).context("Failed to render frame")?;
        
        // Clear with theme background
        frame.clear(self.theme.background_color)?;
        
        // Render background/wallpaper
        self.render_background(&mut frame, output)?;
        
        // Render windows (bottom to top)
        for window in elements {
            self.window_renderer.render_window(
                &mut frame,
                window,
                &self.theme,
                &mut self.font_system,
                &mut self.swash_cache,
                animation_mgr,
            )?;
        }
        
        // Render taskbar
        self.taskbar_renderer.render(
            &mut frame,
            taskbar,
            &self.theme,
            &mut self.font_system,
            &mut self.swash_cache,
            animation_mgr,
        )?;
        
        // Render start menu (on top)
        if start_menu.is_open() {
            self.start_menu_renderer.render(
                &mut frame,
                start_menu,
                &self.theme,
                &mut self.font_system,
                &mut self.swash_cache,
                animation_mgr,
            )?;
        }
        
        // Render system tray
        self.system_tray_renderer.render(
            &mut frame,
            system_tray,
            &self.theme,
            &mut self.font_system,
            &mut self.swash_cache,
        )?;
        
        // Present frame
        frame.present().context("Failed to present frame")?;
        
        Ok(())
    }
    
    fn render_background(&mut self, frame: &mut dyn Frame, output: &smithay::output::Output) -> Result<()> {
        let size = output.current_mode().map(|m| m.size).unwrap_or(Size::from((1920, 1080)));
        
        // Draw solid color for now
        frame.clear(self.theme.background_color)?;
        
        Ok(())
    }
    
    pub fn draw_rect(&mut self, rect: Rectangle<i32, Logical>, color: [f32; 4]) {
        // Implementation would use the renderer's draw_rect
    }
    
    pub fn draw_blur_background(&mut self, rect: Rectangle<i32, Logical>) {
        // Implementation for background blur
    }
}

// Window Renderer
pub struct WindowRenderer {
    decoration_cache: HashMap<u64, DecorationCache>,
}

#[derive(Debug)]
struct DecorationCache {
    title_texture: Option<Texture>,
    icon_texture: Option<Texture>,
    close_hover_texture: Option<Texture>,
    maximize_hover_texture: Option<Texture>,
    minimize_hover_texture: Option<Texture>,
}

impl WindowRenderer {
    pub fn new() -> Self {
        Self { decoration_cache: HashMap::new() }
    }
    
    pub fn render_window(
        &mut self,
        frame: &mut dyn Frame,
        window: &RetroWindow,
        theme: &Theme,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        animation_mgr: &AnimationManager,
    ) -> Result<()> {
        let geo = window.geometry();
        let deco = &window.decoration;
        
        // Window shadow
        self.draw_shadow(frame, geo, theme.shadow_color)?;
        
        // Window background
        self.draw_window_background(frame, geo, theme.window_bg)?;
        
        // Titlebar
        let titlebar_rect = Rectangle::from_loc_and_size(
            (geo.loc.x, geo.loc.y - deco.titlebar_height),
            (geo.size.w, deco.titlebar_height),
        );
        self.draw_titlebar(frame, titlebar_rect, window, theme, font_system, swash_cache)?;
        
        // Borders
        self.draw_borders(frame, geo, deco, theme)?;
        
        // Resize handles (invisible but for hit testing)
        
        // Window content (client surface)
        // This is handled by Smithay's compositor
        
        Ok(())
    }
    
    fn draw_shadow(&self, frame: &mut dyn Frame, geo: Rectangle<i32, Logical>, color: [f32; 4]) -> Result<()> {
        // Draw drop shadow using 9-slice or multiple rects
        let shadow_size = 16;
        let shadow_rect = Rectangle::from_loc_and_size(
            (geo.loc.x - shadow_size, geo.loc.y - shadow_size),
            (geo.size.w + 2 * shadow_size, geo.size.h + 2 * shadow_size),
        );
        // Simplified - real implementation uses a shadow texture
        frame.clear_rect(shadow_rect, color)?;
        Ok(())
    }
    
    fn draw_window_background(&self, frame: &mut dyn Frame, geo: Rectangle<i32, Logical>, color: [f32; 4]) -> Result<()> {
        frame.clear_rect(geo, color)?;
        Ok(())
    }
    
    fn draw_titlebar(
        &self,
        frame: &mut dyn Frame,
        rect: Rectangle<i32, Logical>,
        window: &RetroWindow,
        theme: &Theme,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
    ) -> Result<()> {
        // Titlebar background
        let bg_color = if window.state == crate::window::WindowState::Maximized {
            theme.titlebar_active
        } else {
            theme.titlebar_inactive
        };
        frame.clear_rect(rect, bg_color)?;
        
        // App icon
        if let Some(icon_data) = &window.decoration.icon {
            let icon_rect = Rectangle::from_loc_and_size(
                (rect.loc.x + 8, rect.loc.y + 4),
                (rect.size.h - 8, rect.size.h - 8),
            );
            // Draw icon
        }
        
        // Title text
        let title_x = rect.loc.x + if window.decoration.icon.is_some() { 40 } else { 12 };
        let title_y = rect.loc.y + (rect.size.h as f32 * 0.5) as i32;
        self.draw_text(
            frame,
            &window.decoration.title,
            Point::from((title_x, title_y)),
            theme.title_text_color,
            13.0,
            font_system,
            swash_cache,
        )?;
        
        // Window buttons (close, maximize, minimize)
        let btn_size = window.decoration.button_size;
        let btn_y = rect.loc.y + (rect.size.h - btn_size.h) / 2;
        let mut btn_x = rect.loc.x + rect.size.w - btn_size.w - 8;
        
        // Close button
        let close_rect = Rectangle::from_loc_and_size((btn_x, btn_y), btn_size);
        self.draw_window_button(frame, close_rect, "✕", window.decoration.close_hovered, theme)?;
        btn_x -= btn_size.w + 4;
        
        // Maximize button
        let max_rect = Rectangle::from_loc_and_size((btn_x, btn_y), btn_size);
        let max_symbol = if window.state == crate::window::WindowState::Maximized { "❐" } else { "☐" };
        self.draw_window_button(frame, max_rect, max_symbol, window.decoration.maximize_hovered, theme)?;
        btn_x -= btn_size.w + 4;
        
        // Minimize button
        let min_rect = Rectangle::from_loc_and_size((btn_x, btn_y), btn_size);
        self.draw_window_button(frame, min_rect, "—", window.decoration.minimize_hovered, theme)?;
        
        Ok(())
    }
    
    fn draw_window_button(
        &self,
        frame: &mut dyn Frame,
        rect: Rectangle<i32, Logical>,
        symbol: &str,
        hovered: bool,
        theme: &Theme,
    ) -> Result<()> {
        let bg_color = if hovered { theme.button_hover } else { theme.button_normal };
        frame.clear_rect(rect, bg_color)?;
        
        // Draw symbol centered
        // Simplified
        Ok(())
    }
    
    fn draw_borders(
        &self,
        frame: &mut dyn Frame,
        geo: Rectangle<i32, Logical>,
        deco: &crate::window::WindowDecoration,
        theme: &Theme,
    ) -> Result<()> {
        let bw = deco.border_width;
        let color = theme.border_color;
        
        // Left
        frame.clear_rect(
            Rectangle::from_loc_and_size((geo.loc.x - bw, geo.loc.y - deco.titlebar_height), (bw, geo.size.h + deco.titlebar_height)),
            color,
        )?;
        // Right
        frame.clear_rect(
            Rectangle::from_loc_and_size((geo.loc.x + geo.size.w, geo.loc.y - deco.titlebar_height), (bw, geo.size.h + deco.titlebar_height)),
            color,
        )?;
        // Bottom
        frame.clear_rect(
            Rectangle::from_loc_and_size((geo.loc.x - bw, geo.loc.y + geo.size.h), (geo.size.w + 2 * bw, bw)),
            color,
        )?;
        
        Ok(())
    }
    
    fn draw_text(
        &self,
        frame: &mut dyn Frame,
        text: &str,
        pos: Point<i32, Logical>,
        color: [f32; 4],
        size: f32,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
    ) -> Result<()> {
        let mut buffer = Buffer::new(font_system, Metrics::new(size, size * 1.2));
        buffer.set_text(font_system, text, Attrs::new().family(Family::SansSerif), None);
        
        // Render glyphs - simplified
        Ok(())
    }
}

// Taskbar Renderer
pub struct TaskbarRenderer;

impl TaskbarRenderer {
    pub fn new() -> Self { Self }
    
    pub fn render(
        &self,
        frame: &mut dyn Frame,
        taskbar: &Taskbar,
        theme: &Theme,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        animation_mgr: &AnimationManager,
    ) -> Result<()> {
        if !taskbar.visible {
            return Ok(());
        }
        
        let geo = taskbar.geometry;
        let y = if let Some(anim) = &taskbar.animation {
            anim.current() as i32
        } else {
            geo.loc.y
        };
        
        // Background
        let bg_rect = Rectangle::from_loc_and_size((geo.loc.x, y), geo.size);
        frame.clear_rect(bg_rect, theme.taskbar_bg)?;
        
        // Separator line
        frame.clear_rect(
            Rectangle::from_loc_and_size((geo.loc.x, y), (geo.size.w, 1)),
            theme.taskbar_border,
        )?;
        
        // Start button
        self.draw_start_button(frame, &taskbar.start_button, y, theme)?;
        
        // Workspace indicator
        self.draw_workspace_indicator(frame, &taskbar.workspace_indicator, y, theme)?;
        
        // Pinned apps
        for pinned in &taskbar.pinned_apps {
            self.draw_pinned_app(frame, pinned, y, theme)?;
        }
        
        // Window buttons
        for tb_window in taskbar.windows.values() {
            if tb_window.workspace == taskbar.workspace_indicator.current || tb_window.minimized {
                self.draw_window_button(frame, tb_window, y, theme)?;
            }
        }
        
        // System tray
        self.draw_system_tray(frame, &taskbar.system_tray, y, theme)?;
        
        // Clock
        self.draw_clock(frame, &taskbar.clock, y, theme, font_system, swash_cache)?;
        
        Ok(())
    }
    
    fn draw_start_button(&self, frame: &mut dyn Frame, btn: &crate::taskbar::StartButton, y: i32, theme: &Theme) -> Result<()> {
        let rect = Rectangle::from_loc_and_size((btn.geometry.loc.x, y + btn.geometry.loc.y), btn.geometry.size);
        let bg = if btn.pressed { theme.button_pressed } else if btn.hovered { theme.button_hover } else { theme.button_normal };
        frame.clear_rect(rect, bg)?;
        
        // Draw start icon (RetroOS logo)
        Ok(())
    }
    
    fn draw_workspace_indicator(&self, frame: &mut dyn Frame, ws: &crate::taskbar::WorkspaceIndicator, y: i32, theme: &Theme) -> Result<()> {
        for btn in &ws.workspaces {
            let rect = Rectangle::from_loc_and_size((btn.geometry.loc.x, y + btn.geometry.loc.y), btn.geometry.size);
            let bg = if btn.active { theme.workspace_active } else if btn.has_windows { theme.workspace_occupied } else { theme.workspace_empty };
            frame.clear_rect(rect, bg)?;
            
            // Draw workspace number
        }
        Ok(())
    }
    
    fn draw_pinned_app(&self, frame: &mut dyn Frame, app: &crate::taskbar::PinnedApp, y: i32, theme: &Theme) -> Result<()> {
        let rect = Rectangle::from_loc_and_size((app.geometry.loc.x, y + app.geometry.loc.y), app.geometry.size);
        frame.clear_rect(rect, theme.button_normal)?;
        // Draw app icon
        Ok(())
    }
    
    fn draw_window_button(&self, frame: &mut dyn Frame, win: &crate::taskbar::TaskbarWindow, y: i32, theme: &Theme) -> Result<()> {
        let rect = Rectangle::from_loc_and_size((win.geometry.loc.x, y + win.geometry.loc.y), win.geometry.size);
        let bg = if win.active { theme.taskbar_window_active } else if win.minimized { theme.taskbar_window_minimized } else { theme.taskbar_window_normal };
        frame.clear_rect(rect, bg)?;
        
        // Draw app icon and title
        Ok(())
    }
    
    fn draw_system_tray(&self, frame: &mut dyn Frame, tray: &crate::taskbar::SystemTrayArea, y: i32, theme: &Theme) -> Result<()> {
        for item in &tray.items {
            let rect = Rectangle::from_loc_and_size((item.geometry.loc.x, y + item.geometry.loc.y), item.geometry.size);
            frame.clear_rect(rect, theme.button_normal)?;
            // Draw item icon
        }
        Ok(())
    }
    
    fn draw_clock(&self, frame: &mut dyn Frame, clock: &crate::taskbar::Clock, y: i32, theme: &Theme, font_system: &mut FontSystem, swash_cache: &mut SwashCache) -> Result<()> {
        let rect = Rectangle::from_loc_and_size((clock.geometry.loc.x, y + clock.geometry.loc.y), clock.geometry.size);
        frame.clear_rect(rect, theme.button_normal)?;
        
        // Draw time and date
        let text = if clock.show_date { format!("{} {}", clock.time, clock.date) } else { clock.time.clone() };
        // Render text
        Ok(())
    }
}

// Start Menu Renderer
pub struct StartMenuRenderer;

impl StartMenuRenderer {
    pub fn new() -> Self { Self }
    
    pub fn render(
        &self,
        frame: &mut dyn Frame,
        menu: &StartMenu,
        theme: &Theme,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        animation_mgr: &AnimationManager,
    ) -> Result<()> {
        if !menu.open {
            return Ok(());
        }
        
        let geo = menu.geometry;
        let y = if let Some(anim) = &menu.animation {
            anim.current() as i32
        } else {
            geo.loc.y
        };
        
        // Background with blur
        if menu.config.blur_background {
            // Draw blur
        }
        frame.clear_rect(geo, theme.start_menu_bg)?;
        
        // Border
        frame.clear_rect(Rectangle::from_loc_and_size((geo.loc.x, y), (geo.size.w, 1)), theme.border_color)?;
        frame.clear_rect(Rectangle::from_loc_and_size((geo.loc.x, y), (1, geo.size.h)), theme.border_color)?;
        frame.clear_rect(Rectangle::from_loc_and_size((geo.loc.x + geo.size.w - 1, y), (1, geo.size.h)), theme.border_color)?;
        frame.clear_rect(Rectangle::from_loc_and_size((geo.loc.x, y + geo.size.h - 1), (geo.size.w, 1)), theme.border_color)?;
        
        // Search box
        self.draw_search_box(frame, &menu.search_query, menu.search_box_geometry(), y, theme)?;
        
        // Categories sidebar
        for (i, cat) in menu.categories.iter().enumerate() {
            let highlighted = menu.hovered_category == Some(i);
            self.draw_category(frame, cat, highlighted, y, theme, font_system, swash_cache)?;
        }
        
        // App grid
        for (i, app) in menu.filtered_apps.iter().enumerate() {
            let selected = i == menu.selected_index;
            let hovered = menu.hovered_app == Some(i);
            self.draw_app_entry(frame, app, selected, hovered, y, theme, font_system, swash_cache)?;
        }
        
        // Power button
        self.draw_power_button(frame, menu.power_button_geometry(), menu.show_power_menu, y, theme)?;
        
        // Settings button
        self.draw_settings_button(frame, menu.settings_button_geometry(), y, theme)?;
        
        // Power menu
        if menu.show_power_menu {
            self.draw_power_menu(frame, menu.power_menu_geometry(), y, theme)?;
        }
        
        Ok(())
    }
    
    fn draw_search_box(&self, frame: &mut dyn Frame, query: &str, rect: Rectangle<i32, Logical>, y: i32, theme: &Theme) -> Result<()> {
        let r = Rectangle::from_loc_and_size((rect.loc.x, y + rect.loc.y), rect.size);
        frame.clear_rect(r, theme.search_bg)?;
        // Draw search icon and text
        Ok(())
    }
    
    fn draw_category(&self, frame: &mut dyn Frame, cat: &crate::start_menu::AppCategory, highlighted: bool, y: i32, theme: &Theme, font_system: &mut FontSystem, swash_cache: &mut SwashCache) -> Result<()> {
        let r = Rectangle::from_loc_and_size((cat.geometry.loc.x, y + cat.geometry.loc.y), cat.geometry.size);
        let bg = if highlighted { theme.button_hover } else { theme.start_menu_bg };
        frame.clear_rect(r, bg)?;
        
        // Draw category icon and name
        // Draw expand/collapse indicator
        Ok(())
    }
    
    fn draw_app_entry(&self, frame: &mut dyn Frame, app: &crate::start_menu::AppEntry, selected: bool, hovered: bool, y: i32, theme: &Theme, font_system: &mut FontSystem, swash_cache: &mut SwashCache) -> Result<()> {
        let r = Rectangle::from_loc_and_size((app.geometry.loc.x, y + app.geometry.loc.y), app.geometry.size);
        let bg = if selected { theme.button_pressed } else if hovered { theme.button_hover } else { theme.start_menu_bg };
        frame.clear_rect(r, bg)?;
        
        // Draw app icon
        // Draw app name
        // Draw generic name/comment
        Ok(())
    }
    
    fn draw_power_button(&self, frame: &mut dyn Frame, rect: Rectangle<i32, Logical>, open: bool, y: i32, theme: &Theme) -> Result<()> {
        let r = Rectangle::from_loc_and_size((rect.loc.x, y + rect.loc.y), rect.size);
        let bg = if open { theme.button_pressed } else { theme.button_normal };
        frame.clear_rect(r, bg)?;
        // Draw power icon
        Ok(())
    }
    
    fn draw_settings_button(&self, frame: &mut dyn Frame, rect: Rectangle<i32, Logical>, y: i32, theme: &Theme) -> Result<()> {
        let r = Rectangle::from_loc_and_size((rect.loc.x, y + rect.loc.y), rect.size);
        frame.clear_rect(r, theme.button_normal)?;
        // Draw settings icon
        Ok(())
    }
    
    fn draw_power_menu(&self, frame: &mut dyn Frame, rect: Rectangle<i32, Logical>, y: i32, theme: &Theme) -> Result<()> {
        let r = Rectangle::from_loc_and_size((rect.loc.x, y + rect.loc.y), rect.size);
        frame.clear_rect(r, theme.start_menu_bg)?;
        // Draw power options: Lock, Logout, Suspend, Hibernate, Reboot, Shutdown
        Ok(())
    }
}

// System Tray Renderer
pub struct SystemTrayRenderer;

impl SystemTrayRenderer {
    pub fn new() -> Self { Self }
    
    pub fn render(
        &self,
        frame: &mut dyn Frame,
        tray: &SystemTray,
        theme: &Theme,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
    ) -> Result<()> {
        for item in tray.items.values() {
            self.draw_tray_item(frame, item, theme)?;
            
            if let Some(popup) = &item.popup {
                self.draw_tray_popup(frame, popup, theme)?;
            }
        }
        
        // Clock
        self.draw_clock(frame, &tray.clock, theme, font_system, swash_cache)?;
        
        Ok(())
    }
    
    fn draw_tray_item(&self, frame: &mut dyn Frame, item: &crate::system_tray::TrayItem, theme: &Theme) -> Result<()> {
        let rect = item.geometry;
        let bg = match item.status {
            crate::system_tray::ItemStatus::Connected => theme.tray_connected,
            crate::system_tray::ItemStatus::Disconnected => theme.tray_disconnected,
            crate::system_tray::ItemStatus::Warning => theme.tray_warning,
            crate::system_tray::ItemStatus::Error => theme.tray_error,
            _ => theme.button_normal,
        };
        frame.clear_rect(rect, bg)?;
        
        // Draw icon
        // Draw status indicator
        Ok(())
    }
    
    fn draw_tray_popup(&self, frame: &mut dyn Frame, popup: &crate::system_tray::TrayPopup, theme: &Theme) -> Result<()> {
        frame.clear_rect(popup.geometry, theme.start_menu_bg)?;
        
        // Draw menu items
        for (i, item) in popup.items.iter().enumerate() {
            let item_rect = Rectangle::from_loc_and_size(
                (popup.geometry.loc.x, popup.geometry.loc.y + i as i32 * 32),
                (popup.geometry.size.w, 32),
            );
            let bg = if i == popup.selected { theme.button_hover } else { theme.start_menu_bg };
            frame.clear_rect(item_rect, bg)?;
            
            // Draw item icon, label, submenu indicator
        }
        Ok(())
    }
    
    fn draw_clock(&self, frame: &mut dyn Frame, clock: &crate::system_tray::Clock, theme: &Theme, font_system: &mut FontSystem, swash_cache: &mut SwashCache) -> Result<()> {
        // Draw time and date
        Ok(())
    }
}

// Theme
#[derive(Debug, Clone)]
pub struct Theme {
    pub background_color: [f32; 4],
    pub window_bg: [f32; 4],
    pub shadow_color: [f32; 4],
    pub titlebar_active: [f32; 4],
    pub titlebar_inactive: [f32; 4],
    pub title_text_color: [f32; 4],
    pub border_color: [f32; 4],
    pub button_normal: [f32; 4],
    pub button_hover: [f32; 4],
    pub button_pressed: [f32; 4],
    pub taskbar_bg: [f32; 4],
    pub taskbar_border: [f32; 4],
    pub taskbar_window_active: [f32; 4],
    pub taskbar_window_normal: [f32; 4],
    pub taskbar_window_minimized: [f32; 4],
    pub workspace_active: [f32; 4],
    pub workspace_occupied: [f32; 4],
    pub workspace_empty: [f32; 4],
    pub start_menu_bg: [f32; 4],
    pub search_bg: [f32; 4],
    pub tray_connected: [f32; 4],
    pub tray_disconnected: [f32; 4],
    pub tray_warning: [f32; 4],
    pub tray_error: [f32; 4],
}

impl Default for Theme {
    fn default() -> Self {
        // Catppuccin Mocha inspired theme
        Self {
            background_color: [0.11, 0.11, 0.13, 1.0],      // #1e1e2e
            window_bg: [0.13, 0.13, 0.16, 1.0],              // #212128
            shadow_color: [0.0, 0.0, 0.0, 0.4],
            titlebar_active: [0.17, 0.17, 0.21, 1.0],        // #2d2d36
            titlebar_inactive: [0.13, 0.13, 0.16, 1.0],
            title_text_color: [0.86, 0.86, 0.89, 1.0],       // #dcdcdc
            border_color: [0.17, 0.17, 0.21, 1.0],
            button_normal: [0.17, 0.17, 0.21, 1.0],
            button_hover: [0.22, 0.22, 0.27, 1.0],           // #383843
            button_pressed: [0.27, 0.27, 0.32, 1.0],         // #444452
            taskbar_bg: [0.10, 0.10, 0.12, 0.95],            // #1a1a1f with transparency
            taskbar_border: [0.17, 0.17, 0.21, 1.0],
            taskbar_window_active: [0.30, 0.30, 0.46, 1.0],  // #4d4d75
            taskbar_window_normal: [0.17, 0.17, 0.21, 0.0],
            taskbar_window_minimized: [0.17, 0.17, 0.21, 0.5],
            workspace_active: [0.30, 0.58, 0.84, 1.0],       // #4d94d6
            workspace_occupied: [0.44, 0.44, 0.48, 1.0],     // #70707b
            workspace_empty: [0.17, 0.17, 0.21, 0.0],
            start_menu_bg: [0.13, 0.13, 0.16, 0.98],
            search_bg: [0.17, 0.17, 0.21, 1.0],
            tray_connected: [0.17, 0.58, 0.30, 0.2],
            tray_disconnected: [0.58, 0.30, 0.30, 0.2],
            tray_warning: [0.84, 0.70, 0.30, 0.2],
            tray_error: [0.84, 0.30, 0.30, 0.2],
        }
    }
}