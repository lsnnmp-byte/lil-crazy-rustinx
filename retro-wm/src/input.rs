//! Input handling for RetroOS compositor

use std::collections::HashMap;

use smithay::{
    input::{
        keyboard::{KeyboardHandle, KeyEvent, Keysym, ModifiersState},
        pointer::{PointerHandle, PointerInnerHandle, ButtonEvent, MotionEvent, AxisEvent, GestureEvent},
        seat::{Capability, Seat, SeatHandler, SeatState},
        touch::{DownEvent, MotionEvent as TouchMotion, UpEvent, FrameEvent, CancelEvent},
        InputEvent, InputHandler,
    },
    reexports::wayland_server::protocol::{wl_keyboard, wl_pointer, wl_touch},
    utils::{Logical, Point},
};

use crate::{
    state::RetroState,
    window::{RetroWindow, WindowState, WindowEdge, DecorationHit},
    workspace::WorkspaceManager,
    taskbar::Taskbar,
    start_menu::StartMenu,
    system_tray::SystemTray,
    config::Keybindings,
};

impl InputHandler for RetroState {
    fn pointer_handle(&self) -> PointerHandle {
        self.seat.get_pointer().unwrap().clone()
    }
    
    fn keyboard_handle(&self) -> KeyboardHandle {
        self.seat.get_keyboard().unwrap().clone()
    }
}

impl SeatHandler for RetroState {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    
    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&wl_surface::WlSurface>) {
        self.keyboard_focus = focused.cloned();
        
        if let Some(surface) = focused {
            // Find window and activate
            if let Some(window) = self.space.elements().find(|w| w.surface() == surface) {
                window.activate();
                self.taskbar.set_active_window(Some(window.id));
            }
        } else {
            self.taskbar.set_active_window(None);
        }
    }
}

// Keyboard handling
pub fn handle_keyboard(
    state: &mut RetroState,
    handle: &KeyboardHandle,
    event: &KeyEvent,
) {
    let keysym = event.keysym();
    let state_pressed = event.state() == wl_keyboard::KeyState::Pressed;
    
    if !state_pressed {
        return;
    }
    
    let modifiers = handle.current_modifiers();
    
    // Check for global keybindings
    if let Some(action) = match_keybinding(modifiers, keysym, &state.config.keybindings) {
        execute_action(state, action);
        return;
    }
    
    // If start menu is open, handle keys there
    if state.start_menu.is_open() {
        if let Some(action) = state.start_menu.handle_key(keysym, event.state()) {
            execute_start_menu_action(state, action);
        }
        return;
    }
    
    // Forward to focused window
    if let Some(surface) = &state.keyboard_focus {
        handle.keyboard().unwrap().input(event);
    }
}

fn match_keybinding(
    modifiers: ModifiersState,
    keysym: Keysym,
    keybindings: &Keybindings,
) -> Option<crate::config::Action> {
    let mod_str = format_modifiers(modifiers);
    let key_str = keysym_to_string(keysym);
    let binding = format!("{}{}", mod_str, key_str);
    
    keybindings.bindings.get(&binding).cloned()
}

fn format_modifiers(modifiers: ModifiersState) -> String {
    let mut s = String::new();
    if modifiers.ctrl { s.push_str("Ctrl+"); }
    if modifiers.alt { s.push_str("Alt+"); }
    if modifiers.shift { s.push_str("Shift+"); }
    if modifiers.logo { s.push_str("Super+"); }
    s
}

fn keysym_to_string(keysym: Keysym) -> String {
    match keysym {
        Keysym::Return => "Return".to_string(),
        Keysym::Escape => "Escape".to_string(),
        Keysym::Tab => "Tab".to_string(),
        Keysym::Space => "Space".to_string(),
        Keysym::Left => "Left".to_string(),
        Keysym::Right => "Right".to_string(),
        Keysym::Up => "Up".to_string(),
        Keysym::Down => "Down".to_string(),
        Keysym::F1 => "F1".to_string(),
        Keysym::F2 => "F2".to_string(),
        Keysym::F3 => "F3".to_string(),
        Keysym::F4 => "F4".to_string(),
        Keysym::F5 => "F5".to_string(),
        Keysym::F6 => "F6".to_string(),
        Keysym::F7 => "F7".to_string(),
        Keysym::F8 => "F8".to_string(),
        Keysym::F9 => "F9".to_string(),
        Keysym::F10 => "F10".to_string(),
        Keysym::F11 => "F11".to_string(),
        Keysym::F12 => "F12".to_string(),
        k => format!("{:?}", k),
    }
}

