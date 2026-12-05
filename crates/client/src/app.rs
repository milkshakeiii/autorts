//! The game window: a fixed 24-tick loop, input, and presenting the framebuffer.
//!
//! For now (stage 2) it runs the movement demo: groups of both factions crossing
//! the map, drawn as debug circles.
//!
//! Keys: the arrow keys scroll, F11 switches between fullscreen and a window, Esc quits.
//! The pointer scrolls at the screen's edges, and a click or drag on the minimap moves
//! the camera there.

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use autorts_sim::rng::Rng;
use autorts_sim::scenario::{DemoGroup, demo_wander};
use autorts_sim::world::World;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CustomCursor, Fullscreen, Window, WindowId};

use crate::cursor::arrow_rgba;
use crate::palette::Palette;
use crate::present::{FB_H, FB_W, Framebuffer, Placement, present};
use crate::view::{Camera, EDGE, SCROLL_PER_TICK, draw_frame, minimap_to_world};

/// Simulation and drawing ticks per second.
pub const TICKS_PER_SECOND: u32 = 24;

/// Held keys and the pointer, latched between ticks.
#[derive(Default)]
struct Input {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    /// The pointer's position in window pixels, while it's inside the window.
    pointer: Option<PhysicalPosition<f64>>,
    mouse_down: bool,
    /// A press since the last tick, so quick clicks between ticks aren't lost.
    clicked: bool,
}

struct Gfx {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    cursor_scale: usize,
}

pub struct App {
    world: World,
    groups: Vec<DemoGroup>,
    rng: Rng,
    cam: Camera,
    pal: Palette,
    fb: Framebuffer,
    input: Input,
    gfx: Option<Gfx>,
    next_tick: Instant,
    tick: Duration,
    focused: bool,
}

impl App {
    pub fn new(world: World, groups: Vec<DemoGroup>) -> App {
        let cam = Camera::at_start(&world.map, 1);
        App {
            world,
            groups,
            rng: Rng::new(7),
            cam,
            pal: Palette::debug(),
            fb: Framebuffer::new(),
            input: Input::default(),
            gfx: None,
            next_tick: Instant::now(),
            tick: Duration::from_nanos(1_000_000_000 / TICKS_PER_SECOND as u64),
            focused: true,
        }
    }

    /// Runs the window until it's closed.
    pub fn run(world: World, groups: Vec<DemoGroup>) -> Result<(), Box<dyn std::error::Error>> {
        let event_loop = EventLoop::new()?;
        let mut app = App::new(world, groups);
        event_loop.run_app(&mut app)?;
        Ok(())
    }

    fn placement(&self) -> Option<Placement> {
        let g = self.gfx.as_ref()?;
        let s = g.window.inner_size();
        Some(Placement::fit(s.width as usize, s.height as usize))
    }

    /// The logical pixel under the pointer, if the pointer is in the window. Some
    /// systems report positions outside the window; those don't count.
    fn pointer_logical(&self) -> Option<(i32, i32)> {
        let p = self.input.pointer?;
        let size = self.gfx.as_ref()?.window.inner_size();
        if p.x < 0.0 || p.y < 0.0 || p.x >= size.width as f64 || p.y >= size.height as f64 {
            return None;
        }
        Some(self.placement()?.to_logical(p.x, p.y))
    }

    /// One fixed tick: the world, scrolling and minimap clicks.
    fn update(&mut self) {
        demo_wander(&mut self.world, &self.groups, &mut self.rng);
        self.world.step();
        let mut dx = 0;
        let mut dy = 0;
        if self.input.left { dx -= SCROLL_PER_TICK; }
        if self.input.right { dx += SCROLL_PER_TICK; }
        if self.input.up { dy -= SCROLL_PER_TICK; }
        if self.input.down { dy += SCROLL_PER_TICK; }
        let pointer = self.pointer_logical();
        if let (Some((lx, ly)), true) = (pointer, self.focused) {
            if (self.input.mouse_down || self.input.clicked)
                && let Some((wx, wy)) = minimap_to_world(&self.world.map, lx, ly)
            {
                self.cam.center_on(wx, wy, &self.world.map);
            }
            // Edge scrolling. The black bars count as beyond the edge.
            if lx < EDGE { dx -= SCROLL_PER_TICK; }
            if lx >= FB_W as i32 - EDGE { dx += SCROLL_PER_TICK; }
            if ly < EDGE { dy -= SCROLL_PER_TICK; }
            if ly >= FB_H as i32 - EDGE { dy += SCROLL_PER_TICK; }
        }
        self.input.clicked = false;
        self.cam.scroll(dx.clamp(-SCROLL_PER_TICK, SCROLL_PER_TICK), dy.clamp(-SCROLL_PER_TICK, SCROLL_PER_TICK), &self.world.map);
    }

