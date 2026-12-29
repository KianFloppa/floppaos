//! A window for egui that the processor draws alone. A small window needs no graphics card, and only loading its driver takes
//! more memory than everything else in here together. Colors are mixed exactly like egui's own drawing on the graphics card does it.
use egui::{ClippedPrimitive, Color32, Context, TextureId, TextureOptions, ViewportBuilder, ViewportCommand, ViewportId, epaint::{ImageData, Mesh, Primitive, Vertex}};
use std::collections::HashMap;
use std::os::fd::AsFd;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::time::Instant;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, backend::{Backend, ObjectId}, delegate_noop, globals::{GlobalListContents, registry_queue_init}, protocol::{wl_buffer::{self, WlBuffer}, wl_registry, wl_shm::{self, WlShm}, wl_shm_pool::WlShmPool, wl_surface::WlSurface}};
use winit::{application::ApplicationHandler, event::WindowEvent, event_loop::{ActiveEventLoop, ControlFlow, EventLoop}, raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle}, window::{Window, WindowId}};

// ------------------------------------------------------------------ colors: 0xAARRGGBB, already multiplied with their alpha

const fn argb(c: Color32) -> u32 {
    let [r, g, b, a] = c.to_array();
    u32::from_be_bytes([a, r, g, b])
}

/// All four parts times `by` / 255
#[inline(always)]
fn scale(c: u32, by: u32) -> u32 {
    let half = |x: u32| {
        let x = x * by + 0x0080_0080;
        ((x + ((x >> 8) & 0x00FF_00FF)) >> 8) & 0x00FF_00FF
    };
    half(c & 0x00FF_00FF) | half((c >> 8) & 0x00FF_00FF) << 8
}

#[inline(always)]
fn times(a: u32, b: u32) -> u32 {
    if b == u32::MAX {
        return a;
    }
    // letters: the same value in all four parts
    if a == (a & 0xFF) * 0x0101_0101 {
        return scale(b, a & 0xFF);
    }
    let (a, b) = (a.to_le_bytes(), b.to_le_bytes());
    u32::from_le_bytes(std::array::from_fn(|i| ((a[i] as u32 * b[i] as u32 + 127) / 255) as u8))
}

/// `new` on top of `old`
#[inline(always)]
fn over(old: &mut u32, new: u32) {
    let a = new >> 24;
    if a == 255 {
        *old = new;
    } else if new != 0 {
        let o = scale(*old, 255 - a);
        let add = |x: u32, y: u32| {
            let s = x + y;
            let too_much = s & 0x0100_0100;
            (s | (too_much - (too_much >> 8))) & 0x00FF_00FF
        };
        *old = add(o & 0x00FF_00FF, new & 0x00FF_00FF) | add((o >> 8) & 0x00FF_00FF, (new >> 8) & 0x00FF_00FF) << 8;
    }
}

struct Picture {
    w: usize,
    h: usize,
    px: Vec<u32>,
    smooth: bool,
}

impl Picture {
    #[inline(always)]
    fn at(&self, x: i32, y: i32) -> u32 {
        self.px[y.clamp(0, self.h as i32 - 1) as usize * self.w + x.clamp(0, self.w as i32 - 1) as usize]
    }

    /// x and y count in pixels of this picture
    #[inline(always)]
    fn look(&self, x: f32, y: f32) -> u32 {
        if !self.smooth {
            return self.at(x.floor() as i32, y.floor() as i32);
        }
        let (x, y) = (((x - 0.5) * 256.0).round() as i32, ((y - 0.5) * 256.0).round() as i32);
        let (xi, yi, xf, yf) = (x >> 8, y >> 8, (x & 255) as u32, (y & 255) as u32);
        if xf | yf == 0 {
            return self.at(xi, yi);
        }
        let mix = |a: u32, b: u32, f: u32| {
            let half = |a: u32, b: u32| ((a * (256 - f) + b * f + 0x0080_0080) >> 8) & 0x00FF_00FF;
            half(a & 0x00FF_00FF, b & 0x00FF_00FF) | half((a >> 8) & 0x00FF_00FF, (b >> 8) & 0x00FF_00FF) << 8
        };
        mix(mix(self.at(xi, yi), self.at(xi + 1, yi), xf), mix(self.at(xi, yi + 1), self.at(xi + 1, yi + 1), xf), yf)
    }
}

// ------------------------------------------------------------------ the drawing

#[derive(Default)]
pub struct Painter(HashMap<TextureId, Picture>);

