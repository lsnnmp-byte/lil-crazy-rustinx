//! RetroOS Window Manager - Wayland Compositor & Desktop Shell
//! 
//! A lightweight, fast, and beautiful Wayland compositor written in Rust.
//! Features tiling and floating window management, a modern taskbar,
//! Super-key start menu, system tray, and smooth animations.

pub mod animation;
pub mod config;
pub mod input;
pub mod render;
pub mod shell;
pub mod state;
pub mod start_menu;
pub mod system_tray;
pub mod taskbar;
pub mod wallpaper;
pub mod window;
pub mod workspace;
pub mod xwayland;

use anyhow::Result;
use smithay::reexports::wayland_server::DisplayHandle;

pub use config::Config;
pub use state::RetroState;
pub use wallpaper::{WallpaperEngine, WallpaperConfig, OverlayConfig, OverlayPosition, generate_default_wallpaper};

/// Initialize the RetroOS compositor
pub fn init_compositor(config: Config) -> Result<RetroState> {
    let display = smithay::reexports::wayland_server::Display::new();
    let dh = display.handle();
    
    // Initialize Smithay components
    let compositor_state = smithay::wayland::compositor::CompositorState::new(&dh);
    let shm_state = smithay::wayland::shm::ShmState::new(&dh, vec![]);
    let xdg_shell_state = smithay::wayland::shell::xdg::XdgShellState::new(&dh);
    let layer_shell_state = smithay::wayland::shell::wlr_layer::LayerShellState::new(&dh);
    let output_manager_state = smithay::wayland::output::OutputManagerState::new(&dh);
    let dmabuf_state = smithay::wayland::dmabuf::DmabufState::new(&dh);
    let seat_state = smithay::wayland::seat::SeatState::new(&dh);
    
    // Create session
    let session = smithay::backend::session::AutoSession::new(
        std::os::fd::OwnedFd::from(std::fs::File::open("/dev/dri/card0")?)
    )?;
    
    Ok(RetroState::new(
        dh,
        config,
        compositor_state,
        shm_state,
        xdg_shell_state,
        layer_shell_state,
        output_manager_state,
        dmabuf_state,
        seat_state,
        Box::new(session),
    ))
}

/// Run the compositor main loop
pub fn run_compositor(mut state: RetroState) -> Result<()> {
    let mut event_loop: calloop::EventLoop<RetroState> = calloop::EventLoop::try_new()?;
    
    // Set up event sources
    // ... (DRM, input, timers, etc.)
    
    // Main loop
    loop {
        event_loop.dispatch(std::time::Duration::from_millis(16), &mut state)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_config_default() {
        let config = Config::default();
        assert_eq!(config.workspace.count, 10);
        assert!(config.taskbar.enabled);
        assert!(config.start_menu.enabled);
    }
    
    #[test]
    fn test_theme_default() {
        let theme = crate::render::Theme::default();
        assert_eq!(theme.background_color, [0.11, 0.11, 0.13, 1.0]);
    }
}