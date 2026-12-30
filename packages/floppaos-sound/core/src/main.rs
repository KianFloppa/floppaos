// SPDX-License-Identifier: GPL-3.0-or-later
//! What the sound panel in the taskbar and the page Sound in System Settings are made of. Talks to PipeWire (over its PulseAudio
//! door), sleeps until something changes, and says it as one line of JSON. What it is told, one line each:
//!
//!   volume KIND ID PERCENT     KIND: out, in (devices), app, rec (programs that play, that listen), event (sounds of the system)
//!   mute KIND ID 0|1           ID of a program: all its streams, "12,15"
//!   balance KIND ID -100..100  left to right
//!   default KIND ID            the device for everything
//!   move KIND ID DEVICE        a program to another device
//!   port KIND ID NAME          for example the headphone jack
//!   profile CARD NAME
//!   test ID CHANNEL            a short sound from one speaker
//!   watch 0|1                  how loud everything is right now, only while somebody looks ("levels" lines)
//!   hear 0|1                   how loud the microphone is, for the sign in the taskbar ("mic" lines). Only while another program
//!                              already listens to it: we never switch a microphone on
//!   set KEY VALUE              KDE's settings for the volume keys
//!   rename NAME TEXT           another name for a device, in every program (empty: its own again)

mod names;
mod voice;

use pulse::channelmap::{Map, Position};
use pulse::context::introspect::{Introspector, SinkPortInfo, SourcePortInfo};
use pulse::context::subscribe::{Facility, InterestMaskSet};
use pulse::context::{Context, FlagSet, State};
use pulse::def::{BufferAttr, PortAvailable, Retval};
use pulse::mainloop::api::Mainloop as _;
use pulse::mainloop::events::io::FlagSet as Io;
use pulse::mainloop::standard::Mainloop;
use pulse::proplist::{Proplist, properties as key};
use pulse::sample::{Format, Spec};
use pulse::stream::{FlagSet as How, PeekResult, SeekMode, Stream};
use pulse::callbacks::ListResult;
use pulse::volume::{ChannelVolumes, Volume};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::rc::Rc;

const NORMAL: f64 = Volume::NORMAL.0 as f64;
/// The most a program can get: 200 %. PipeWire goes up to here without a word
const MOST: f64 = 200.0;
/// Outputs, inputs, playing, listening, cards, the server
const KINDS: usize = 6;

struct Device {
    id: u32,
    name: String,
    says: String,
    volume: ChannelVolumes,
    map: Map,
    muted: bool,
    /// the source that hears what it plays
    ear: u32,
    card: Option<u32>,
    ports: Vec<Value>,
    port: String,
    /// "headphones", "speaker", "hdmi", "bluetooth", "webcam", "microphone"
    looks: &'static str,
    made_up: bool,
}

struct Voice {
    id: u32,
    device: u32,
    volume: ChannelVolumes,
    muted: bool,
    paused: bool,
    can_change: bool,
    app: names::App,
}

struct Card {
    id: u32,
    name: String,
    says: String,
    profiles: Vec<Value>,
    profile: String,
}

#[derive(Default)]
struct Known {
    outs: Vec<Device>,
    ins: Vec<Device>,
    apps: Vec<Voice>,
    recs: Vec<Voice>,
    cards: Vec<Card>,
    /// default output, default input
    chosen: [String; 2],
}

struct Meter {
    stream: Rc<RefCell<Stream>>,
    peak: Rc<RefCell<f32>>,
}

struct Core {
    known: Known,
    /// Is somebody asking about this kind right now, and has it changed again since?
    asking: [bool; KINDS],
    again: [bool; KINDS],
    seen: [bool; KINDS],
    said: String,
    watch: bool,
    hear: bool,
    voice: voice::Voice,
    meters: HashMap<(char, u32), Meter>,
    levels: String,
    /// volume of the system's own sounds
    event: Option<(ChannelVolumes, bool)>,
    tests: Vec<Rc<RefCell<Stream>>>,
}

type Shared = Rc<RefCell<Core>>;

