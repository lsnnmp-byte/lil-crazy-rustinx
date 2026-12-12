//! Core compositor state management

use std::{
    collections::HashMap,
    os::fd::OwnedFd,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::Result;
use calloop::{generic::Generic, ping::Ping, EventLoop, LoopHandle};
use smithay::{
    backend::{
        allocator::dmabuf::Dmabuf,
        drm::{DrmDevice, DrmNode},
        renderer::{ImportDma, Renderer},
        session::Session,
        udev::UdevBackend,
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
        output::{OutputManagerHandler, OutputManagerState},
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
        shm::{ShmHandler, ShmState},
    },
    xwayland::{XWayland, XWaylandEvent, XWaylandSurface, XWaylandHandler},
};

use crate::{
    config::Config,
    shell::RetroShell,
    window::{RetroWindow, WindowDecoration, WindowState},
    workspace::WorkspaceManager,
    taskbar::Taskbar,
    start_menu::StartMenu,
    system_tray::SystemTray,
    wallpaper::WallpaperEngine,
    animation::AnimationManager,
    render::Renderer,
};

pub struct RetroState {
    pub display_handle: DisplayHandle,
    pub config: Config,
    pub compositor_state: CompositorState,
    pub shm_state: ShmState,
    pub xdg_shell_state: XdgShellState,
    pub layer_shell_state: LayerShellState,
    pub output_manager_state: OutputManagerState,
    pub dmabuf_state: DmabufState,
    pub seat_state: WaylandSeatState,
    pub session: Box<dyn Session>,
    
    // RetroOS components
    pub space: Space<RetroWindow>,
    pub shell: RetroShell,
    pub workspace_manager: WorkspaceManager,
    pub taskbar: Taskbar,
    pub start_menu: StartMenu,
    pub system_tray: SystemTray,
    pub wallpaper: WallpaperEngine,
    pub animation_manager: AnimationManager,
    pub renderer: Renderer,
    
    // XWayland
    pub xwayland: Option<XWayland>,
    
    // Outputs
    pub outputs: HashMap<String, Output>,
    pub output_configs: HashMap<String, OutputConfig>,
    
    // Input
    pub seat: Seat<RetroState>,
    pub pointer_location: Point<f64, Logical>,
    pub keyboard_focus: Option<wl_surface::WlSurface>,
    
    // Loop handle
    pub loop_handle: LoopHandle<'static, RetroState>,
}

#[derive(Debug, Clone)]
pub struct OutputConfig {
    pub name: String,
    pub mode: Option<OutputMode>,
    pub scale: Scale<f64>,
    pub transform: Transform,
    pub position: Point<i32, Logical>,
    pub enabled: bool,
}

impl RetroState {
    pub fn new(
        display_handle: DisplayHandle,
        config: Config,
        compositor_state: CompositorState,
        shm_state: ShmState,
        xdg_shell_state: XdgShellState,
        layer_shell_state: LayerShellState,
        output_manager_state: OutputManagerState,
        dmabuf_state: DmabufState,
        seat_state: WaylandSeatState,
        session: Box<dyn Session>,
    ) -> Self {
        let space = Space::default();
        let shell = RetroShell::new(display_handle.clone());
        let workspace_manager = WorkspaceManager::new(10); // 10 workspaces
        let taskbar = Taskbar::new(display_handle.clone());
        let start_menu = StartMenu::new(display_handle.clone());
        let system_tray = SystemTray::new(display_handle.clone());
        let wallpaper = WallpaperEngine::new(&config).unwrap_or_else(|_| WallpaperEngine::new(&Config::default()).unwrap());
        let animation_manager = AnimationManager::new();
        let renderer = Renderer::new();
        
        let seat = Seat::new(&display_handle, "seat0");
        seat.add_capability(Capability::Pointer);
        seat.add_capability(Capability::Keyboard);
        seat.add_capability(Capability::Touch);
        
        Self {
            display_handle,
            config,
            compositor_state,
            shm_state,
            xdg_shell_state,
            layer_shell_state,
            output_manager_state,
            dmabuf_state,
            seat_state,
            session,
            space,
            shell,
            workspace_manager,
            taskbar,
            start_menu,
            system_tray,
            wallpaper,
            animation_manager,
            renderer,
            xwayland: None,
            outputs: HashMap::new(),
            output_configs: HashMap::new(),
            seat,
            pointer_location: Point::from((0.0, 0.0)),
            keyboard_focus: None,
            loop_handle: LoopHandle::new(),
        }
    }
    
    pub fn set_xwayland(&mut self, xwayland: XWayland) {
        self.xwayland = Some(xwayland);
    }
    
    pub fn xdg_shell_state(&self) -> &XdgShellState {
        &self.xdg_shell_state
    }
    
    pub fn init_outputs(&mut self, udev_backend: &UdevBackend) -> Result<()> {
        for device in udev_backend.device_list() {
            if let DrmNode::Render(_) = device.node_type() {
                let drm_device = DrmDevice::new(device.clone(), false)?;
                let output = Output::new(
                    device.sysname().to_string_lossy().to_string(),
                    PhysicalProperties {
                        size: Size::from((0, 0)),
                        subpixel: Subpixel::Unknown,
                        make: "Unknown".into(),
                        model: "Unknown".into(),
                    },
                );
                
                // Configure output
                let config = OutputConfig {
                    name: device.sysname().to_string_lossy().to_string(),
                    mode: None,
                    scale: Scale::from(1.0),
                    transform: Transform::Normal,
                    position: Point::from((0, 0)),
                    enabled: true,
                };
                
                self.outputs.insert(config.name.clone(), output.clone());
                self.output_configs.insert(config.name.clone(), config);
                
                // Register with output manager
                self.output_manager_state.output_created(&output);
                
                // Initialize wallpaper for this output
                if let Some(renderer) = output.renderer() {
                    let _ = self.wallpaper.init_output(&output, renderer.as_ref());
                }
            }
        }
        Ok(())
    }
    
    pub fn render_all_outputs(&mut self) -> Result<()> {
        // Update wallpaper stats
        let _ = self.wallpaper.update();
        
        for (name, output) in &self.outputs {
            if let Some(config) = self.output_configs.get(name) {
                if !config.enabled {
                    continue;
                }
                
                // Render wallpaper first
                if let Some(renderer) = output.renderer() {
                    let _ = self.wallpaper.render_wallpaper(renderer.as_ref(), output);
                }
                
                // Render workspace
                let workspace = self.workspace_manager.current_workspace();
                let elements = workspace.elements_for_output(output);
                
                // Render with our custom renderer
                self.renderer.render_output(
                    output,
                    &elements,
                    &self.space,
                    &self.taskbar,
                    &self.start_menu,
                    &self.system_tray,
                    &self.animation_manager,
                )?;
                
                // Render system stats overlay on top
                if let Some(renderer) = output.renderer() {
                    let _ = self.wallpaper.render_overlay(
                        renderer.as_ref(),
                        output,
                        &self.renderer.theme,
                        &self.animation_manager,
                    );
                }
            }
        }
        Ok(())
    }
    
    pub fn handle_new_window(&mut self, window: RetroWindow) {
        let workspace = self.workspace_manager.current_workspace_mut();
        workspace.add_window(window.clone());
        
        // Add to taskbar
        self.taskbar.add_window(&window);
        
        // Map to space
        self.space.map_element(window, workspace.current_location(), true);
    }
    
    pub fn handle_window_closed(&mut self, window: &RetroWindow) {
        self.space.unmap_element(window);
        self.taskbar.remove_window(window);
        self.workspace_manager.current_workspace_mut().remove_window(window);
    }
    
    pub fn toggle_start_menu(&mut self) {
        self.start_menu.toggle();
        if self.start_menu.is_open() {
            self.start_menu.populate_apps();
        }
    }
    
    pub fn toggle_taskbar(&mut self) {
        self.taskbar.toggle_visibility();
    }
}

// Implement Smithay handlers
impl CompositorHandler for RetroState {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }
    
    fn client_compositor_state<'a>(&'a self, client: &'a smithay::wayland::compositor::CompositorClientState) -> &'a CompositorClientState {
        client
    }
}

