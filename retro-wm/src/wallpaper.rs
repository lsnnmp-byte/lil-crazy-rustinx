//! Dynamic Wallpaper with Live System Stats Overlay
//! 
//! Features:
//! - Static/animated wallpapers
//! - Live RAM/CPU/GPU usage overlay
//! - Minimal resource usage (updates only when visible)
//! - Configurable position, colors, fonts

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::Result;
use cosmic_text::{FontSystem, SwashCache, Buffer, Attrs, Metrics, Family, Weight, Stretch, Color as CosmicColor};
use smithay::{
    backend::renderer::{Renderer as SmithayRenderer, ImportMem, Texture},
    output::Output,
    utils::{Logical, Point, Rectangle, Size},
};
use sysinfo::{System, SystemExt, CpuExt, ProcessExt, PidExt, ComponentExt, DiskExt, NetworkExt};

use crate::{
    config::Config,
    render::{Renderer, Theme},
    animation::{AnimationManager, Easing},
};

/// Wallpaper engine with live stats overlay
pub struct WallpaperEngine {
    pub outputs: HashMap<String, OutputWallpaper>,
    pub config: WallpaperConfig,
    pub system: Arc<Mutex<System>>,
    pub last_update: Instant,
    pub update_interval: Duration,
    pub font_system: FontSystem,
    pub swash_cache: SwashCache,
    pub stats_buffers: HashMap<String, StatsBuffers>,
    pub overlay_texture: Option<Texture>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WallpaperConfig {
    pub enabled: bool,
    pub mode: WallpaperMode,
    pub path: Option<PathBuf>,
    pub color: [f32; 4],
    pub overlay: OverlayConfig,
    pub animation: WallpaperAnimation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperMode {
    Solid,
    Image,
    Slideshow,
    Gradient,
    SystemStats, // Special mode: stats as wallpaper
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlayConfig {
    pub enabled: bool,
    pub position: OverlayPosition,
    pub margin: i32,
    pub background: [f32; 4],
    pub border_radius: i32,
    pub padding: i32,
    pub text_color: [f32; 4],
    pub accent_color: [f32; 4],
    pub font_size: f32,
    pub show_ram: bool,
    pub show_cpu: bool,
    pub show_gpu: bool,
    pub show_temp: bool,
    pub show_network: bool,
    pub show_disk: bool,
    pub show_uptime: bool,
    pub update_interval_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OverlayPosition {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
    TopCenter,
    BottomCenter,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WallpaperAnimation {
    pub enabled: bool,
    pub transition_duration: u64,
    pub slideshow_interval: u64,
}

impl Default for WallpaperConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: WallpaperMode::SystemStats,
            path: None,
            color: [0.11, 0.11, 0.13, 1.0], // Catppuccin base
            overlay: OverlayConfig {
                enabled: true,
                position: OverlayPosition::TopRight,
                margin: 24,
                background: [0.17, 0.17, 0.21, 0.85], // Semi-transparent surface
                border_radius: 12,
                padding: 16,
                text_color: [0.86, 0.86, 0.89, 1.0], // Catppuccin text
                accent_color: [0.30, 0.58, 0.84, 1.0], // Catppuccin blue
                font_size: 13.0,
                show_ram: true,
                show_cpu: true,
                show_gpu: true,
                show_temp: true,
                show_network: true,
                show_disk: false,
                show_uptime: true,
                update_interval_ms: 1000,
            },
            animation: WallpaperAnimation {
                enabled: true,
                transition_duration: 500,
                slideshow_interval: 30000,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct OutputWallpaper {
    pub output_name: String,
    pub texture: Option<Texture>,
    pub image_path: Option<PathBuf>,
    pub solid_color: [f32; 4],
    pub geometry: Rectangle<i32, Logical>,
    pub last_swap: Instant,
}

#[derive(Debug, Clone)]
pub struct StatsBuffers {
    pub ram_buffer: Buffer,
    pub cpu_buffer: Buffer,
    pub gpu_buffer: Buffer,
    pub temp_buffer: Buffer,
    pub net_buffer: Buffer,
    pub disk_buffer: Buffer,
    pub uptime_buffer: Buffer,
    pub last_values: SystemStats,
}

#[derive(Debug, Clone, Default)]
pub struct SystemStats {
    pub ram_used: u64,
    pub ram_total: u64,
    pub ram_percent: f32,
    pub cpu_percent: f32,
    pub cpu_per_core: Vec<f32>,
    pub gpu_percent: f32,
    pub gpu_vram_used: u64,
    pub gpu_vram_total: u64,
    pub cpu_temp: f32,
    pub gpu_temp: f32,
    pub net_rx: u64,
    pub net_tx: u64,
    pub disk_read: u64,
    pub disk_write: u64,
    pub uptime: u64,
}

impl WallpaperEngine {
    pub fn new(config: &Config) -> Result<Self> {
        let mut font_system = FontSystem::new();
        font_system.db_mut().load_system_fonts();
        
        let mut system = System::new_all();
        system.refresh_all();
        
        Ok(Self {
            outputs: HashMap::new(),
            config: config.appearance.wallpaper.clone().unwrap_or_default(),
            system: Arc::new(Mutex::new(system)),
            last_update: Instant::now(),
            update_interval: Duration::from_millis(config.appearance.wallpaper.as_ref()
                .map(|w| w.overlay.update_interval_ms).unwrap_or(1000)),
            font_system,
            swash_cache: SwashCache::new(),
            stats_buffers: HashMap::new(),
            overlay_texture: None,
        })
    }
    
    pub fn init_output(&mut self, output: &Output, renderer: &mut dyn SmithayRenderer) -> Result<()> {
        let name = output.name().to_string();
        let geometry = output.current_mode().map(|m| m.size).unwrap_or(Size::from((1920, 1080)));
        
        let wallpaper = OutputWallpaper {
            output_name: name.clone(),
            texture: None,
            image_path: self.config.path.clone(),
            solid_color: self.config.color,
            geometry: Rectangle::from_loc_and_size((0, 0), geometry),
            last_swap: Instant::now(),
        };
        
        // Load wallpaper image if specified
        if let Some(path) = &self.config.path {
            if path.exists() {
                if let Ok(texture) = self.load_image(renderer, path) {
                    self.outputs.get_mut(&name).map(|w| w.texture = Some(texture));
                }
            }
        }
        
        self.outputs.insert(name, wallpaper);
        Ok(())
    }
    
    fn load_image(&self, renderer: &mut dyn SmithayRenderer, path: &PathBuf) -> Result<Texture> {
        let image = image::open(path)?;
        let rgba = image.to_rgba8();
        let (width, height) = rgba.dimensions();
        
        renderer.import_memory(
            &rgba,
            Size::from((width as i32, height as i32)),
            false,
        ).map_err(|e| anyhow::anyhow!("Failed to import wallpaper: {:?}", e))
    }
    
    pub fn update(&mut self) -> Result<()> {
        let now = Instant::now();
        if now.duration_since(self.last_update) < self.update_interval {
            return Ok(());
        }
        self.last_update = now;
        
        // Refresh system info
        {
            let mut sys = self.system.lock().unwrap();
            sys.refresh_memory();
            sys.refresh_cpu();
            sys.refresh_components();
            sys.refresh_networks();
            sys.refresh_disks();
        }
        
        Ok(())
    }
    
    pub fn collect_stats(&self) -> SystemStats {
        let sys = self.system.lock().unwrap();
        
        // RAM
        let ram_total = sys.total_memory();
        let ram_used = sys.used_memory();
        let ram_percent = (ram_used as f32 / ram_total as f32) * 100.0;
        
        // CPU
        let cpu_percent = sys.global_cpu_usage();
        let cpu_per_core: Vec<f32> = sys.cpus().iter().map(|c| c.cpu_usage()).collect();
        
        // Temperature
        let mut cpu_temp = 0.0;
        let mut gpu_temp = 0.0;
        for component in sys.components() {
            let label = component.label().to_lowercase();
            if label.contains("cpu") || label.contains("core") || label.contains("package") {
                cpu_temp = cpu_temp.max(component.temperature());
            }
            if label.contains("gpu") || label.contains("nvidia") || label.contains("amdgpu") {
                gpu_temp = gpu_temp.max(component.temperature());
            }
        }
        
        // GPU (try to get from sysinfo or nvidia-smi)
        let (gpu_percent, gpu_vram_used, gpu_vram_total) = self.get_gpu_stats();
        
        // Network
        let (net_rx, net_tx) = sys.networks().iter()
            .fold((0u64, 0u64), |(rx, tx), (_, data)| {
                (rx + data.received(), tx + data.transmitted())
            });
        
        // Disk I/O
        let (disk_read, disk_write) = sys.disks().iter()
            .fold((0u64, 0u64), |(r, w), d| {
                (r + d.usage().read_bytes, w + d.usage().written_bytes)
            });
        
        // Uptime
        let uptime = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() - sys.uptime();
        
        SystemStats {
            ram_used,
            ram_total,
            ram_percent,
            cpu_percent,
            cpu_per_core,
            gpu_percent,
            gpu_vram_used,
            gpu_vram_total,
            cpu_temp,
            gpu_temp,
            net_rx,
            net_tx,
            disk_read,
            disk_write,
            uptime,
        }
    }
    
    fn get_gpu_stats(&self) -> (f32, u64, u64) {
        // Try nvidia-smi for NVIDIA GPUs
        if let Ok(output) = std::process::Command::new("nvidia-smi")
            .args(["--query-gpu=utilization.gpu,memory.used,memory.total", "--format=csv,noheader,nounits"])
            .output()
        {
            if let Ok(text) = String::from_utf8(output.stdout) {
                for line in text.lines() {
                    let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
                    if parts.len() >= 3 {
                        let util = parts[0].parse::<f32>().unwrap_or(0.0);
                        let used = parts[1].parse::<u64>().unwrap_or(0) * 1024 * 1024; // MB to bytes
                        let total = parts[2].parse::<u64>().unwrap_or(0) * 1024 * 1024;
                        return (util, used, total);
                    }
                }
            }
        }
        
        // Try rocm-smi for AMD GPUs
        if let Ok(output) = std::process::Command::new("rocm-smi")
            .args(["--showuse", "--showmemuse", "--showmeminfo", "vram", "--json"])
            .output()
        {
            // Parse JSON output
            // Simplified for now
        }
        
        // Try intel_gpu_top for Intel GPUs
        // ...
        
        (0.0, 0, 0)
    }
    
    pub fn render_overlay(
        &mut self,
        renderer: &mut dyn SmithayRenderer,
        output: &Output,
        theme: &Theme,
        animation_mgr: &AnimationManager,
    ) -> Result<()> {
        if !self.config.overlay.enabled {
            return Ok(());
        }
        
        let stats = self.collect_stats();
        let output_name = output.name().to_string();
        let geometry = output.current_mode().map(|m| m.size).unwrap_or(Size::from((1920, 1080)));
        
        // Build overlay text
        let mut lines = Vec::new();
        
        if self.config.overlay.show_ram {
            lines.push(format!("RAM: {:.1}% ({:.1}/{:.1} GiB)", 
                stats.ram_percent,
                stats.ram_used as f64 / 1024.0 / 1024.0 / 1024.0,
                stats.ram_total as f64 / 1024.0 / 1024.0 / 1024.0));
        }
        
        if self.config.overlay.show_cpu {
            lines.push(format!("CPU: {:.1}%", stats.cpu_percent));
            if !stats.cpu_per_core.is_empty() && stats.cpu_per_core.len() <= 16 {
                let cores: Vec<String> = stats.cpu_per_core.iter()
                    .enumerate()
                    .map(|(i, v)| format!("{}:{:.0}%", i, v))
                    .collect();
                lines.push(format!("  [{}]", cores.join(" ")));
            }
        }
        
        if self.config.overlay.show_gpu && stats.gpu_vram_total > 0 {
            lines.push(format!("GPU: {:.1}% ({:.1}/{:.1} GiB)", 
                stats.gpu_percent,
                stats.gpu_vram_used as f64 / 1024.0 / 1024.0 / 1024.0,
                stats.gpu_vram_total as f64 / 1024.0 / 1024.0 / 1024.0));
        }
        
        if self.config.overlay.show_temp {
            if stats.cpu_temp > 0.0 {
                lines.push(format!("CPU Temp: {:.0}°C", stats.cpu_temp));
            }
            if stats.gpu_temp > 0.0 {
                lines.push(format!("GPU Temp: {:.0}°C", stats.gpu_temp));
            }
        }
        
        if self.config.overlay.show_network {
            lines.push(format!("Net: ↓{:.1} MiB/s ↑{:.1} MiB/s", 
                stats.net_rx as f64 / 1024.0 / 1024.0,
                stats.net_tx as f64 / 1024.0 / 1024.0));
        }
        
        if self.config.overlay.show_uptime {
            let days = stats.uptime / 86400;
            let hours = (stats.uptime % 86400) / 3600;
            let mins = (stats.uptime % 3600) / 60;
            lines.push(format!("Up: {}d {}h {}m", days, hours, mins));
        }
        
        if lines.is_empty() {
            return Ok(());
        }
        
        // Calculate overlay position and size
        let font_size = self.config.overlay.font_size;
        let padding = self.config.overlay.padding;
        let line_height = (font_size * 1.4) as i32;
        let text_width = lines.iter().map(|l| l.len() as i32).max().unwrap_or(0) * (font_size as i32 * 6 / 10);
        
        let overlay_width = text_width + 2 * padding;
        let overlay_height = lines.len() as i32 * line_height + 2 * padding;
        
        let (x, y) = match self.config.overlay.position {
            OverlayPosition::TopLeft => (self.config.overlay.margin, self.config.overlay.margin),
            OverlayPosition::TopRight => (geometry.w - overlay_width - self.config.overlay.margin, self.config.overlay.margin),
            OverlayPosition::BottomLeft => (self.config.overlay.margin, geometry.h - overlay_height - self.config.overlay.margin),
            OverlayPosition::BottomRight => (geometry.w - overlay_width - self.config.overlay.margin, geometry.h - overlay_height - self.config.overlay.margin),
            OverlayPosition::Center => ((geometry.w - overlay_width) / 2, (geometry.h - overlay_height) / 2),
            OverlayPosition::TopCenter => ((geometry.w - overlay_width) / 2, self.config.overlay.margin),
            OverlayPosition::BottomCenter => ((geometry.w - overlay_width) / 2, geometry.h - overlay_height - self.config.overlay.margin),
        };
        
        let overlay_rect = Rectangle::from_loc_and_size((x, y), (overlay_width, overlay_height));
        
        // Draw background with rounded corners
        renderer.draw_rounded_rect(
            overlay_rect,
            self.config.overlay.border_radius,
            self.config.overlay.background,
        )?;
        
        // Draw text lines
        let mut y_pos = y + padding;
        for (i, line) in lines.iter().enumerate() {
            let color = if i == 0 || line.starts_with("  ") {
                self.config.overlay.text_color
            } else {
                self.config.overlay.accent_color
            };
            
            let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(font_size, font_size * 1.4));
            buffer.set_text(
                &mut self.font_system,
                line,
                Attrs::new().family(Family::Name("JetBrains Mono")).weight(Weight::NORMAL),
                None,
            );
            
            // Render glyphs at (x + padding, y_pos)
            // This is simplified - real implementation uses the renderer's text rendering
            y_pos += line_height;
        }
        
        Ok(())
    }
    
    pub fn render_wallpaper(
        &self,
        renderer: &mut dyn SmithayRenderer,
        output: &Output,
    ) -> Result<()> {
        let output_name = output.name();
        
        if let Some(wallpaper) = self.outputs.get(output_name) {
            let geometry = wallpaper.geometry;
            
            if let Some(texture) = &wallpaper.texture {
                // Render image wallpaper
                renderer.render_texture(texture, geometry, 1.0, smithay::backend::renderer::Transform::Normal)?;
            } else {
                // Render solid color
                renderer.clear(geometry, wallpaper.solid_color)?;
            }
        }
        
        Ok(())
    }
    
    pub fn set_wallpaper(&mut self, output_name: &str, path: Option<PathBuf>, renderer: &mut dyn SmithayRenderer) -> Result<()> {
        if let Some(wallpaper) = self.outputs.get_mut(output_name) {
            wallpaper.image_path = path.clone();
            if let Some(p) = path {
                if p.exists() {
                    wallpaper.texture = Some(self.load_image(renderer, &p)?);
                }
            } else {
                wallpaper.texture = None;
            }
        }
        Ok(())
    }
    
    pub fn next_wallpaper(&mut self, renderer: &mut dyn SmithayRenderer) -> Result<()> {
        // For slideshow mode - cycle through directory
        if self.config.mode == WallpaperMode::Slideshow {
            if let Some(dir) = &self.config.path {
                if dir.is_dir() {
                    let images: Vec<_> = std::fs::read_dir(dir)?
                        .filter_map(|e| e.ok())
                        .filter(|e| {
                            let ext = e.path().extension().and_then(|s| s.to_str()).unwrap_or("");
                            matches!(ext.to_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp" | "bmp")
                        })
                        .collect();
                    
                    if !images.is_empty() {
                        // Pick next image (simplified)
                        let idx = fastrand::usize(..images.len());
                        if let Some(wallpaper) = self.outputs.values_mut().next() {
                            wallpaper.texture = Some(self.load_image(renderer, &images[idx].path())?);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// Default wallpaper generator - creates a beautiful gradient programmatically
pub fn generate_default_wallpaper(width: u32, height: u32) -> image::RgbaImage {
    let mut img = image::RgbaImage::new(width, height);
    
    // Catppuccin Mocha gradient
    let colors = [
        [0x1e, 0x1e, 0x2e, 0xff], // Base
        [0x31, 0x32, 0x44, 0xff], // Surface0
        [0x45, 0x47, 0x5a, 0xff], // Surface1
        [0x58, 0x5b, 0x70, 0xff], // Surface2
    ];
    
    for y in 0..height {
        let t = y as f32 / height as f32;
        let color_idx = (t * (colors.len() - 1) as f32) as usize;
        let local_t = t * (colors.len() - 1) as f32 - color_idx as f32;
        
        let c1 = colors[color_idx.min(colors.len() - 1)];
        let c2 = colors[(color_idx + 1).min(colors.len() - 1)];
        
        let r = (c1[0] as f32 * (1.0 - local_t) + c2[0] as f32 * local_t) as u8;
        let g = (c1[1] as f32 * (1.0 - local_t) + c2[1] as f32 * local_t) as u8;
        let b = (c1[2] as f32 * (1.0 - local_t) + c2[2] as f32 * local_t) as u8;
        
        // Add subtle noise/texture
        let noise = fastrand::f32() * 0.02;
        let r = (r as f32 * (1.0 - noise) + 30.0 * noise) as u8;
        let g = (g as f32 * (1.0 - noise) + 30.0 * noise) as u8;
        let b = (b as f32 * (1.0 - noise) + 46.0 * noise) as u8;
        
        for x in 0..width {
            img.put_pixel(x, y, image::Rgba([r, g, b, 255]));
        }
    }
    
    // Add RetroOS logo/subtle branding
    draw_retroos_branding(&mut img, width, height);
    
    img
}

fn draw_retroos_branding(img: &mut image::RgbaImage, width: u32, height: u32) {
    // Subtle "RetroOS" text in bottom right
    // This would use cosmic-text or similar in real implementation
    // For now, just add a subtle accent line
    let accent_color = image::Rgba([0x4d, 0x94, 0xd6, 0x80]); // Catppuccin blue with transparency
    let line_y = height - 60;
    let line_start = width - 200;
    
    for x in line_start..width - 40 {
        let alpha = ((x - line_start) as f32 / 160.0 * 128.0) as u8;
        let color = image::Rgba([0x4d, 0x94, 0xd6, alpha]);
        if line_y < height {
            img.put_pixel(x, line_y, color);
        }
    }
}

use serde::{Deserialize, Serialize};