/// The context lives outside of Core: its callbacks come while Core may be borrowed
#[derive(Clone)]
struct Line {
    context: Rc<RefCell<Context>>,
    core: Shared,
}

fn percent(v: &ChannelVolumes) -> i64 {
    (v.max().0 as f64 / NORMAL * 100.0).round() as i64
}

/// Louder or quieter without changing the balance
fn scaled(v: &ChannelVolumes, to: f64, most: f64) -> ChannelVolumes {
    let mut v = *v;
    let want = Volume((to.clamp(0.0, most) / 100.0 * NORMAL).round() as u32);
    if v.max().0 == 0 || v.scale(want).is_none() {
        v.set(v.len(), want);
    }
    v
}

fn text(p: &Proplist, k: &str) -> String {
    p.get_str(k).unwrap_or_default()
}

fn looks(p: &Proplist, name: &str, port: &str, input: bool) -> &'static str {
    let all = format!("{} {} {} {}", name, port, text(p, key::DEVICE_FORM_FACTOR), text(p, key::DEVICE_DESCRIPTION)).to_lowercase();
    let has = |w: &[&str]| w.iter().any(|w| all.contains(w));
    if name.starts_with("bluez") {
        "bluetooth"
    } else if input {
        if has(&["webcam", "camera"]) { "webcam" } else { "microphone" }
    } else if has(&["hdmi", "displayport", "iec958-hdmi"]) {
        "hdmi"
    } else if has(&["headphone", "headset", "earphone", "arctis", "hyperx"]) {
        "headphones"
    } else {
        "speaker"
    }
}

fn port(name: Option<&str>, says: Option<&str>, a: PortAvailable) -> Value {
    json!({"id": name, "name": says, "there": a != PortAvailable::No})
}

impl Line {
    fn ask(&self, kind: usize) {
        {
            let mut c = self.core.borrow_mut();
            if std::mem::replace(&mut c.asking[kind], true) {
                c.again[kind] = true;
                return;
            }
        }
        let i: Introspector = self.context.borrow().introspect();
        let me = self.clone();
        match kind {
            0 => {
                let mut list = vec![];
                i.get_sink_info_list(move |r| match r {
                    ListResult::Item(s) => {
                        let name = s.name.as_deref().unwrap_or("").to_string();
                        let ports: Vec<Value> = s.ports.iter().map(|p: &SinkPortInfo| port(p.name.as_deref(), p.description.as_deref(), p.available)).collect();
                        let now = s.active_port.as_ref();
                        list.push(Device {
                            id: s.index, looks: looks(&s.proplist, &name, now.and_then(|p| p.name.as_deref()).unwrap_or(""), false),
                            says: s.description.as_deref().unwrap_or(&name).to_string(), volume: s.volume, map: s.channel_map, muted: s.mute, ear: s.monitor_source, card: s.card,
                            port: now.and_then(|p| p.name.as_deref()).unwrap_or("").to_string(), ports, made_up: made_up(&s.proplist), name,
                        });
                    }
                    _ => me.done(0, |k| k.outs = std::mem::take(&mut list)),
                });
            }
            1 => {
                let mut list = vec![];
                i.get_source_info_list(move |r| match r {
                    // what an output plays can be recorded too; nobody looks for that here
                    ListResult::Item(s) if s.monitor_of_sink.is_some() => {}
                    ListResult::Item(s) => {
                        let name = s.name.as_deref().unwrap_or("").to_string();
                        let ports: Vec<Value> = s.ports.iter().map(|p: &SourcePortInfo| port(p.name.as_deref(), p.description.as_deref(), p.available)).collect();
                        let now = s.active_port.as_ref();
                        list.push(Device {
                            id: s.index, looks: looks(&s.proplist, &name, now.and_then(|p| p.name.as_deref()).unwrap_or(""), true),
                            says: s.description.as_deref().unwrap_or(&name).to_string(), volume: s.volume, map: s.channel_map, muted: s.mute, ear: s.index, card: s.card,
                            port: now.and_then(|p| p.name.as_deref()).unwrap_or("").to_string(), ports, made_up: made_up(&s.proplist), name,
                        });
                    }
                    _ => me.done(1, |k| k.ins = std::mem::take(&mut list)),
                });
            }
            2 => {
                let mut list = vec![];
                i.get_sink_input_info_list(move |r| match r {
                    ListResult::Item(s) => {
                        if let Some(app) = names::app(&s.proplist, s.name.as_deref().unwrap_or("")) {
                            list.push(Voice { id: s.index, device: s.sink, volume: s.volume, muted: s.mute, paused: s.corked, can_change: s.has_volume && s.volume_writable, app });
                        }
                    }
                    _ => me.done(2, |k| k.apps = std::mem::take(&mut list)),
                });
            }
            3 => {
                let mut list = vec![];
                i.get_source_output_info_list(move |r| match r {
                    ListResult::Item(s) => {
                        if let Some(app) = names::app(&s.proplist, s.name.as_deref().unwrap_or("")) {
                            list.push(Voice { id: s.index, device: s.source, volume: s.volume, muted: s.mute, paused: s.corked, can_change: s.has_volume && s.volume_writable, app });
                        }
                    }
                    _ => me.done(3, |k| k.recs = std::mem::take(&mut list)),
                });
            }
            4 => {
                let mut list = vec![];
                i.get_card_info_list(move |r| match r {
                    ListResult::Item(s) => list.push(Card {
                        id: s.index,
                        name: s.name.as_deref().unwrap_or("").to_string(),
                        says: text(&s.proplist, key::DEVICE_DESCRIPTION),
                        profiles: s.profiles.iter().map(|p| json!({"id": p.name, "name": p.description, "there": p.available, "outs": p.n_sinks, "ins": p.n_sources})).collect(),
                        profile: s.active_profile.as_ref().and_then(|p| p.name.as_deref()).unwrap_or("").to_string(),
                    }),
                    _ => me.done(4, |k| k.cards = std::mem::take(&mut list)),
                });
            }
            _ => {
                i.get_server_info(move |s| {
                    let chosen = [&s.default_sink_name, &s.default_source_name].map(|n| n.as_deref().unwrap_or("").to_string());
                    me.done(5, |k| k.chosen = chosen);
                });
            }
        }
    }