impl ShmHandler for RetroState {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl XdgShellHandler for RetroState {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }
    
    fn new_toplevel(&mut self, surface: XdgToplevel) {
        let window = RetroWindow::new(surface, self.display_handle.clone());
        self.handle_new_window(window);
    }
    
    fn new_popup(&mut self, surface: XdgPopup) {
        // Handle popups (menus, tooltips)
    }
}

impl LayerShellHandler for RetroState {
    fn layer_shell_state(&mut self) -> &mut LayerShellState {
        &mut self.layer_shell_state
    }
    
    fn new_layer_surface(&mut self, surface: LayerSurface) {
        let layer = surface.current_layer();
        let namespace = surface.namespace().clone();
        
        match (layer, namespace.as_str()) {
            (Layer::Background, _) => {
                // Wallpaper layer
            }
            (Layer::Bottom, _) => {
                // Taskbar layer
                self.taskbar.handle_layer_surface(surface);
            }
            (Layer::Top, "start_menu") => {
                self.start_menu.handle_layer_surface(surface);
            }
            (Layer::Overlay, "system_tray") => {
                self.system_tray.handle_layer_surface(surface);
            }
            (Layer::Overlay, _) => {
                // Popups, notifications
            }
            _ => {}
        }
    }
}

impl OutputManagerHandler for RetroState {
    fn output_manager_state(&mut self) -> &mut OutputManagerState {
        &mut self.output_manager_state
    }
}

impl SeatHandler for RetroState {
    fn seat_state(&mut self) -> &mut WaylandSeatState {
        &mut self.seat_state
    }
    
    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&wl_surface::WlSurface>) {
        self.keyboard_focus = focused.cloned();
        if let Some(surface) = focused {
            // Update window focus
            if let Some(window) = self.space.elements().find(|w| w.surface() == surface) {
                window.activate();
            }
        }
    }
}

impl InputHandler for RetroState {
    fn pointer_handle(&self) -> PointerHandle {
        self.seat.get_pointer().unwrap().clone()
    }
    
    fn keyboard_handle(&self) -> KeyboardHandle {
        self.seat.get_keyboard().unwrap().clone()
    }
}

impl OutputPowerManagementHandler for RetroState {
    fn output_power_management_state(&mut self) -> &mut OutputPowerManagementState {
        unimplemented!()
    }
}

// XWayland handling
impl XWaylandHandler for RetroState {
    fn xwayland(&mut self) -> &mut XWayland {
        self.xwayland.as_mut().unwrap()
    }
    
    fn new_xwayland_surface(&mut self, surface: XWaylandSurface) {
        let window = RetroWindow::from_xwayland(surface, self.display_handle.clone());
        self.handle_new_window(window);
    }
}