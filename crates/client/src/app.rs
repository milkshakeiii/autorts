//! The game window: a fixed 24-tick loop, input, and presenting the framebuffer.
//!
//! It runs a scene (see `scene`): by default the start screen, then matches.
//!
//! Keys: the arrow keys scroll, F11 (or Control, Cmd and F, as on a Mac, where F11 is the
//! system's) switches between fullscreen and a window. Esc
//! quits from the start screen, a replay or a demo; in a match it cancels, or
//! leaves the match.
//! The pointer scrolls at the screen's edges, and a click or drag on the minimap moves
//! the camera there. In the sprite demo, a left-click or drag on the map selects, a
//! right-click moves, F has the selected units attack, D attack in melee, S make their
//! special, and G work until moved.

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CustomCursor, Fullscreen, Window, WindowId};

use crate::cursor::arrow_rgba;
use crate::palette::Palette;
use crate::present::{FB_H, FB_W, Framebuffer, Placement, present};
use crate::scene::Scene;
use crate::view::{Camera, EDGE, SCROLL_PER_TICK, VIEW_H, VIEW_W, minimap_to_world};
use crate::palette;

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
    /// Where a left-button drag on the map started, in world pixels.
    drag: Option<(i32, i32)>,
}

struct Gfx {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    cursor_scale: usize,
}

pub struct App {
    scene: Scene,
    cam: Camera,
    pal: Palette,
    fb: Framebuffer,
    input: Input,
    gfx: Option<Gfx>,
    next_tick: Instant,
    tick: Duration,
    focused: bool,
    /// Control and Cmd are both held.
    ctrl_cmd: bool,
    /// The scene has been closed: saved what it had to.
    closed: bool,
}

impl App {
    pub fn new(scene: Scene) -> App {
        let cam = scene.start_camera();
        let pal = scene.palette();
        App {
            scene,
            cam,
            pal,
            fb: Framebuffer::new(),
            input: Input::default(),
            gfx: None,
            next_tick: Instant::now(),
            tick: Duration::from_nanos(1_000_000_000 / TICKS_PER_SECOND as u64),
            focused: true,
            ctrl_cmd: false,
            closed: false,
        }
    }

    /// The program is ending: the scene saves what it has to, once.
    fn close(&mut self) {
        if !self.closed {
            self.closed = true;
            self.scene.close();
        }
    }

    fn switch_fullscreen(&self) {
        if let Some(g) = &self.gfx {
            let full = g.window.fullscreen().is_some();
            g.window.set_fullscreen(if full { None } else { Some(Fullscreen::Borderless(None)) });
        }
    }