    fn done(&self, kind: usize, put: impl FnOnce(&mut Known)) {
        let again = {
            let mut c = self.core.borrow_mut();
            put(&mut c.known);
            c.asking[kind] = false;
            c.seen[kind] = true;
            std::mem::take(&mut c.again[kind])
        };
        if again {
            // something moved while we asked: the newer answer is the one to show
            self.ask(kind);
        } else {
            self.say();
            self.listen();
        }
    }

    /// One line with everything, when it is another one than before
    fn say(&self) {
        let mut c = self.core.borrow_mut();
        if c.seen.contains(&false) {
            return;
        }
        let k = &c.known;
        let renamed = names::renamed();
        let device = |d: &Device, chosen: &str| {
            let b = if d.map.can_balance() { (d.volume.get_balance(&d.map) * 100.0).round() as i64 } else { 0 };
            let places: Vec<Value> = d.map.get().iter().map(|p| json!({"id": Position::to_string(*p), "name": Position::to_pretty_string(*p)})).collect();
            json!({"id": d.id, "key": d.name, "name": d.says, "volume": percent(&d.volume), "muted": d.muted, "chosen": d.name == chosen, "ports": d.ports, "port": d.port,
                "card": d.card, "looks": d.looks, "virtual": d.made_up, "balance": b, "can_balance": d.map.can_balance(), "speakers": places,
                "there": d.ports.is_empty() || d.ports.iter().any(|p| p["there"] == true), "own_name": renamed.get(&d.name)})
        };
        let apps = |l: &[Voice], devices: &[Device]| {
            // a program with several streams (a voice call and its other sounds) is one line
            let mut by: BTreeMap<(String, String), Vec<&Voice>> = BTreeMap::new();
            for v in l {
                by.entry((v.app.name.to_lowercase(), v.app.name.clone())).or_default().push(v);
            }
            by.values().map(|v| {
                let a = v.iter().find(|v| !v.paused).unwrap_or(&v[0]);
                let ids = v.iter().map(|v| v.id.to_string()).collect::<Vec<_>>().join(",");
                json!({"id": ids, "name": a.app.name, "icon": a.app.icon, "what": a.app.what, "volume": v.iter().map(|v| percent(&v.volume)).max(),
                    "muted": v.iter().all(|v| v.muted), "playing": v.iter().any(|v| !v.paused), "device": devices.iter().find(|d| d.id == a.device).map(|d| d.id), "can_change": v.iter().any(|v| v.can_change)})
            }).collect::<Vec<_>>()
        };
        let outs = k.outs.iter().filter(|d| d.name != "auto_null").map(|d| device(d, &k.chosen[0])).collect::<Vec<_>>();
        let all = json!({
            "outs": outs, "ins": k.ins.iter().map(|d| device(d, &k.chosen[1])).collect::<Vec<_>>(),
            "apps": apps(&k.apps, &k.outs), "recs": apps(&k.recs, &k.ins),
            "cards": k.cards.iter().map(|c| json!({"id": c.id, "key": c.name, "name": c.says, "profiles": c.profiles, "profile": c.profile})).collect::<Vec<_>>(),
            "event": c.event.as_ref().map(|(v, m)| json!({"volume": percent(v), "muted": m})),
            "keys": names::settings(),
        }).to_string();
        if all != c.said {
            tell("state", &all);
            c.said = all;
        }
    }