struct Canvas<'a> {
    px: &'a mut [u32],
    w: usize,
    /// left, top, right, bottom of what may be drawn on
    clip: [i32; 4],
}

impl Painter {
    pub fn set(&mut self, id: TextureId, d: &egui::epaint::ImageDelta) {
        let ImageData::Color(i) = &d.image;
        let [w, h] = i.resolution();
        let px = i.pixels().iter().map(|c| argb(*c));
        match (d.pos, self.0.get_mut(&id)) {
            (Some([x, y]), Some(p)) => {
                let mut px = px;
                for row in y..y + h {
                    for to in &mut p.px[row * p.w + x..row * p.w + x + w] {
                        *to = px.next().unwrap_or(0);
                    }
                }
            }
            _ => drop(self.0.insert(id, Picture { w, h, px: px.collect(), smooth: d.options.magnification == TextureOptions::LINEAR.magnification })),
        }
    }

    pub fn free(&mut self, id: TextureId) {
        self.0.remove(&id);
    }

    pub fn paint(&self, px: &mut [u32], size: [usize; 2], scale: f32, all: &[ClippedPrimitive]) {
        px.fill(0);
        for p in all {
            let Primitive::Mesh(m) = &p.primitive else { continue };
            let Some(pic) = self.0.get(&m.texture_id) else { continue };
            let at = |v: f32, max: usize| ((v * scale).round() as i32).clamp(0, max as i32);
            let r = p.clip_rect;
            let mut c = Canvas { px, w: size[0], clip: [at(r.min.x, size[0]), at(r.min.y, size[1]), at(r.max.x, size[0]), at(r.max.y, size[1])] };
            if c.clip[0] < c.clip[2] && c.clip[1] < c.clip[3] {
                c.mesh(m, pic, scale);
            }
        }
    }
}