    /// Runs the window until it's closed.
    pub fn run(scene: Scene) -> Result<(), Box<dyn std::error::Error>> {
        let event_loop = EventLoop::new()?;
        let mut app = App::new(scene);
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

    /// The world pixel under the pointer, if the pointer is over the map view.
    fn pointer_world(&self) -> Option<(i32, i32)> {
        let (lx, ly) = self.pointer_logical()?;
        ((0..VIEW_W).contains(&lx) && (0..VIEW_H).contains(&ly)).then_some((lx + self.cam.x, ly + self.cam.y))
    }

    /// A mouse button pressed or released, for the scenes that take orders.
    fn mouse(&mut self, button: MouseButton, pressed: bool) {
        let (pointer, cam) = (self.pointer_logical(), self.cam);
        if let Some(ed) = self.scene.editor_mut() {
            // A button let go outside the window ends a drag where the pointer left.
            let l = match (pointer, pressed) {
                (Some(l), _) => l,
                (None, false) => ed.last_pointer(),
                (None, true) => return,
            };
            match (button, pressed) {
                (MouseButton::Left, true) => ed.left_down(l),
                (MouseButton::Left, false) => ed.left_up(l),
                (MouseButton::Right, true) => ed.right_down(l),
                (MouseButton::Right, false) => ed.right_up(l),
                _ => {}
            }
            return;
        }
        if let Some(play) = self.scene.play_mut() {
            let Some(l) = pointer else { return };
            match (button, pressed) {
                (MouseButton::Left, true) => {
                    play.left_down(l, cam);
                }
                (MouseButton::Left, false) => play.left_up(l, cam),
                // (Under manual control, a campaign's hero and fliers, a right click on
                // the map orders the selected units there.)
                (MouseButton::Right, true) if play.manual && (crate::play::BAR_H..VIEW_H).contains(&l.1) => play.order_at(l, cam),
                (MouseButton::Right, true) => play.right_down(),
                _ => {}
            }
            return;
        }
        if self.scene.is_screen() {
            if let (Some(l), MouseButton::Left, true) = (pointer, button, pressed) {
                self.scene.screen_click(l);
            }
            return;
        }
        if !self.scene.takes_orders() {
            return;
        }
        match (button, pressed) {
            (MouseButton::Left, true) => self.input.drag = self.pointer_world(),
            (MouseButton::Left, false) => {
                let Some((x0, y0)) = self.input.drag.take() else { return };
                // Released off the map: end the box at the view's edge.
                let (x1, y1) = match self.pointer_logical() {
                    Some((lx, ly)) => (lx.clamp(0, VIEW_W - 1) + self.cam.x, ly.clamp(0, VIEW_H - 1) + self.cam.y),
                    None => (x0, y0),
                };
                if (x1 - x0).abs() < 4 && (y1 - y0).abs() < 4 {
                    self.scene.click(x0, y0);
                } else {
                    self.scene.select_box(x0, y0, x1, y1);
                }
            }
            (MouseButton::Right, true) => {
                if let Some((x, y)) = self.pointer_world() {
                    self.scene.command(x, y);
                }
            }
            _ => {}
        }
    }

    /// The window's title: the game, and the mode it's in.
    fn title(&self) -> String {
        self.scene.mode().map_or("Auto-RTS".into(), |m| format!("Auto-RTS: {}", m.title().to_lowercase()))
    }

    /// One fixed tick: the world, scrolling and minimap clicks.
    fn update(&mut self) {
        let pointer = self.pointer_logical();
        self.scene.hover(pointer);
        let dragging = self.scene.play_mut().is_some_and(|p| p.dragging());
        if self.scene.step() {
            // On to another screen or match: the camera starts over.
            self.cam = self.scene.start_camera();
            self.input.drag = None;
            if let Some(g) = &self.gfx {
                g.window.set_title(&self.title());
            }
        }
        // The army-building screen's canvas moves with the arrow keys, or W A S D.
        if let Some(ed) = self.scene.editor_mut() {
            let k = |b: bool| b as i32;
            ed.pan_by((k(self.input.right) - k(self.input.left)) * SCROLL_PER_TICK, (k(self.input.down) - k(self.input.up)) * SCROLL_PER_TICK);
        }
        let look = self.scene.play_mut().and_then(|p| p.look_at.take());
        let Some(world) = self.scene.world() else {
            self.input.clicked = false;
            return;
        };
        let map = &world.map;
        if let Some((x, y)) = look {
            self.cam.center_on(x, y, map);
        }
        let mut dx = 0;
        let mut dy = 0;
        if self.input.left { dx -= SCROLL_PER_TICK; }
        if self.input.right { dx += SCROLL_PER_TICK; }
        if self.input.up { dy -= SCROLL_PER_TICK; }
        if self.input.down { dy += SCROLL_PER_TICK; }
        let pointer = self.pointer_logical();
        if let (Some((lx, ly)), true) = (pointer, self.focused) {
            if (self.input.mouse_down || self.input.clicked)
                && self.input.drag.is_none()
                && !dragging
                && let Some((wx, wy)) = minimap_to_world(map, lx, ly)
            {
                self.cam.center_on(wx, wy, map);
            }
            // Edge scrolling. The black bars count as beyond the edge.
            if lx < EDGE { dx -= SCROLL_PER_TICK; }
            if lx >= FB_W as i32 - EDGE { dx += SCROLL_PER_TICK; }
            if ly < EDGE { dy -= SCROLL_PER_TICK; }
            if ly >= FB_H as i32 - EDGE { dy += SCROLL_PER_TICK; }
        }
        self.input.clicked = false;
        self.cam.scroll(dx.clamp(-SCROLL_PER_TICK, SCROLL_PER_TICK), dy.clamp(-SCROLL_PER_TICK, SCROLL_PER_TICK), map);
    }

    fn redraw(&mut self) {
        self.scene.draw(&mut self.fb, self.cam);
        // Colors chosen since the last frame show in this one.
        self.pal = self.scene.palette();
        // The selection box being dragged, clipped to the map view.
        if let (Some((x0, y0)), Some((lx, ly))) = (self.input.drag, self.pointer_logical()) {
            let (ax, ay) = (x0 - self.cam.x, y0 - self.cam.y);
            let (bx, by) = (lx.clamp(0, VIEW_W - 1), ly.clamp(0, VIEW_H - 1));
            let (l, t, r, b) = (ax.min(bx), ay.min(by).max(0), ax.max(bx), ay.max(by).min(VIEW_H - 1));
            if r > l && b > t {
                self.fb.rect_outline(l, t, r - l + 1, b - t + 1, palette::SELECT);
            }
        }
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
        // (A Mac takes a cursor's size in points, each as many pixels as the screen's scale.)
        let points = if cfg!(target_os = "macos") { g.window.scale_factor() } else { 1.0 };
        let n = (p.scale() / points).round().max(1.0) as usize;
        if g.cursor_scale == n {
            return;
        }
        let (rgba, w, h) = arrow_rgba(n, &self.pal);
        if let Ok(src) = CustomCursor::from_rgba(rgba, w as u16, h as u16, 0, 0) {
            g.window.set_cursor(el.create_custom_cursor(src));
            g.cursor_scale = n;
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        // Borderless fullscreen by default: a maximized window loses height to the
        // title bar and taskbar, which takes a 1080p screen off its exact 2×.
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
            .with_title(self.title())
            .with_inner_size(winit::dpi::PhysicalSize::new((FB_W * n) as u32, (FB_H * n) as u32))
            .with_fullscreen(Some(Fullscreen::Borderless(None)));
        // (Without the menu bar coming down over the match as the pointer scrolls it up.)
        #[cfg(target_os = "macos")]
        let attrs = winit::platform::macos::WindowAttributesExtMacOS::with_borderless_game(attrs, true);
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
            WindowEvent::ModifiersChanged(m) => {
                let st = m.state();
                self.ctrl_cmd = st.control_key() && st.super_key();
                // Cmd counts as Ctrl on a Mac.
                self.scene.set_modifiers(st.shift_key(), st.control_key() || st.super_key());
            }
            WindowEvent::CloseRequested => {
                self.close();
                el.exit();
            }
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
                    use crate::play::Key;
                    if code == KeyCode::KeyF && self.ctrl_cmd {
                        if down && !event.repeat {
                            self.switch_fullscreen();
                        }
                        return;
                    }
                    // Typing: the notes after a match take what's typed, with
                    // Backspace and Enter, and repeats.
                    if down && self.scene.takes_text() {
                        let key = match code {
                            KeyCode::Backspace => Some(Key::Backspace),
                            KeyCode::Enter | KeyCode::NumpadEnter => Some(Key::Enter),
                            KeyCode::Escape => Some(Key::Cancel),
                            _ => None,
                        };
                        match (key, event.text.as_ref()) {
                            (Some(k), _) => {
                                self.scene.key(k);
                            }
                            (None, Some(t)) => {
                                self.scene.type_text(t);
                            }
                            _ => {}
                        }
                        if !matches!(code, KeyCode::F11) {
                            return;
                        }
                    }
                    // A match, a replay or a screen takes its keys first.
                    if down {
                        let key = match code {
                            KeyCode::Space | KeyCode::Pause => Some(Key::Pause),
                            KeyCode::Minus | KeyCode::NumpadSubtract => Some(Key::Slower),
                            KeyCode::Equal | KeyCode::NumpadAdd => Some(Key::Faster),
                            KeyCode::Escape => Some(Key::Cancel),
                            KeyCode::Tab => Some(Key::EnemyUnits),
                            KeyCode::Enter | KeyCode::NumpadEnter => Some(Key::Enter),
                            KeyCode::Delete | KeyCode::Backspace => Some(Key::Delete),
                            _ => {
                                let name = format!("{code:?}");
                                name.strip_prefix("Key").and_then(|c| c.chars().next()).filter(|_| name.len() == 4).map(Key::Letter)
                            }
                        };
                        let key = key.or(match code {
                            KeyCode::Digit1 | KeyCode::Numpad1 => Some(Key::Group(1)),
                            KeyCode::Digit2 | KeyCode::Numpad2 => Some(Key::Group(2)),
                            KeyCode::Digit3 | KeyCode::Numpad3 => Some(Key::Group(3)),
                            KeyCode::Digit4 | KeyCode::Numpad4 => Some(Key::Group(4)),
                            KeyCode::Digit5 | KeyCode::Numpad5 => Some(Key::Group(5)),
                            KeyCode::Digit6 | KeyCode::Numpad6 => Some(Key::Group(6)),
                            KeyCode::Digit7 | KeyCode::Numpad7 => Some(Key::Group(7)),
                            KeyCode::Digit8 | KeyCode::Numpad8 => Some(Key::Group(8)),
                            KeyCode::Digit9 | KeyCode::Numpad9 => Some(Key::Group(9)),
                            KeyCode::Digit0 | KeyCode::Numpad0 => Some(Key::Group(0)),
                            _ => None,
                        });
                        if let Some(k) = key
                            && !event.repeat
                            && self.scene.key(k)
                        {
                            return;
                        }
                    }
                    match code {
                        // The arrows, or W A S D, scroll.
                        KeyCode::ArrowLeft | KeyCode::KeyA => self.input.left = down,
                        KeyCode::ArrowRight | KeyCode::KeyD => self.input.right = down,
                        KeyCode::ArrowUp | KeyCode::KeyW => self.input.up = down,
                        KeyCode::ArrowDown | KeyCode::KeyS => self.input.down = down,
                        KeyCode::Escape if down => el.exit(),
                        KeyCode::F11 if down && !event.repeat => self.switch_fullscreen(),
                        _ => {}
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => self.input.pointer = Some(position),
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y as f64,
                    winit::event::MouseScrollDelta::PixelDelta(p) => p.y / 30.0,
                };
                if let Some(ed) = self.scene.editor_mut() {
                    ed.wheel(lines);
                }
            }
            WindowEvent::CursorLeft { .. } => self.input.pointer = None,
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                if button == MouseButton::Left {
                    self.input.mouse_down = pressed;
                    if pressed {
                        self.input.clicked = true;
                    }
                }
                self.mouse(button, pressed);
            }
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
    }

    /// However it was asked to: Cmd+Q on a Mac doesn't close the window first.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.close();
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.scene.wants_quit() {
            el.exit();
            return;
        }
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