    // ---- how loud it is right now

    /// Ears on what is there: the chosen output and input and every program that plays. Only while somebody looks
    fn listen(&self) {
        let mut want: Vec<((char, u32), u32, Option<u32>)> = vec![];
        {
            let c = self.core.borrow();
            let k = &c.known;
            if c.watch {
                want.extend(k.outs.iter().filter(|d| d.name == k.chosen[0]).map(|d| (('o', d.id), d.ear, None)));
                // listening to a Bluetooth headset would switch it to the bad sound of phone calls
                want.extend(k.ins.iter().filter(|d| d.name == k.chosen[1] && d.looks != "bluetooth").map(|d| (('i', d.id), d.id, None)));
                want.extend(k.apps.iter().filter(|a| !a.paused).filter_map(|a| Some((('a', a.id), k.outs.iter().find(|d| d.id == a.device)?.ear, Some(a.id)))));
            }
            if c.hear {
                // the microphones that programs really listen to. A muted one has nothing to say
                want.extend(k.ins.iter().filter(|d| !d.muted && k.recs.iter().any(|r| !r.paused && r.device == d.id)).map(|d| (('m', d.id), d.id, None)));
            }
        }
        let gone: Vec<Meter> = {
            let mut c = self.core.borrow_mut();
            let old: Vec<(char, u32)> = c.meters.keys().copied().filter(|m| !want.iter().any(|w| w.0 == *m)).collect();
            old.iter().filter_map(|m| c.meters.remove(m)).collect()
        };
        for m in gone {
            stop(m.stream);
        }
        if !want.iter().any(|w| w.0.0 == 'm') && self.core.borrow_mut().voice.end() {
            tell("mic", "0 0");
        }
        for (name, ear, only) in want {
            if self.core.borrow().meters.contains_key(&name) {
                continue;
            }
            if let Some(m) = self.meter(ear, only) {
                self.core.borrow_mut().meters.insert(name, m);
            }
        }
    }