    fn redraw(&mut self) {
        draw_frame(&mut self.fb, &self.world, self.cam);
        let Some(g) = self.gfx.as_mut() else { return };
        let size = g.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
        if g.surface.resize(w, h).is_err() {
            return;
        }
        if let Ok(mut buffer) = g.surface.buffer_mut() {
            present(&self.fb, &self.pal, &mut buffer, size.width as usize, size.height as usize);
            let _ = buffer.present();
        }
    }

    /// Rebuilds the hardware cursor whenever the scale changes.
    fn update_cursor(&mut self, el: &ActiveEventLoop) {
        let Some(p) = self.placement() else { return };
        let Some(g) = self.gfx.as_mut() else { return };
        if g.cursor_scale == p.n {
            return;
        }
        let (rgba, w, h) = arrow_rgba(p.n, &self.pal);
        if let Ok(src) = CustomCursor::from_rgba(rgba, w as u16, h as u16, 0, 0) {
            g.window.set_cursor(el.create_custom_cursor(src));
            g.cursor_scale = p.n;
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        // Borderless fullscreen by default: a maximized window loses height to the
        // title bar and taskbar, which drops a 1080p screen from 2× to 1×.
        // In a window (F11), the size is the largest whole-number scale that fits on
        // the monitor with room for the title bar and taskbar.
        let n = el
            .primary_monitor()
            .map(|m| {
                let s = m.size();
                ((s.width as usize).saturating_sub(100) / FB_W).min((s.height as usize).saturating_sub(140) / FB_H).max(1)
            })
            .unwrap_or(1);
        let attrs = Window::default_attributes()
            .with_title("Auto-RTS")
            .with_inner_size(winit::dpi::PhysicalSize::new((FB_W * n) as u32, (FB_H * n) as u32))
            .with_fullscreen(Some(Fullscreen::Borderless(None)));
        let window = Rc::new(el.create_window(attrs).expect("create the window"));
        let context = softbuffer::Context::new(window.clone()).expect("create the drawing context");
        let surface = softbuffer::Surface::new(&context, window.clone()).expect("create the drawing surface");
        self.gfx = Some(Gfx { window, surface, cursor_scale: 0 });
        self.update_cursor(el);
        self.next_tick = Instant::now();
        el.set_control_flow(ControlFlow::WaitUntil(self.next_tick));
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.update_cursor(el);
                if let Some(g) = &self.gfx {
                    g.window.request_redraw();
                }
            }
            WindowEvent::Focused(f) => {
                self.focused = f;
                if !f {
                    self.input = Input::default();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let down = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(code) = event.physical_key {
                    match code {
                        KeyCode::ArrowLeft => self.input.left = down,
                        KeyCode::ArrowRight => self.input.right = down,
                        KeyCode::ArrowUp => self.input.up = down,
                        KeyCode::ArrowDown => self.input.down = down,
                        KeyCode::Escape if down => el.exit(),
                        KeyCode::F11 if down && !event.repeat => {
                            if let Some(g) = &self.gfx {
                                let full = g.window.fullscreen().is_some();
                                g.window.set_fullscreen(if full { None } else { Some(Fullscreen::Borderless(None)) });
                            }
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => self.input.pointer = Some(position),
            WindowEvent::CursorLeft { .. } => self.input.pointer = None,
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                self.input.mouse_down = state == ElementState::Pressed;
                if self.input.mouse_down {
                    self.input.clicked = true;
                }
            }
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_tick {
            // Catch up at most a few ticks after a stall, rather than racing.
            let mut steps = 0;
            while now >= self.next_tick && steps < 4 {
                self.update();
                self.next_tick += self.tick;
                steps += 1;
            }
            if now >= self.next_tick {
                self.next_tick = now + self.tick;
            }
            if let Some(g) = &self.gfx {
                g.window.request_redraw();
            }
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.next_tick));
    }
}
