//! XWayland integration for RetroOS compositor

use std::collections::HashMap;

use smithay::{
    desktop::{space::SpaceElement, Window, WindowSurface, WindowSurfaceType},
    reexports::wayland_server::{DisplayHandle, protocol::wl_surface},
    utils::{Logical, Point, Rectangle, Size},
    xwayland::{XWayland, XWaylandEvent, XWaylandSurface},
};

use crate::{state::RetroState, window::RetroWindow};

impl RetroState {
    pub fn init_xwayland(&mut self) -> anyhow::Result<()> {
        if !self.config.xwayland.enabled {
            return Ok(());
        }
        
        let xwayland = XWayland::new(
            &self.display_handle,
            self.xdg_shell_state.clone(),
            Some(self.config.xwayland.scale),
        )?;
        
        self.xwayland = Some(xwayland);
        Ok(())
    }
}

impl smithay::xwayland::XWaylandHandler for RetroState {
    fn xwayland(&mut self) -> &mut XWayland {
        self.xwayland.as_mut().unwrap()
    }
    
    fn new_xwayland_surface(&mut self, surface: XWaylandSurface) {
        let window = RetroWindow::from_xwayland(surface, self.display_handle.clone());
        self.handle_new_window(window);
    }
}

impl XWaylandEventHandler for RetroState {
    fn handle_xwayland_event(&mut self, event: XWaylandEvent) {
        match event {
            XWaylandEvent::Ready => {
                tracing::info!("XWayland ready");
            }
            XWaylandEvent::Exited => {
                tracing::info!("XWayland exited");
                self.xwayland = None;
            }
            XWaylandEvent::NewSurface(surface) => {
                self.new_xwayland_surface(surface);
            }
            XWaylandEvent::SurfaceConfigure(surface, configure) => {
                // Handle X11 configure requests
            }
        }
    }
}

// X11 property handling for better integration
pub struct X11PropertyManager {
    pub properties: HashMap<String, Vec<u8>>,
}

impl X11PropertyManager {
    pub fn new() -> Self {
        Self { properties: HashMap::new() }
    }
    
    pub fn set_property(&mut self, window: &XWaylandSurface, property: &str, value: Vec<u8>) {
        window.set_property(property, value);
    }
    
    pub fn get_property(&self, window: &XWaylandSurface, property: &str) -> Option<Vec<u8>> {
        window.get_property(property)
    }
    
    // Common X11 properties
    pub fn set_wm_name(&mut self, window: &XWaylandSurface, title: &str) {
        self.set_property(window, "_NET_WM_NAME", title.as_bytes().to_vec());
        self.set_property(window, "WM_NAME", title.as_bytes().to_vec());
    }
    
    pub fn set_wm_class(&mut self, window: &XWaylandSurface, class: &str, instance: &str) {
        let mut value = class.as_bytes().to_vec();
        value.push(0);
        value.extend_from_slice(instance.as_bytes());
        value.push(0);
        self.set_property(window, "WM_CLASS", value);
    }
    
    pub fn set_wm_state(&mut self, window: &XWaylandSurface, state: i32) {
        // 0 = Withdrawn, 1 = Normal, 3 = Iconic
        self.set_property(window, "WM_STATE", state.to_ne_bytes().to_vec());
    }
    
    pub fn set_net_wm_state(&mut self, window: &XWaylandSurface, states: &[&str]) {
        let mut value = Vec::new();
        for state in states {
            value.extend_from_slice(state.as_bytes());
            value.push(0);
        }
        self.set_property(window, "_NET_WM_STATE", value);
    }
    
    pub fn set_net_wm_window_type(&mut self, window: &XWaylandSurface, window_type: &str) {
        self.set_property(window, "_NET_WM_WINDOW_TYPE", window_type.as_bytes().to_vec());
    }
    
    pub fn set_net_wm_pid(&mut self, window: &XWaylandSurface, pid: u32) {
        self.set_property(window, "_NET_WM_PID", pid.to_ne_bytes().to_vec());
    }
    
    pub fn set_net_wm_desktop(&mut self, window: &XWaylandSurface, desktop: u32) {
        self.set_property(window, "_NET_WM_DESKTOP", desktop.to_ne_bytes().to_vec());
    }
    
    pub fn set_net_wm_strut_partial(&mut self, window: &XWaylandSurface, strut: (i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)) {
        let bytes = [
            strut.0, strut.1, strut.2, strut.3,
            strut.4, strut.5, strut.6, strut.7,
            strut.8, strut.9, strut.10, strut.11,
        ];
        let mut value = Vec::new();
        for v in bytes {
            value.extend_from_slice(&v.to_ne_bytes());
        }
        self.set_property(window, "_NET_WM_STRUT_PARTIAL", value);
    }
}

