#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod light;
mod material;
mod render;
mod scene;

use glam::Vec3;
use native_core::{clock::SimulationClock, TICK};
use scene::{Player, Scene};
use std::{
    sync::{mpsc, Arc},
    time::Instant,
};
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, Window, WindowId},
};

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<render::Render>,
    receive: mpsc::Receiver<Result<Scene, String>>,
    world: Option<Scene>,
    player: Player,
    clock: SimulationClock,
    last: Instant,
    sample: Instant,
    frames: u32,
    ticks: u32,
    captured: bool,
    smoke: bool,
    passed: bool,
    error: Option<String>,
}

impl App {
    fn grab(&mut self, enable: bool) {
        if let Some(window) = &self.window {
            self.captured = if enable {
                window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))
                    .is_ok()
            } else {
                let _ = window.set_cursor_grab(CursorGrabMode::None);
                self.player.keys = [false; 4];
                self.player.jump = false;
                false
            };
            window.set_cursor_visible(!self.captured);
        }
    }
    fn frame(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        let now = Instant::now();
        let delta = now.duration_since(self.last);
        self.last = now;
        let renderer = self.renderer.as_mut().unwrap();
        let window = self.window.as_ref().unwrap();
        if self.world.is_none() {
            match self.receive.try_recv() {
                Ok(result) => {
                    let mut scene = result?;
                    if let Some(texture) = scene.texture.take() {
                        renderer.material(&texture);
                        renderer.backend.push_str(" · Local");
                    }
                    if scene.fallback {
                        renderer.backend.push_str(" · Material fallback");
                    }
                    renderer.upload(&scene.mesh);
                    scene.mesh = Vec::new();
                    self.world = Some(scene);
                    self.sample = now;
                }
                Err(mpsc::TryRecvError::Disconnected) => return Err("mesh worker stopped".into()),
                Err(mpsc::TryRecvError::Empty) => return Ok(()),
            }
        }
        let world = self.world.as_ref().unwrap();
        self.ticks += self.clock.advance(delta, 5, |_| self.player.tick(world));
        let alpha = (self.clock.backlog().as_secs_f32() / TICK.as_secs_f32()).min(1.);
        let eye = self.player.prev.lerp(self.player.pos, alpha) + Vec3::Y * 1.63;
        if renderer.draw(eye, self.player.direction())? {
            self.frames += 1
        }
        if self.smoke && self.frames >= 3 && self.ticks >= 2 {
            renderer.verify_picture(std::env::args_os().any(|a| a == "--capture"))?;
            self.passed = true;
            events.exit();
            return Ok(());
        }
        let elapsed = now.duration_since(self.sample).as_secs_f32();
        if elapsed >= 1. && self.frames > 0 {
            let fps = self.frames as f32 / elapsed;
            let tps = self.ticks as f32 / elapsed;
            window.set_title(&format!("Minecraft Rust · Terraces | {fps:.1} FPS · {:.2} ms | {tps:.1} TPS | 9 chunks {:.2} ms | {}",1000./fps,world.millis,renderer.backend));
            self.frames = 0;
            self.ticks = 0;
            self.sample = now;
        }
        Ok(())
    }
}
impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let init = || -> Result<_, String> {
            let window = Arc::new(
                events
                    .create_window(
                        Window::default_attributes()
                            .with_title("Terraces · Loading")
                            .with_inner_size(winit::dpi::LogicalSize::new(1152., 720.)),
                    )
                    .map_err(|e| e.to_string())?,
            );
            let renderer = pollster::block_on(render::Render::new(window.clone()))?;
            Ok((window, renderer))
        };
        match init() {
            Ok((window, renderer)) => {
                self.window = Some(window);
                self.renderer = Some(renderer);
                self.last = Instant::now();
            }
            Err(e) => {
                self.error = Some(e);
                events.exit()
            }
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Focused(false) => self.grab(false),
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => self.grab(true),
            WindowEvent::Resized(size) => {
                if let Some(r) = &mut self.renderer {
                    r.resize(size.width, size.height)
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(key) = event.physical_key else {
                    return;
                };
                let down = event.state == ElementState::Pressed;
                if let Some(i) = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD]
                    .iter()
                    .position(|k| *k == key)
                {
                    self.player.keys[i] = down;
                }
                if down && !event.repeat {
                    match key {
                        KeyCode::Space => self.player.jump = true,
                        KeyCode::Escape => {
                            if self.captured {
                                self.grab(false)
                            } else {
                                events.exit()
                            }
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.frame(events) {
                    self.error = Some(e);
                    events.exit()
                }
            }
            _ => {}
        }
    }
    fn device_event(&mut self, _: &ActiveEventLoop, _: winit::event::DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (x, y) } = event {
            if self.captured {
                self.player.yaw += x as f32 * 0.0025;
                self.player.pitch = (self.player.pitch - y as f32 * 0.0025).clamp(-1.54, 1.54);
            }
        }
    }
    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw()
        }
    }
}
fn run() -> Result<(), String> {
    let smoke = std::env::args_os().any(|a| a == "--smoke-test");
    let workers = std::env::var("MRE_WORKERS")
        .ok()
        .and_then(|x| x.parse().ok())
        .unwrap_or(0);
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let result = Scene::build(workers).map(|mut scene| {
            if let Ok(name) = std::env::var("MRE_MODEL") {
                if !name.is_empty() && !smoke {
                    match material::local(&name) {
                        Ok(img) => scene.texture = Some(img),
                        Err(e) => {
                            scene.fallback = true;
                            if let Some(dir) = std::env::var_os("APPDATA") {
                                let logs = std::path::PathBuf::from(dir).join("MinecraftRust/logs");
                                let _ = std::fs::create_dir_all(&logs);
                                let _ =
                                    std::fs::write(logs.join("material-error.txt"), e.to_string());
                            }
                        }
                    }
                }
            }
            scene
        });
        let _ = send.send(result);
    });
    let now = Instant::now();
    let mut app = App {
        window: None,
        renderer: None,
        receive,
        world: None,
        player: Default::default(),
        clock: Default::default(),
        last: now,
        sample: now,
        frames: 0,
        ticks: 0,
        captured: false,
        smoke,
        passed: false,
        error: None,
    };
    EventLoop::new()
        .map_err(|e| e.to_string())?
        .run_app(&mut app)
        .map_err(|e| e.to_string())?;
    if let Some(e) = app.error {
        return Err(e);
    }
    if smoke && !app.passed {
        return Err("no rendered scene".into());
    }
    Ok(())
}
fn main() -> Result<(), String> {
    let result = run();
    if let (Err(e), Some(root)) = (&result, std::env::var_os("APPDATA")) {
        let dir = std::path::PathBuf::from(root).join("MinecraftRust/logs");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("client-error.txt"), e);
    }
    result
}