fn execute_action(state: &mut RetroState, action: crate::config::Action) {
    use crate::config::Action;
    
    match action {
        Action::Spawn { command } => {
            std::process::Command::new("sh")
                .arg("-c")
                .arg(&command)
                .spawn()
                .ok();
        }
        Action::KillWindow => {
            if let Some(window) = state.space.elements().find(|w| w.state != WindowState::Minimized) {
                window.close();
            }
        }
        Action::ToggleFullscreen => {
            if let Some(window) = state.space.elements().find(|w| w.state != WindowState::Minimized) {
                window.toggle_fullscreen();
            }
        }
        Action::ToggleMaximize => {
            if let Some(window) = state.space.elements().find(|w| w.state != WindowState::Minimized) {
                window.maximize();
            }
        }
        Action::Minimize => {
            if let Some(window) = state.space.elements().find(|w| w.state != WindowState::Minimized) {
                window.minimize();
            }
        }
        Action::SwitchWorkspace { workspace } => {
            state.workspace_manager.switch_to(workspace);
        }
        Action::SwitchWorkspaceRelative { delta } => {
            let current = state.workspace_manager.current;
            let count = state.workspace_manager.workspaces.len();
            let new = ((current as i32 + delta).rem_euclid(count as i32)) as usize;
            state.workspace_manager.switch_to(new);
        }
        Action::SwitchToLastWorkspace => {
            state.workspace_manager.switch_to_last();
        }
        Action::MoveToWorkspace { workspace } => {
            if let Some(window) = state.space.elements().find(|w| w.state != WindowState::Minimized) {
                state.workspace_manager.send_window_to_workspace(window.id, workspace);
            }
        }
        Action::MoveToWorkspaceRelative { delta } => {
            if let Some(window) = state.space.elements().find(|w| w.state != WindowState::Minimized) {
                let current = window.workspace;
                let count = state.workspace_manager.workspaces.len();
                let new = ((current as i32 + delta).rem_euclid(count as i32)) as usize;
                state.workspace_manager.send_window_to_workspace(window.id, new);
            }
        }
        Action::ToggleStartMenu => {
            state.toggle_start_menu();
        }
        Action::ShowRunDialog => {
            // Launch application launcher (rofi, wofi, etc.)
            std::process::Command::new("rofi")
                .args(["-show", "drun"])
                .spawn()
                .ok();
        }
        Action::LockSession => {
            std::process::Command::new("loginctl")
                .args(["lock-session"])
                .spawn()
                .ok();
        }
        Action::Logout => {
            std::process::Command::new("loginctl")
                .args(["terminate-session", "$XDG_SESSION_ID"])
                .spawn()
                .ok();
        }
        Action::Suspend => {
            std::process::Command::new("systemctl")
                .args(["suspend"])
                .spawn()
                .ok();
        }
        Action::Reboot => {
            std::process::Command::new("systemctl")
                .args(["reboot"])
                .spawn()
                .ok();
        }
        Action::Shutdown => {
            std::process::Command::new("systemctl")
                .args(["poweroff"])
                .spawn()
                .ok();
        }
        Action::ReloadConfig => {
            if let Ok(config) = crate::config::Config::load() {
                state.config = config;
            }
        }
        Action::QuitWM => {
            std::process::exit(0);
        }
        _ => {}
    }
}

fn execute_start_menu_action(state: &mut RetroState, action: crate::start_menu::StartMenuAction) {
    use crate::start_menu::StartMenuAction;
    
    match action {
        StartMenuAction::Close => {
            state.start_menu.open = false;
        }
        StartMenuAction::LaunchApp(exec, terminal) => {
            let cmd = if terminal {
                format!("foot -e {}", exec)
            } else {
                exec
            };
            std::process::Command::new("sh")
                .arg("-c")
                .arg(&cmd)
                .spawn()
                .ok();
            state.start_menu.open = false;
        }
        StartMenuAction::OpenSettings => {
            std::process::Command::new("gnome-control-center")
                .spawn()
                .ok();
            state.start_menu.open = false;
        }
        StartMenuAction::OpenPowerMenu => {
            state.start_menu.show_power_menu = !state.start_menu.show_power_menu;
        }
        StartMenuAction::PowerAction(power) => {
            use crate::start_menu::PowerAction;
            match power {
                PowerAction::Shutdown => std::process::Command::new("systemctl").args(["poweroff"]).spawn().ok(),
                PowerAction::Reboot => std::process::Command::new("systemctl").args(["reboot"]).spawn().ok(),
                PowerAction::Suspend => std::process::Command::new("systemctl").args(["suspend"]).spawn().ok(),
                PowerAction::Hibernate => std::process::Command::new("systemctl").args(["hibernate"]).spawn().ok(),
                PowerAction::Logout => std::process::Command::new("loginctl").args(["terminate-session", "$XDG_SESSION_ID"]).spawn().ok(),
                PowerAction::Lock => std::process::Command::new("loginctl").args(["lock-session"]).spawn().ok(),
            }
            state.start_menu.open = false;
        }
    }
}