// X11 selection/clipboard synchronization
pub struct X11ClipboardManager {
    pub clipboard_content: Option<String>,
    pub primary_content: Option<String>,
}

impl X11ClipboardManager {
    pub fn new() -> Self {
        Self {
            clipboard_content: None,
            primary_content: None,
        }
    }
    
    pub fn set_clipboard(&mut self, content: String) {
        self.clipboard_content = Some(content);
    }
    
    pub fn get_clipboard(&self) -> Option<&str> {
        self.clipboard_content.as_deref()
    }
    
    pub fn set_primary(&mut self, content: String) {
        self.primary_content = Some(content);
    }
    
    pub fn get_primary(&self) -> Option<&str> {
        self.primary_content.as_deref()
    }
    
    pub fn synchronize(&mut self, wayland_clipboard: &smithay::wayland::clipboard::Clipboard) {
        // Sync Wayland clipboard with X11
        if let Some(content) = wayland_clipboard.get_data() {
            self.set_clipboard(content);
        }
    }
}

// X11 window manager hints for better compatibility
pub struct X11WMHints {
    pub input: bool,
    pub initial_state: i32,
    pub icon_pixmap: Option<u32>,
    pub icon_window: Option<u32>,
    pub icon_position: Option<(i32, i32)>,
    pub window_group: Option<u32>,
}

impl Default for X11WMHints {
    fn default() -> Self {
        Self {
            input: true,
            initial_state: 1, // NormalState
            icon_pixmap: None,
            icon_window: None,
            icon_position: None,
            window_group: None,
        }
    }
}

// X11 size hints
pub struct X11SizeHints {
    pub flags: u32,
    pub min_width: i32,
    pub min_height: i32,
    pub max_width: i32,
    pub max_height: i32,
    pub width_inc: i32,
    pub height_inc: i32,
    pub min_aspect: (i32, i32),
    pub max_aspect: (i32, i32),
    pub base_width: i32,
    pub base_height: i32,
    pub win_gravity: i32,
}

impl Default for X11SizeHints {
    fn default() -> Self {
        Self {
            flags: 0,
            min_width: 1,
            min_height: 1,
            max_width: 32767,
            max_height: 32767,
            width_inc: 1,
            height_inc: 1,
            min_aspect: (1, 1),
            max_aspect: (32767, 32767),
            base_width: 0,
            base_height: 0,
            win_gravity: 0,
        }
    }
}

