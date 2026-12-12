//! Workspace management for tiling and floating windows

use std::collections::VecDeque;

use smithay::{
    desktop::space::SpaceElement,
    utils::{Logical, Point, Rectangle, Size},
};

use crate::window::RetroWindow;

pub struct Workspace {
    pub index: usize,
    pub name: String,
    pub layout: Layout,
    pub windows: Vec<RetroWindow>,
    pub master_width_ratio: f32,
    pub gap: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Tiling,
    Floating,
    Monocle,      // Fullscreen single window
    Deck,         // Tabbed
    Grid,
}

impl Workspace {
    pub fn new(index: usize) -> Self {
        Self {
            index,
            name: format!("Workspace {}", index + 1),
            layout: Layout::Tiling,
            windows: Vec::new(),
            master_width_ratio: 0.6,
            gap: 8,
        }
    }
    
    pub fn add_window(&mut self, window: RetroWindow) {
        self.windows.push(window);
        self.arrange();
    }
    
    pub fn remove_window(&mut self, window: &RetroWindow) {
        self.windows.retain(|w| w.id != window.id);
        self.arrange();
    }
    
    pub fn arrange(&mut self) {
        match self.layout {
            Layout::Tiling => self.arrange_tiling(),
            Layout::Floating => {}, // Floating windows manage themselves
            Layout::Monocle => self.arrange_monocle(),
            Layout::Deck => self.arrange_deck(),
            Layout::Grid => self.arrange_grid(),
        }
    }
    
    fn arrange_tiling(&mut self) {
        if self.windows.is_empty() {
            return;
        }
        
        let output_geo = self.get_output_geometry();
        let usable = Rectangle::from_loc_and_size(
            (output_geo.loc.x + self.gap, output_geo.loc.y + self.gap),
            (output_geo.size.w - 2 * self.gap, output_geo.size.h - 2 * self.gap),
        );
        
        let count = self.windows.len();
        if count == 1 {
            self.windows[0].geometry = usable;
            return;
        }
        
        // Master area
        let master_w = (usable.size.w as f32 * self.master_width_ratio) as i32;
        let stack_w = usable.size.w - master_w - self.gap;
        
        self.windows[0].geometry = Rectangle::from_loc_and_size(
            (usable.loc.x, usable.loc.y),
            (master_w, usable.size.h),
        );
        
        // Stack area
        if count > 1 {
            let stack_h = (usable.size.h - (count - 2) as i32 * self.gap) / (count - 1) as i32;
            for (i, window) in self.windows.iter_mut().skip(1).enumerate() {
                window.geometry = Rectangle::from_loc_and_size(
                    (usable.loc.x + master_w + self.gap, 
                     usable.loc.y + i as i32 * (stack_h + self.gap)),
                    (stack_w, stack_h),
                );
            }
        }
    }
    
    fn arrange_monocle(&mut self) {
        let output_geo = self.get_output_geometry();
        let usable = Rectangle::from_loc_and_size(
            (output_geo.loc.x + self.gap, output_geo.loc.y + self.gap),
            (output_geo.size.w - 2 * self.gap, output_geo.size.h - 2 * self.gap),
        );
        
        for window in &mut self.windows {
            window.geometry = usable;
        }
    }
    
    fn arrange_deck(&mut self) {
        // Tabbed layout - only show focused window
        self.arrange_monocle();
    }
    
    fn arrange_grid(&mut self) {
        let output_geo = self.get_output_geometry();
        let usable = Rectangle::from_loc_and_size(
            (output_geo.loc.x + self.gap, output_geo.loc.y + self.gap),
            (output_geo.size.w - 2 * self.gap, output_geo.size.h - 2 * self.gap),
        );
        
        let count = self.windows.len();
        if count == 0 {
            return;
        }
        
        let cols = (count as f32).sqrt().ceil() as usize;
        let rows = (count + cols - 1) / cols;
        
        let cell_w = (usable.size.w - (cols - 1) as i32 * self.gap) / cols as i32;
        let cell_h = (usable.size.h - (rows - 1) as i32 * self.gap) / rows as i32;
        
        for (i, window) in self.windows.iter_mut().enumerate() {
            let row = i / cols;
            let col = i % cols;
            window.geometry = Rectangle::from_loc_and_size(
                (usable.loc.x + col as i32 * (cell_w + self.gap),
                 usable.loc.y + row as i32 * (cell_h + self.gap)),
                (cell_w, cell_h),
            );
        }
    }
    
    fn get_output_geometry(&self) -> Rectangle<i32, Logical> {
        Rectangle::from_loc_and_size((0, 0), (1920, 1080))
    }
    
    pub fn elements_for_output(&self, output: &smithay::output::Output) -> Vec<&RetroWindow> {
        self.windows.iter().collect()
    }
    
    pub fn current_location(&self) -> Point<i32, Logical> {
        Point::from((0, 0))
    }
}

pub struct WorkspaceManager {
    pub workspaces: Vec<Workspace>,
    pub current: usize,
    pub last_focused: Option<usize>,
}

impl WorkspaceManager {
    pub fn new(count: usize) -> Self {
        let mut workspaces = Vec::with_capacity(count);
        for i in 0..count {
            workspaces.push(Workspace::new(i));
        }
        
        Self {
            workspaces,
            current: 0,
            last_focused: None,
        }
    }
    
    pub fn current_workspace(&self) -> &Workspace {
        &self.workspaces[self.current]
    }
    
    pub fn current_workspace_mut(&mut self) -> &mut Workspace {
        &mut self.workspaces[self.current]
    }
    
    pub fn switch_to(&mut self, index: usize) {
        if index < self.workspaces.len() {
            self.last_focused = Some(self.current);
            self.current = index;
        }
    }
    
    pub fn switch_to_last(&mut self) {
        if let Some(last) = self.last_focused {
            self.switch_to(last);
        }
    }
    
    pub fn next(&mut self) {
        let next = (self.current + 1) % self.workspaces.len();
        self.switch_to(next);
    }
    
    pub fn prev(&mut self) {
        let prev = if self.current == 0 {
            self.workspaces.len() - 1
        } else {
            self.current - 1
        };
        self.switch_to(prev);
    }
    
    pub fn move_window_to_workspace(&mut self, window_id: u64, target_workspace: usize) {
        if target_workspace >= self.workspaces.len() {
            return;
        }
        
        // Find and remove from current
        let mut window = None;
        for ws in &mut self.workspaces {
            if let Some(pos) = ws.windows.iter().position(|w| w.id == window_id) {
                window = Some(ws.windows.remove(pos));
                break;
            }
        }
        
        if let Some(mut window) = window {
            window.workspace = target_workspace;
            self.workspaces[target_workspace].add_window(window);
        }
    }
    
    pub fn send_window_to_workspace(&mut self, window_id: u64, target_workspace: usize) {
        self.move_window_to_workspace(window_id, target_workspace);
        self.switch_to(target_workspace);
    }
}