// Pointer handling
pub fn handle_pointer_motion(
    state: &mut RetroState,
    handle: &PointerHandle,
    event: &MotionEvent,
) {
    let pos = event.position();
    state.pointer_location = pos;
    
    // Check if we're in a window move/resize operation
    if let Some(window) = state.space.elements().find(|w| w.state != WindowState::Minimized) {
        if window.decoration.resize_edge != WindowEdge::None {
            window.update_resize(pos);
            return;
        }
    }
    
    // Check taskbar hover
    state.taskbar.handle_pointer_enter(pos);
    
    // Check start menu hover
    if state.start_menu.is_open() {
        if let Some(action) = state.start_menu.handle_pointer(pos, false) {
            // Handle hover
        }
    }
    
    // Check system tray hover
    state.system_tray.handle_pointer(pos, false);
    
    // Forward to focused surface
    handle.motion(pos, event.time());
}

pub fn handle_pointer_button(
    state: &mut RetroState,
    handle: &PointerHandle,
    event: &ButtonEvent,
) {
    let pos = state.pointer_location;
    let pressed = event.state() == wl_pointer::ButtonState::Pressed;
    
    // Start menu
    if state.start_menu.is_open() {
        if let Some(action) = state.start_menu.handle_pointer(pos, pressed) {
            execute_start_menu_action(state, action);
            return;
        }
    }
    
    // Taskbar
    if let Some(action) = state.taskbar.handle_pointer_press(pos) {
        match action {
            crate::taskbar::TaskbarAction::ToggleStartMenu => state.toggle_start_menu(),
            crate::taskbar::TaskbarAction::SwitchWorkspace(ws) => state.workspace_manager.switch_to(ws),
            crate::taskbar::TaskbarAction::ActivateWindow(id) => {
                if let Some(window) = state.space.elements().find(|w| w.id == id) {
                    window.activate();
                }
            }
            crate::taskbar::TaskbarAction::LaunchApp(cmd) => {
                std::process::Command::new("sh").arg("-c").arg(&cmd).spawn().ok();
            }
            crate::taskbar::TaskbarAction::ShowTrayMenu(id) => {
                // Handle tray menu
            }
        }
        return;
    }
    
    // System tray
    if let Some(action) = state.system_tray.handle_pointer(pos, pressed) {
        // Handle tray action
        return;
    }
    
    // Window decoration hit test
    if let Some(window) = state.space.elements().find(|w| w.state != WindowState::Minimized) {
        let hit = window.decoration_hit_test(pos);
        match hit {
            crate::window::DecorationHit::Close => {
                if pressed { window.close(); }
                return;
            }
            crate::window::DecorationHit::Maximize => {
                if pressed { window.maximize(); }
                return;
            }
            crate::window::DecorationHit::Minimize => {
                if pressed { window.minimize(); }
                return;
            }
            crate::window::DecorationHit::Titlebar => {
                if pressed {
                    // Start move
                    handle.grab(window.surface().clone(), event.serial(), pos);
                }
                return;
            }
            crate::window::DecorationHit::Resize(edge) => {
                if pressed {
                    window.start_resize(edge, pos);
                    handle.grab(window.surface().clone(), event.serial(), pos);
                }
                return;
            }
            crate::window::DecorationHit::Icon => {
                if pressed {
                    // Show window menu
                }
                return;
            }
            _ => {}
        }
    }
    
    // Forward to focused surface
    handle.button(event);
}

pub fn handle_pointer_axis(
    state: &mut RetroState,
    handle: &PointerHandle,
    event: &AxisEvent,
) {
    // Workspace switching with scroll on desktop
    if state.keyboard_focus.is_none() {
        if event.amount_v120() != 0.0 {
            let delta = if event.amount_v120() > 0.0 { -1 } else { 1 };
            state.workspace_manager.switch_to(
                ((state.workspace_manager.current as i32 + delta).rem_euclid(
                    state.workspace_manager.workspaces.len() as i32
                )) as usize
            );
            return;
        }
    }
    
    handle.axis(event);
}

pub fn handle_touch_down(
    state: &mut RetroState,
    handle: &smithay::input::touch::TouchHandle,
    event: &DownEvent,
) {
    // Touch handling for start menu, taskbar, etc.
    handle.down(event);
}

pub fn handle_touch_motion(
    state: &mut RetroState,
    handle: &smithay::input::touch::TouchHandle,
    event: &TouchMotion,
) {
    handle.motion(event);
}

pub fn handle_touch_up(
    state: &mut RetroState,
    handle: &smithay::input::touch::TouchHandle,
    event: &UpEvent,
) {
    handle.up(event);
}