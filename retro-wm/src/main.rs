//! RetroOS Window Manager - Wayland Compositor & Desktop Shell
//! 
//! Features:
//! - Tiling + floating window management
//! - Minimize/maximize/close decorations
//! - Taskbar with app icons, system tray (WiFi, time, settings)
//! - Super-key start menu (apps, settings, power)
//! - Resizable windows, animations, workspace switching

use std::{
    collections::HashMap,
    os::fd::OwnedFd,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use calloop::{
    generic::Generic,
    ping::{Ping, PingSource},
    EventLoop, Interest, Mode, PostAction,
};
use smithay::{
    backend::{
        allocator::{dmabuf::Dmabuf, Allocator},
        drm::{DrmDevice, DrmNode},
        egl::{EGLDevice, EGLDisplay},
        renderer::{Element, ImportDma, Renderer},
        session::{AutoSession, Session},
        udev::{UdevBackend, UdevEvent},
    },
    desktop::{
        layer_map_for_output, space::SpaceElement, PopupKind, Space, Window, WindowSurface,
        WindowSurfaceType, XdgToplevelSurfaceData,
    },
    input::{
        keyboard::{KeyboardHandle, Keysym, ModifiersState},
        pointer::{PointerHandle, PointerInnerHandle},
        seat::{Capability, Seat, SeatHandler, SeatState},
        touch::{DownEvent, MotionEvent, UpEvent},
        InputEvent, InputHandler,
    },
    output::{Mode as OutputMode, Output, PhysicalProperties, Subpixel},
    reexports::{
        calloop::EventLoop,
        wayland_protocols::xdg::shell::server::xdg_toplevel::XdgToplevel,
        wayland_server::{
            backend::GlobalId,
            protocol::{wl_output, wl_seat, wl_surface},
            Display, DisplayHandle,
        },
    },
    utils::{Logical, Point, Rectangle, Scale, Size, Transform},
    wayland::{
        compositor::{CompositorClientState, CompositorHandler, CompositorState},
        dmabuf::DmabufState,
        output::OutputManagerState,
        seat::SeatState as WaylandSeatState,
        shell::{
            xdg::{XdgShellHandler, XdgShellState, XdgToplevel, XdgPopup},
            wlr_layer::{
                Layer, LayerShellHandler, LayerShellState, LayerSurface, LayerSurfaceConfigure,
            },
            wlr_output_power_management::{
                OutputPowerManagementHandler, OutputPowerManagementState,
            },
        },
        shm::ShmState,
    },
    xwayland::{XWayland, XWaylandEvent, XWaylandSurface},
};

use retro_wm::{
    config::Config,
    shell::{RetroShell, RetroShellHandler},
    state::RetroState,
    window::{RetroWindow, WindowDecoration, WindowState},
    workspace::WorkspaceManager,
    taskbar::Taskbar,
    start_menu::StartMenu,
    system_tray::SystemTray,
    animation::AnimationManager,
};

mod config;
mod shell;
mod state;
mod window;
mod workspace;
mod taskbar;
mod start_menu;
mod system_tray;
mod animation;
mod render;
mod input;
mod xwayland;

fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let config = Config::load()?;
    let mut event_loop: EventLoop<RetroState> = EventLoop::try_new()?;
    let handle = event_loop.handle();

    // Initialize DRM/KMS backend
    let (udev_backend, device_fd) = UdevBackend::new(config.seat.clone())?;
    let session = AutoSession::new(device_fd)?;

    // Create Smithay state
    let display = Display::new();
    let dh = display.handle();

    // Initialize compositor components
    let compositor_state = CompositorState::new(&dh);
    let shm_state = ShmState::new(&dh, vec![]);
    let xdg_shell_state = XdgShellState::new(&dh);
    let layer_shell_state = LayerShellState::new(&dh);
    let output_manager_state = OutputManagerState::new(&dh);
    let dmabuf_state = DmabufState::new(&dh);
    let seat_state = WaylandSeatState::new(&dh);

    // Create our shell state
    let mut retro_state = RetroState::new(
        dh.clone(),
        config,
        compositor_state,
        shm_state,
        xdg_shell_state,
        layer_shell_state,
        output_manager_state,
        dmabuf_state,
        seat_state,
        session,
    );

    // Initialize XWayland
    let xwayland = XWayland::new(&dh, retro_state.xdg_shell_state().clone(), None)?;
    retro_state.set_xwayland(xwayland);

    // Start the compositor loop
    retro_state.init_outputs(&udev_backend)?;

    // Main event loop
    let mut last_frame = Instant::now();
    loop {
        let now = Instant::now();
        let delta = now - last_frame;
        last_frame = now;

        // Update animations
        retro_state.animation_manager.update(delta);

        // Process Wayland events
        dispatch_wayland_events(&mut retro_state, &display, &mut event_loop)?;

        // Render frame
        retro_state.render_all_outputs()?;

        // Handle events with timeout for smooth animation
        event_loop.dispatch(Duration::from_millis(16), &mut retro_state)?;
    }
}

fn dispatch_wayland_events(
    state: &mut RetroState,
    display: &mut Display,
    event_loop: &mut EventLoop<RetroState>,
) -> Result<()> {
    display.dispatch_clients(&mut *state)?;
    display.flush_clients()?;
    Ok(())
}