impl Canvas<'_> {
    fn mesh(&mut self, m: &Mesh, pic: &Picture, scale: f32) {
        let v = |i: usize| m.vertices[m.indices[i] as usize];
        let mut n = 0;
        while n + 2 < m.indices.len() {
            if n + 5 < m.indices.len() {
                let (a, b, c, d) = (v(n), v(n + 1), v(n + 2), v(n + 5));
                let square = m.indices[n + 3] == m.indices[n + 2] && m.indices[n + 4] == m.indices[n + 1]
                    && a.color == b.color && a.color == c.color && a.color == d.color
                    && a.pos.y == b.pos.y && c.pos.y == d.pos.y && a.pos.x == c.pos.x && b.pos.x == d.pos.x
                    && a.uv.y == b.uv.y && c.uv.y == d.uv.y && a.uv.x == c.uv.x && b.uv.x == d.uv.x
                    && a.pos.x < b.pos.x && a.pos.y < c.pos.y;
                if square {
                    self.square(&a, &d, pic, scale);
                    n += 6;
                    continue;
                }
            }
            self.triangle([v(n), v(n + 1), v(n + 2)], pic, scale);
            n += 3;
        }
    }

    /// A letter, a picture or a plain area with straight edges
    fn square(&mut self, a: &Vertex, d: &Vertex, pic: &Picture, scale: f32) {
        let color = argb(a.color);
        let (l, t, r, b) = (a.pos.x * scale, a.pos.y * scale, d.pos.x * scale, d.pos.y * scale);
        let first = |v: f32| (v - 0.5).ceil() as i32;
        let (x0, x1) = (first(l).max(self.clip[0]), first(r).min(self.clip[2]));
        let (y0, y1) = (first(t).max(self.clip[1]), first(b).min(self.clip[3]));
        if x0 >= x1 {
            return;
        }
        let (pw, ph) = (pic.w as f32, pic.h as f32);
        let (du, dv) = ((d.uv.x - a.uv.x) * pw / (r - l), (d.uv.y - a.uv.y) * ph / (b - t));
        let (u, w) = (a.uv.x * pw + (x0 as f32 + 0.5 - l) * du, a.uv.y * ph + (y0 as f32 + 0.5 - t) * dv);
        let plain = a.uv == d.uv;
        let near = |v: f32, to: f32| (v - to).abs() < 0.004;
        // one pixel of the picture is one pixel of the screen: no mixing needed
        let exact = near(du, 1.0) && near(dv, 1.0) && near(u.fract(), 0.5) && near(w.fract(), 0.5)
            && u >= 0.0 && w >= 0.0 && u as usize + (x1 - x0) as usize <= pic.w && w as usize + (y1 - y0).max(0) as usize <= pic.h;
        for y in y0..y1 {
            let row = &mut self.px[y as usize * self.w..][x0 as usize..x1 as usize];
            if plain {
                let c = times(pic.look(u, w), color);
                if c >> 24 == 255 {
                    row.fill(c);
                } else {
                    row.iter_mut().for_each(|p| over(p, c));
                }
            } else if exact {
                let from = &pic.px[(w as usize + (y - y0) as usize) * pic.w + u as usize..];
                for (p, t) in row.iter_mut().zip(from) {
                    if *t != 0 {
                        over(p, times(*t, color));
                    }
                }
            } else {
                let v = w + (y - y0) as f32 * dv;
                for (n, p) in row.iter_mut().enumerate() {
                    over(p, times(pic.look(u + n as f32 * du, v), color));
                }
            }
        }
    }

    /// Which pixels belong to it follows the rule of the graphics cards: the middle of the pixel, and an edge that two share
    /// counts for one of them
    fn triangle(&mut self, mut t: [Vertex; 3], pic: &Picture, scale: f32) {
        let fix = |v: f32| (v * scale * 256.0).round() as i64;
        let mut p = t.map(|v| (fix(v.pos.x), fix(v.pos.y)));
        let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
        if area == 0 {
            return;
        }
        if area < 0 {
            p.swap(1, 2);
            t.swap(1, 2);
        }
        let low = p.iter().map(|p| p.1).min().unwrap_or(0);
        let high = p.iter().map(|p| p.1).max().unwrap_or(0);
        let y0 = ((low + 127).div_euclid(256) as i32).max(self.clip[1]);
        let y1 = ((high + 128).div_euclid(256) as i32 + 1).min(self.clip[3]);

        // ---- what a pixel gets
        let one_place = t[0].uv == t[1].uv && t[0].uv == t[2].uv;
        let (pw, ph) = (pic.w as f32, pic.h as f32);
        let same = t[0].color == t[1].color && t[0].color == t[2].color;
        let texel = pic.look(t[0].uv.x * pw, t[0].uv.y * ph);
        let flat = (one_place && same).then(|| times(texel, argb(t[0].color)));
        // a value that changes evenly over the triangle: at pixel (0, 0), per pixel right, per pixel down
        let q = p.map(|p| (p.0 as f32 / 256.0, p.1 as f32 / 256.0));
        let full = area.abs() as f32 / 65536.0;
        let even = |v: [f32; 3]| {
            let (a, b) = (v[1] - v[0], v[2] - v[0]);
            let dx = (a * (q[2].1 - q[0].1) - b * (q[1].1 - q[0].1)) / full;
            let dy = (b * (q[1].0 - q[0].0) - a * (q[2].0 - q[0].0)) / full;
            (v[0] + (0.5 - q[0].0) * dx + (0.5 - q[0].1) * dy, dx, dy)
        };
        let colors: [(f32, f32, f32); 4] = std::array::from_fn(|n| even(t.map(|v| argb(v.color).to_le_bytes()[n] as f32)));
        let (us, vs) = (even(t.map(|v| v.uv.x * pw)), even(t.map(|v| v.uv.y * ph)));

        for y in y0..y1 {
            // ---- from where to where
            let (mut x0, mut x1) = (self.clip[0] as i64, self.clip[2] as i64);
            for n in 0..3 {
                let (a, b) = (p[n], p[(n + 1) % 3]);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let counts = dy < 0 || dy == 0 && dx > 0;
                // inside: rest - dy * 256 * x >= 0
                let rest = dx * (y as i64 * 256 + 128 - a.1) - dy * (128 - a.0) - i64::from(!counts);
                match dy.signum() {
                    -1 => x0 = x0.max((-rest).div_euclid(-dy * 256) + i64::from((-rest).rem_euclid(-dy * 256) != 0)),
                    1 => x1 = x1.min(rest.div_euclid(dy * 256) + 1),
                    _ if rest < 0 => x1 = x0,
                    _ => {}
                }
            }
            if x0 >= x1 {
                continue;
            }
            let row = &mut self.px[y as usize * self.w..][x0 as usize..x1 as usize];
            match flat {
                Some(c) if c >> 24 == 255 => row.fill(c),
                Some(c) => row.iter_mut().for_each(|p| over(p, c)),
                None => {
                    for (n, p) in row.iter_mut().enumerate() {
                        let (x, y) = ((x0 + n as i64) as f32, y as f32);
                        let v = |e: (f32, f32, f32)| e.0 + e.1 * x + e.2 * y;
                        let c = u32::from_le_bytes(colors.map(|e| (v(e) + 0.5).clamp(0.0, 255.0) as u8));
                        let t = if one_place { texel } else { pic.look(v(us), v(vs)) };
                        over(p, times(c, t));
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ onto the screen: memory shared with the desktop

struct Nothing;
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Nothing {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlBuffer, Arc<AtomicBool>> for Nothing {
    fn event(_: &mut Self, _: &WlBuffer, e: wl_buffer::Event, free: &Arc<AtomicBool>, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = e {
            free.store(true, Ordering::Release);
        }
    }
}
delegate_noop!(Nothing: ignore WlShm);
delegate_noop!(Nothing: ignore WlShmPool);

struct Sheet {
    map: memmap2::MmapMut,
    buffer: WlBuffer,
    free: Arc<AtomicBool>,
}

struct Screen {
    sheets: Vec<Sheet>,
    size: [usize; 2],
    surface: WlSurface,
    shm: WlShm,
    queue: EventQueue<Nothing>,
    // last: everything above belongs to it
    _to: Connection,
}

type Error = Box<dyn std::error::Error>;

impl Screen {
    fn new(w: &Window) -> Result<Self, Error> {
        let (RawDisplayHandle::Wayland(d), RawWindowHandle::Wayland(s)) = (w.display_handle()?.as_raw(), w.window_handle()?.as_raw()) else { return Err("only for Wayland".into()) };
        // both live as long as the window, and the window lives longer than this
        let to = Connection::from_backend(unsafe { Backend::from_foreign_display(d.display.as_ptr().cast()) });
        let surface = WlSurface::from_id(&to, unsafe { ObjectId::from_ptr(WlSurface::interface(), s.surface.as_ptr().cast()) }?)?;
        let (globals, queue) = registry_queue_init::<Nothing>(&to)?;
        let shm = globals.bind(&queue.handle(), 1..=1, ())?;
        Ok(Screen { sheets: Vec::new(), size: [0, 0], surface, shm, queue, _to: to })
    }

    fn show(&mut self, w: &Window, size: [usize; 2], draw: impl FnOnce(&mut [u32])) -> Result<(), Error> {
        self.queue.dispatch_pending(&mut Nothing)?;
        if self.size != size {
            self.sheets.drain(..).for_each(|s| s.buffer.destroy());
            self.size = size;
        }
        // the desktop may still read the last one
        let n = match self.sheets.iter().position(|s| s.free.load(Ordering::Acquire)) {
            Some(n) => n,
            None => {
                let bytes = size[0] * size[1] * 4;
                let file = std::fs::File::from(rustix::fs::memfd_create("window", rustix::fs::MemfdFlags::CLOEXEC)?);
                file.set_len(bytes as u64)?;
                let map = unsafe { memmap2::MmapMut::map_mut(&file)? };
                let to = self.queue.handle();
                let pool = self.shm.create_pool(file.as_fd(), bytes as i32, &to, ());
                let free = Arc::new(AtomicBool::new(true));
                let buffer = pool.create_buffer(0, size[0] as i32, size[1] as i32, size[0] as i32 * 4, wl_shm::Format::Argb8888, &to, free.clone());
                pool.destroy();
                self.sheets.push(Sheet { map, buffer, free });
                self.sheets.len() - 1
            }
        };
        let s = &mut self.sheets[n];
        // whole pages are always aligned for this
        let (_, px, _) = unsafe { s.map.align_to_mut::<u32>() };
        draw(px);
        s.free.store(false, Ordering::Release);
        self.surface.attach(Some(&s.buffer), 0, 0);
        self.surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
        w.pre_present_notify();
        self.surface.commit();
        self.queue.flush()?;
        Ok(())
    }
}

// ------------------------------------------------------------------ the window

pub trait App {
    fn ui(&mut self, ui: &mut egui::Ui);
}

struct Open {
    painter: Painter,
    screen: Screen,
    input: egui_winit::State,
    // after the screen, which draws on it
    window: Window,
}

struct Run<A, F> {
    ctx: Context,
    how: ViewportBuilder,
    make: Option<F>,
    app: Option<A>,
    open: Option<Open>,
    next: Option<Instant>,
    failed: Option<Error>,
}

impl<A: App, F: FnOnce(&Context) -> A> Run<A, F> {
    fn start(&mut self, el: &ActiveEventLoop) -> Result<(), Error> {
        let window = egui_winit::create_window(&self.ctx, el, &self.how)?;
        let screen = Screen::new(&window)?;
        let input = egui_winit::State::new(self.ctx.clone(), ViewportId::ROOT, el, Some(window.scale_factor() as f32), window.theme(), Some(4096));
        self.app = self.make.take().map(|m| m(&self.ctx));
        window.request_redraw();
        self.open = Some(Open { painter: Painter::default(), screen, input, window });
        Ok(())
    }

    fn draw(&mut self, el: &ActiveEventLoop) -> Result<(), Error> {
        let (Some(o), Some(app)) = (&mut self.open, &mut self.app) else { return Ok(()) };
        let size: [u32; 2] = o.window.inner_size().into();
        let size = size.map(|n| n.max(1) as usize);
        let now = o.input.take_egui_input(&o.window);
        let mut out = self.ctx.run_ui(now, |ui| app.ui(ui));
        o.input.handle_platform_output(&o.window, out.platform_output);
        for (id, all) in out.textures_delta.set.drain() {
            all.iter().for_each(|d| o.painter.set(id, d));
        }
        let v = out.viewport_output.remove(&ViewportId::ROOT);
        let old: Vec<_> = out.textures_delta.free.drain().collect();
        if v.as_ref().is_some_and(|v| v.commands.iter().any(|c| matches!(c, ViewportCommand::Close))) {
            el.exit();
            return Ok(());
        }
        let all = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        o.screen.show(&o.window, size, |px| o.painter.paint(px, size, out.pixels_per_point, &all))?;
        old.into_iter().for_each(|id| o.painter.free(id));
        // when it wants to be drawn again without a key or the mouse (the blinking cursor)
        self.next = v.and_then(|v| Instant::now().checked_add(v.repaint_delay)).filter(|t| t.duration_since(Instant::now()).as_secs() < 3600);
        if self.next.is_some_and(|t| t <= Instant::now()) {
            self.next = None;
            o.window.request_redraw();
        }
        Ok(())
    }

    fn check(&mut self, el: &ActiveEventLoop, r: Result<(), Error>) {
        if let Err(e) = r {
            self.failed = Some(e);
            el.exit();
        }
    }
}

impl<A: App, F: FnOnce(&Context) -> A> ApplicationHandler for Run<A, F> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.open.is_none() {
            let r = self.start(el);
            self.check(el, r);
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match &e {
            WindowEvent::RedrawRequested => {
                let r = self.draw(el);
                return self.check(el, r);
            }
            WindowEvent::CloseRequested | WindowEvent::Destroyed => return el.exit(),
            _ => {}
        }
        if let Some(o) = &mut self.open && o.input.on_window_event(&o.window, &e).repaint {
            o.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.next.is_some_and(|t| t <= Instant::now()) {
            self.next = None;
            if let Some(o) = &self.open {
                o.window.request_redraw();
            }
        }
        el.set_control_flow(self.next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

/// Opens the window and stays until it is closed
pub fn run<A: App>(how: ViewportBuilder, make: impl FnOnce(&Context) -> A) -> Result<(), Error> {
    let mut r = Run { ctx: Context::default(), how, make: Some(make), app: None, open: None, next: None, failed: None };
    EventLoop::new()?.run_app(&mut r)?;
    r.failed.map_or(Ok(()), Err)
}

/// One picture of it without any window, for the tests
#[cfg(test)]
pub fn picture<A: App>(size: [usize; 2], scale: f32, make: impl FnOnce(&Context) -> A, frames: usize) -> Vec<u32> {
    let ctx = Context::default();
    let mut app = make(&ctx);
    let mut painter = Painter::default();
    let mut px = vec![0; size[0] * size[1]];
    for _ in 0..frames {
        let mut now = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32, size[1] as f32) / scale)), focused: true, ..Default::default() };
        now.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let mut out = ctx.run_ui(now, |ui| app.ui(ui));
        out.textures_delta.set.drain().for_each(|(id, all)| all.iter().for_each(|d| painter.set(id, d)));
        out.textures_delta.free.drain().for_each(|id| painter.free(id));
        let t = Instant::now();
        let all = ctx.tessellate(out.shapes, out.pixels_per_point);
        let between = t.elapsed();
        painter.paint(&mut px, size, out.pixels_per_point, &all);
        eprintln!("triangles {between:?}, drawing {:?}", t.elapsed() - between);
    }
    px
}