// X11 protocol constants
pub mod x11 {
    pub const WM_PROTOCOLS: &str = "WM_PROTOCOLS";
    pub const WM_DELETE_WINDOW: &str = "WM_DELETE_WINDOW";
    pub const WM_TAKE_FOCUS: &str = "WM_TAKE_FOCUS";
    pub const WM_SAVE_YOURSELF: &str = "WM_SAVE_YOURSELF";
    pub const _NET_WM_NAME: &str = "_NET_WM_NAME";
    pub const _NET_WM_VISIBLE_NAME: &str = "_NET_WM_VISIBLE_NAME";
    pub const _NET_WM_ICON_NAME: &str = "_NET_WM_ICON_NAME";
    pub const _NET_WM_VISIBLE_ICON_NAME: &str = "_NET_WM_VISIBLE_ICON_NAME";
    pub const _NET_WM_DESKTOP: &str = "_NET_WM_DESKTOP";
    pub const _NET_WM_WINDOW_TYPE: &str = "_NET_WM_WINDOW_TYPE";
    pub const _NET_WM_WINDOW_TYPE_NORMAL: &str = "_NET_WM_WINDOW_TYPE_NORMAL";
    pub const _NET_WM_WINDOW_TYPE_DIALOG: &str = "_NET_WM_WINDOW_TYPE_DIALOG";
    pub const _NET_WM_WINDOW_TYPE_UTILITY: &str = "_NET_WM_WINDOW_TYPE_UTILITY";
    pub const _NET_WM_WINDOW_TYPE_TOOLBAR: &str = "_NET_WM_WINDOW_TYPE_TOOLBAR";
    pub const _NET_WM_WINDOW_TYPE_SPLASH: &str = "_NET_WM_WINDOW_TYPE_SPLASH";
    pub const _NET_WM_WINDOW_TYPE_MENU: &str = "_NET_WM_WINDOW_TYPE_MENU";
    pub const _NET_WM_WINDOW_TYPE_DROPDOWN_MENU: &str = "_NET_WM_WINDOW_TYPE_DROPDOWN_MENU";
    pub const _NET_WM_WINDOW_TYPE_POPUP_MENU: &str = "_NET_WM_WINDOW_TYPE_POPUP_MENU";
    pub const _NET_WM_WINDOW_TYPE_TOOLTIP: &str = "_NET_WM_WINDOW_TYPE_TOOLTIP";
    pub const _NET_WM_WINDOW_TYPE_NOTIFICATION: &str = "_NET_WM_WINDOW_TYPE_NOTIFICATION";
    pub const _NET_WM_WINDOW_TYPE_COMBO: &str = "_NET_WM_WINDOW_TYPE_COMBO";
    pub const _NET_WM_WINDOW_TYPE_DND: &str = "_NET_WM_WINDOW_TYPE_DND";
    pub const _NET_WM_STATE: &str = "_NET_WM_STATE";
    pub const _NET_WM_STATE_MODAL: &str = "_NET_WM_STATE_MODAL";
    pub const _NET_WM_STATE_STICKY: &str = "_NET_WM_STATE_STICKY";
    pub const _NET_WM_STATE_MAXIMIZED_VERT: &str = "_NET_WM_STATE_MAXIMIZED_VERT";
    pub const _NET_WM_STATE_MAXIMIZED_HORZ: &str = "_NET_WM_STATE_MAXIMIZED_HORZ";
    pub const _NET_WM_STATE_SHADED: &str = "_NET_WM_STATE_SHADED";
    pub const _NET_WM_STATE_SKIP_TASKBAR: &str = "_NET_WM_STATE_SKIP_TASKBAR";
    pub const _NET_WM_STATE_SKIP_PAGER: &str = "_NET_WM_STATE_SKIP_PAGER";
    pub const _NET_WM_STATE_HIDDEN: &str = "_NET_WM_STATE_HIDDEN";
    pub const _NET_WM_STATE_FULLSCREEN: &str = "_NET_WM_STATE_FULLSCREEN";
    pub const _NET_WM_STATE_ABOVE: &str = "_NET_WM_STATE_ABOVE";
    pub const _NET_WM_STATE_BELOW: &str = "_NET_WM_STATE_BELOW";
    pub const _NET_WM_STATE_DEMANDS_ATTENTION: &str = "_NET_WM_STATE_DEMANDS_ATTENTION";
    pub const _NET_WM_ALLOWED_ACTIONS: &str = "_NET_WM_ALLOWED_ACTIONS";
    pub const _NET_WM_ACTION_MOVE: &str = "_NET_WM_ACTION_MOVE";
    pub const _NET_WM_ACTION_RESIZE: &str = "_NET_WM_ACTION_RESIZE";
    pub const _NET_WM_ACTION_MINIMIZE: &str = "_NET_WM_ACTION_MINIMIZE";
    pub const _NET_WM_ACTION_SHADE: &str = "_NET_WM_ACTION_SHADE";
    pub const _NET_WM_ACTION_STICK: &str = "_NET_WM_ACTION_STICK";
    pub const _NET_WM_ACTION_MAXIMIZE_HORZ: &str = "_NET_WM_ACTION_MAXIMIZE_HORZ";
    pub const _NET_WM_ACTION_MAXIMIZE_VERT: &str = "_NET_WM_ACTION_MAXIMIZE_VERT";
    pub const _NET_WM_ACTION_FULLSCREEN: &str = "_NET_WM_ACTION_FULLSCREEN";
    pub const _NET_WM_ACTION_CHANGE_DESKTOP: &str = "_NET_WM_ACTION_CHANGE_DESKTOP";
    pub const _NET_WM_ACTION_CLOSE: &str = "_NET_WM_ACTION_CLOSE";
    pub const _NET_WM_STRUT: &str = "_NET_WM_STRUT";
    pub const _NET_WM_STRUT_PARTIAL: &str = "_NET_WM_STRUT_PARTIAL";
    pub const _NET_WM_ICON: &str = "_NET_WM_ICON";
    pub const _NET_WM_PID: &str = "_NET_WM_PID";
    pub const _NET_WM_USER_TIME: &str = "_NET_WM_USER_TIME";
    pub const _NET_STARTUP_ID: &str = "_NET_STARTUP_ID";
    pub const _NET_SUPPORTED: &str = "_NET_SUPPORTED";
    pub const _NET_SUPPORTING_WM_CHECK: &str = "_NET_SUPPORTING_WM_CHECK";
    pub const _NET_VIRTUAL_ROOTS: &str = "_NET_VIRTUAL_ROOTS";
    pub const _NET_DESKTOP_NAMES: &str = "_NET_DESKTOP_NAMES";
    pub const _NET_CURRENT_DESKTOP: &str = "_NET_CURRENT_DESKTOP";
    pub const _NET_NUMBER_OF_DESKTOPS: &str = "_NET_NUMBER_OF_DESKTOPS";
    pub const _NET_ACTIVE_WINDOW: &str = "_NET_ACTIVE_WINDOW";
    pub const _NET_WORKAREA: &str = "_NET_WORKAREA";
    pub const _NET_CLIENT_LIST: &str = "_NET_CLIENT_LIST";
    pub const _NET_CLIENT_LIST_STACKING: &str = "_NET_CLIENT_LIST_STACKING";
}