    fn meter(&self, ear: u32, only: Option<u32>) -> Option<Meter> {
        let spec = Spec { format: Format::F32le, channels: 1, rate: 25 };
        let mut p = Proplist::new()?;
        // the names by which every volume control knows that this is no recording
        for (k, v) in [(key::APPLICATION_ID, "org.PulseAudio.pavucontrol"), ("stream.monitor", "true"), ("node.passive", "true")] {
            p.set_str(k, v).ok()?;
        }
        let stream = Rc::new(RefCell::new(Stream::new_with_proplist(&mut self.context.borrow_mut(), "Peak detect", &spec, None, &mut p)?));
        let peak = Rc::new(RefCell::new(0f32));
        let (s, o) = (Rc::downgrade(&stream), peak.clone());
        stream.borrow_mut().set_read_callback(Some(Box::new(move |_| {
            let Some(s) = s.upgrade() else { return };
            let Ok(mut s) = s.try_borrow_mut() else { return };
            loop {
                match s.peek() {
                    Ok(PeekResult::Data(d)) => {
                        let top = d.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]).abs()).fold(0f32, f32::max);
                        let mut o = o.borrow_mut();
                        *o = o.max(top);
                    }
                    Ok(PeekResult::Hole(_)) => {}
                    _ => return,
                }
                if s.discard().is_err() {
                    return;
                }
            }
        })));
        if let Some(i) = only {
            stream.borrow_mut().set_monitor_stream(i).ok()?;
        }
        let attr = BufferAttr { maxlength: u32::MAX, tlength: u32::MAX, prebuf: u32::MAX, minreq: u32::MAX, fragsize: 4 };
        stream.borrow_mut().connect_record(Some(&ear.to_string()), Some(&attr), How::DONT_MOVE | How::PEAK_DETECT | How::ADJUST_LATENCY | How::DONT_INHIBIT_AUTO_SUSPEND).ok()?;
        Some(Meter { stream, peak })
    }

    fn levels(&self) {
        let mut c = self.core.borrow_mut();
        let one = |m: &Meter| (std::mem::take(&mut *m.peak.borrow_mut()).min(1.0) * 1000.0).round() / 1000.0;
        let mut out = serde_json::Map::new();
        let mut mic = None;
        for ((k, id), m) in &c.meters {
            if *k == 'm' {
                // as it comes: over 1 is too loud
                mic = Some(mic.unwrap_or(0f32).max(std::mem::take(&mut *m.peak.borrow_mut())));
            } else {
                out.insert(format!("{k}{id}"), json!(one(m)));
            }
        }
        if let Some(line) = mic.and_then(|top| c.voice.hear(top, std::time::Instant::now())) {
            tell("mic", &line);
        }
        if !c.watch {
            return;
        }
        let now = Value::Object(out).to_string();
        if now != c.levels {
            tell("levels", &now);
            c.levels = now;
        }
    }

    // ---- what somebody wants

    fn order(&self, line: &str) {
        let mut w = line.split(' ');
        let mut next = || w.next().unwrap_or("");
        let what = next();
        let mut i = self.context.borrow().introspect();
        let ids = |s: &str| -> Vec<u32> { s.split(',').filter_map(|s| s.parse().ok()).collect() };
        let c = self.core.borrow();
        let k = &c.known;
        match what {
            "volume" | "mute" | "balance" => {
                let (kind, id, to) = (next(), next(), next().parse::<f64>().unwrap_or(f64::NAN));
                if !to.is_finite() {
                    return;
                }
                let new = |v: &ChannelVolumes, m: &Map| {
                    if what == "volume" {
                        return Some(scaled(v, to, MOST));
                    }
                    let mut v = *v;
                    m.can_balance().then(|| v.set_balance(m, (to / 100.0).clamp(-1.0, 1.0) as f32).map(|v| *v)).flatten()
                };
                if kind == "event" {
                    let (mut v, mut m) = c.event.unwrap_or_else(|| (full(), false));
                    if what == "mute" { m = to != 0.0 } else { v = scaled(&v, to, MOST) }
                    drop(c);
                    self.core.borrow_mut().event = Some((v, m));
                    self.event(v, m);
                    return;
                }
                for id in ids(id) {
                    match kind {
                        "out" | "in" => {
                            let Some(d) = if kind == "out" { &k.outs } else { &k.ins }.iter().find(|d| d.id == id) else { continue };
                            match (kind, what) {
                                ("out", "mute") => drop(i.set_sink_mute_by_index(id, to != 0.0, None)),
                                (_, "mute") => drop(i.set_source_mute_by_index(id, to != 0.0, None)),
                                ("out", _) => if let Some(v) = new(&d.volume, &d.map) { i.set_sink_volume_by_index(id, &v, None); },
                                _ => if let Some(v) = new(&d.volume, &d.map) { i.set_source_volume_by_index(id, &v, None); },
                            }
                        }
                        "app" | "rec" => {
                            let Some(a) = if kind == "app" { &k.apps } else { &k.recs }.iter().find(|a| a.id == id) else { continue };
                            let v = scaled(&a.volume, to, MOST);
                            match (kind, what) {
                                ("app", "mute") => drop(i.set_sink_input_mute(id, to != 0.0, None)),
                                (_, "mute") => drop(i.set_source_output_mute(id, to != 0.0, None)),
                                _ if !a.can_change => {}
                                ("app", _) => drop(i.set_sink_input_volume(id, &v, None)),
                                _ => drop(i.set_source_output_volume(id, &v, None)),
                            }
                        }
                        _ => {}
                    }
                }
            }
            "default" => {
                let (kind, id) = (next(), next().parse::<u32>().ok());
                let list = if kind == "out" { &k.outs } else { &k.ins };
                if let Some(name) = list.iter().find(|d| Some(d.id) == id).map(|d| d.name.clone()) {
                    drop(c);
                    let mut x = self.context.borrow_mut();
                    if kind == "out" { x.set_default_sink(&name, |_| {}); } else { x.set_default_source(&name, |_| {}); }
                }
            }
            "move" => {
                let (kind, id, to) = (next(), next(), next().parse::<u32>());
                let Ok(to) = to else { return };
                for id in ids(id) {
                    if kind == "app" { i.move_sink_input_by_index(id, to, None); } else { i.move_source_output_by_index(id, to, None); }
                }
            }
            "port" => {
                let (kind, id, name) = (next(), next().parse::<u32>(), next());
                let Ok(id) = id else { return };
                if kind == "out" { i.set_sink_port_by_index(id, name, None); } else { i.set_source_port_by_index(id, name, None); }
            }
            "profile" => {
                let (id, name) = (next().parse::<u32>(), next());
                if let Ok(id) = id {
                    i.set_card_profile_by_index(id, name, None);
                }
            }
            "test" => {
                let (id, place) = (next().parse::<u32>().ok(), next());
                if let Some((name, map)) = k.outs.iter().find(|d| Some(d.id) == id).map(|d| (d.name.clone(), d.map)) {
                    drop(c);
                    self.test(&name, map, place);
                }
            }
            "watch" => {
                let on = next() == "1";
                drop(c);
                self.core.borrow_mut().watch = on;
                self.listen();
            }
            "hear" => {
                let on = next() == "1";
                drop(c);
                self.core.borrow_mut().hear = on;
                self.listen();
            }
            "set" => {
                let (a, b) = (next(), next());
                names::set(a, b);
                drop(c);
                self.say();
            }
            "rename" => {
                let name = next();
                let to = line.splitn(3, ' ').nth(2).unwrap_or("");
                if k.outs.iter().chain(&k.ins).any(|d| d.name == name) {
                    names::rename(name, to);
                }
            }
            _ => {}
        }
    }

    /// The sounds of the system (a message, a warning): one volume for all of them, kept by the server
    fn event(&self, volume: ChannelVolumes, mute: bool) {
        // The crate's own way to write this crashes (it hands over pointers where the library wants the entries). PipeWire keeps it here
        let loud = (volume.max().0 as f64 / NORMAL).powi(3);
        let json = json!({"mute": mute, "volumes": [loud], "channels": ["MONO"]}).to_string();
        let _ = std::process::Command::new("pw-metadata").args(["-n", "route-settings", "0", "restore.stream.Output/Audio.media.role:Notification", &json, "Spa:String:JSON"]).stdout(std::process::Stdio::null()).status();
        self.say();
    }

    fn ask_event(&self) {
        let mut r = self.context.borrow().stream_restore();
        let me = self.clone();
        r.read(move |l| {
            if let ListResult::Item(i) = l
                && i.name.as_deref() == Some(EVENT)
            {
                me.core.borrow_mut().event = Some((i.volume, i.mute));
            } else if matches!(l, ListResult::End) {
                me.core.borrow_mut().event.get_or_insert_with(|| (full(), false));
                me.say();
            }
        });
    }

    /// Three soft notes from one speaker
    fn test(&self, sink: &str, map: Map, place: &str) {
        let at = map.get().iter().position(|p| Position::to_string(*p).as_deref() == Some(place));
        let n = map.len() as usize;
        let spec = Spec { format: Format::F32le, channels: map.len(), rate: 48000 };
        let mut data: Vec<u8> = vec![];
        for (note, f) in [523.25f32, 659.25, 783.99].iter().enumerate() {
            for t in 0..if note == 2 { 24000 } else { 9000 } {
                let s = t as f32 / 48000.0;
                let v = (std::f32::consts::TAU * f * s).sin() * (s * 200.0).min(1.0) * (-s * 7.0).exp() * 0.28;
                for ch in 0..n {
                    data.extend_from_slice(&if at.is_none_or(|a| a == ch) { v } else { 0.0 }.to_le_bytes());
                }
            }
        }
        let Some(mut p) = Proplist::new() else { return };
        let _ = p.set_str(key::MEDIA_ROLE, "test");
        let Some(s) = Stream::new_with_proplist(&mut self.context.borrow_mut(), "Speaker test", &spec, Some(&map), &mut p) else { return };
        let s = Rc::new(RefCell::new(s));
        let (weak, mut sent) = (Rc::downgrade(&s), false);
        s.borrow_mut().set_write_callback(Some(Box::new(move |_| {
            if std::mem::replace(&mut sent, true) {
                return;
            }
            if let Some(s) = weak.upgrade()
                && let Ok(mut s) = s.try_borrow_mut()
            {
                let _ = s.write_copy(&data, 0, SeekMode::Relative);
                s.drain(None);
            }
        })));
        let ok = s.borrow_mut().connect_playback(Some(sink), None, How::DONT_MOVE, None, None).is_ok();
        let mut c = self.core.borrow_mut();
        // the one before has ended long ago or is cut off by this one
        let old = std::mem::take(&mut c.tests);
        if ok {
            c.tests.push(s);
        }
        drop(c);
        old.into_iter().for_each(stop);
    }
}

