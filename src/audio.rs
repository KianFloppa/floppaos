//! The way to the sound card. The window only sends messages; nothing waits for anything there.

use crate::engine::{Engine, Mode, Samples};
use crate::song::Song;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, mpsc};

pub enum Say { Song(Arc<Song>), Samples(Arc<Samples>), Play(bool), Mode(Mode), Seek(f64), Click(bool), Press(usize, u8, f32), LetGo(usize, u8) }

/// What the window reads while it plays
pub struct Now { at: AtomicU64, peaks: Vec<[AtomicU32; 2]> }
impl Now {
    pub fn at(&self) -> f64 { f64::from_bits(self.at.load(Relaxed)) }
    /// the loudest since the last time
    pub fn peak(&self, i: usize) -> [f32; 2] { self.peaks.get(i).map_or([0.0; 2], |p| [0, 1].map(|s| f32::from_bits(p[s].swap(0, Relaxed)))) }
}

pub struct Audio { say: mpsc::Sender<Say>, pub now: Arc<Now>, _stream: Option<cpal::Stream>, pub problem: String }

impl Audio {
    pub fn new(song: Arc<Song>) -> Audio {
        let (say, hear) = mpsc::channel();
        let now = Arc::new(Now { at: AtomicU64::new(0), peaks: (0..64).map(|_| [AtomicU32::new(0), AtomicU32::new(0)]).collect() });
        let (stream, problem) = match open(song, hear, now.clone()) { Ok(s) => (Some(s), String::new()), Err(e) => (None, format!("No sound: {e}")) };
        Audio { say, now, _stream: stream, problem }
    }
    /// Without a sound card, for pictures and tests
    pub fn silent() -> Audio {
        Audio { say: mpsc::channel().0, now: Arc::new(Now { at: AtomicU64::new(0), peaks: (0..64).map(|_| [AtomicU32::new(0), AtomicU32::new(0)]).collect() }), _stream: None, problem: String::new() }
    }
    pub fn say(&self, s: Say) { let _ = self.say.send(s); }
}

fn open(song: Arc<Song>, hear: mpsc::Receiver<Say>, now: Arc<Now>) -> Result<cpal::Stream, String> {
    let d = cpal::default_host().default_output_device().ok_or("no sound card was found")?;
    let c = d.default_output_config().map_err(|e| e.to_string())?;
    let (many, rate) = (c.channels() as usize, c.sample_rate().0);
    let mut config: cpal::StreamConfig = c.config();
    // 10 milliseconds, so a key sounds when it is pressed
    if let cpal::SupportedBufferSize::Range { min, max } = c.buffer_size() { config.buffer_size = cpal::BufferSize::Fixed((rate / 100).clamp(*min, *max)) }
    // songs that are no longer needed are thrown away over there, not in here
    let (old, bin) = mpsc::channel::<Arc<Song>>();
    std::thread::spawn(move || for s in bin { drop(s) });
    let mut core = Core { e: Engine::new(song, Default::default(), rate as f32), buf: Vec::with_capacity(8192), hear, now, old };
    let wrong = |e| eprintln!("sound: {e}");
    macro_rules! stream { ($t:ty, $f:expr, $c:expr) => { d.build_output_stream($c, move |o: &mut [$t], _: &_| { let b = core.fill(o.len() / many); for (o, s) in o.chunks_mut(many).zip(b) { for (i, x) in o.iter_mut().enumerate() { *x = if many == 1 { $f((s[0] + s[1]) * 0.5) } else if i < 2 { $f(s[i]) } else { $f(0.0) } } } }, wrong, None) } }
    let s = match c.sample_format() {
        cpal::SampleFormat::F32 => stream!(f32, |x: f32| x, &config),
        cpal::SampleFormat::I16 => stream!(i16, |x: f32| (x * 32767.0) as i16, &config),
        cpal::SampleFormat::I32 => stream!(i32, |x: f32| (x as f64 * 2_147_483_647.0) as i32, &config),
        f => return Err(format!("the sound card wants {f}")),
    }.map_err(|e| e.to_string())?;
    s.play().map_err(|e| e.to_string())?;
    Ok(s)
}

struct Core { e: Engine, buf: Vec<[f32; 2]>, hear: mpsc::Receiver<Say>, now: Arc<Now>, old: mpsc::Sender<Arc<Song>> }
impl Core {
    fn fill(&mut self, frames: usize) -> &[[f32; 2]] {
        let e = &mut self.e;
        while let Ok(s) = self.hear.try_recv() {
            match s {
                Say::Song(s) => { let _ = self.old.send(e.song.clone()); e.set(s) }
                Say::Samples(s) => e.samples = s,
                Say::Play(p) => { if !p { e.hush() } e.playing = p }
                Say::Mode(m) => { if e.mode != m { e.mode = m; e.seek(0.0) } }
                Say::Seek(t) => e.seek(t),
                Say::Click(c) => e.click = c,
                Say::Press(c, k, l) => e.press(c, k, l),
                Say::LetGo(c, k) => e.let_go(c, k),
            }
        }
        self.buf.clear();
        self.buf.resize(frames, [0.0; 2]);
        e.render(&mut self.buf);
        self.now.at.store(e.at.to_bits(), Relaxed);
        for (p, n) in e.peaks.iter_mut().zip(&self.now.peaks) { for s in 0..2 { if p[s] > f32::from_bits(n[s].load(Relaxed)) { n[s].store(p[s].to_bits(), Relaxed) } p[s] = 0.0 } }
        &self.buf
    }
}