const EVENT: &str = "sink-input-by-media-role:event";

fn full() -> ChannelVolumes {
    let mut v = ChannelVolumes::default();
    v.set(1, Volume::NORMAL);
    v
}

fn made_up(p: &Proplist) -> bool {
    text(p, "node.virtual") == "true" || text(p, key::DEVICE_CLASS) == "abstract"
}

fn cut(s: &Rc<RefCell<Stream>>) {
    let mut s = s.borrow_mut();
    s.set_read_callback(None);
    s.set_write_callback(None);
    let _ = s.disconnect();
}

thread_local! {
    /// Streams that were still being made when they had to go: the library only lets go of finished ones
    static LEAVING: RefCell<Vec<Rc<RefCell<Stream>>>> = const { RefCell::new(vec![]) };
}

fn stop(s: Rc<RefCell<Stream>>) {
    if s.borrow().get_state() == pulse::stream::State::Creating {
        s.borrow_mut().set_read_callback(None);
        LEAVING.with_borrow_mut(|l| l.push(s));
    } else {
        cut(&s);
    }
}

fn tell(what: &str, json: &str) {
    let mut o = std::io::stdout().lock();
    if writeln!(o, "{what} {json}").and_then(|_| o.flush()).is_err() {
        std::process::exit(0); // nobody listens any more
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut main_loop = Mainloop::new().expect("no main loop");
    let mut p = Proplist::new().expect("no list");
    let _ = p.set_str(key::APPLICATION_NAME, "FloppaOS sound");
    let context = Rc::new(RefCell::new(Context::new_with_proplist(&main_loop, "FloppaOS sound", &p).expect("no context")));
    let core = Rc::new(RefCell::new(Core { known: Known::default(), asking: [false; KINDS], again: [false; KINDS], seen: [false; KINDS], said: String::new(), watch: false, hear: false, voice: voice::Voice::default(), meters: HashMap::new(), levels: String::new(), event: None, tests: vec![] }));
    if context.borrow_mut().connect(None, FlagSet::NOFAIL, None).is_err() {
        std::process::exit(3);
    }
    // the sound system can be restarted; the panel then starts us again
    loop {
        main_loop.iterate(true);
        match context.borrow().get_state() {
            State::Ready => break,
            State::Failed | State::Terminated => std::process::exit(3),
            _ => {}
        }
    }
    let line = Line { context: context.clone(), core };
    let me = line.clone();
    context.borrow_mut().set_subscribe_callback(Some(Box::new(move |facility, _, _| {
        let kind = match facility {
            Some(Facility::Sink) => 0,
            Some(Facility::Source) => 1,
            Some(Facility::SinkInput) => 2,
            Some(Facility::SourceOutput) => 3,
            Some(Facility::Card) => 4,
            Some(Facility::Server) => 5,
            _ => return,
        };
        me.ask(kind);
    })));
    context.borrow_mut().subscribe(InterestMaskSet::SINK | InterestMaskSet::SOURCE | InterestMaskSet::SINK_INPUT | InterestMaskSet::SOURCE_OUTPUT | InterestMaskSet::CARD | InterestMaskSet::SERVER, |_| {});
    (0..KINDS).for_each(|k| line.ask(k));
    line.ask_event();
    // one answer and gone: for reports and for people in a terminal
    let once = args.first().is_some_and(|a| a == "--facts");

    let mut rest: Vec<u8> = vec![];
    let orders = Rc::new(RefCell::new(Vec::<String>::new()));
    let ended = Rc::new(RefCell::new(false));
    let (o, e) = (orders.clone(), ended.clone());
    let _in = (!once).then(|| main_loop.new_io_event(0, Io::INPUT | Io::HANGUP, Box::new(move |_, _, _| {
        let mut b = [0; 4096];
        match std::io::stdin().read(&mut b) {
            Ok(n) if n > 0 => {
                rest.extend_from_slice(&b[..n]);
                while let Some(i) = rest.iter().position(|b| *b == b'\n') {
                    let l: Vec<u8> = rest.drain(..=i).collect();
                    o.borrow_mut().push(String::from_utf8_lossy(&l).trim().to_string());
                }
            }
            _ => *e.borrow_mut() = true,
        }
    })));
    let mut last = std::time::Instant::now();
    loop {
        // while the levels show there is always something coming in, 25 times a second; else this sleeps
        if !main_loop.iterate(true).is_success() || *ended.borrow() || !context.borrow().get_state().is_good() {
            std::process::exit(if *ended.borrow() { 0 } else { 3 });
        }
        LEAVING.with_borrow_mut(|l| l.retain(|s| {
            let still = s.borrow().get_state() == pulse::stream::State::Creating;
            if !still {
                cut(s);
            }
            still
        }));
        let mut all: Vec<String> = orders.borrow_mut().drain(..).collect();
        // somebody pulls a slider: only the last word about it counts
        let mut n = 0;
        while n + 1 < all.len() {
            let same = |a: &str, b: &str| a.starts_with("volume ") && a.rsplit_once(' ').map(|x| x.0) == b.rsplit_once(' ').map(|x| x.0);
            if same(&all[n], &all[n + 1]) { all.remove(n); } else { n += 1 }
        }
        all.iter().for_each(|l| line.order(l));
        if (line.core.borrow().watch || !line.core.borrow().meters.is_empty()) && last.elapsed().as_millis() >= 45 {
            last = std::time::Instant::now();
            line.levels();
        }
        if once && !line.core.borrow().said.is_empty() && line.core.borrow().event.is_some() {
            main_loop.quit(Retval(0));
            return;
        }
    }
}
