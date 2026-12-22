//! Draws the world as it stands after a step, and notes what everything takes.
use crate::gather::{Cars, People, gather, place, turn};
use bevy::prelude::*;
use oc_amiga_render::{city::City, fixed::{Reciprocals, Sines}, front::{Detail, Eye, Front, View as Sight, Work}, soft::Soft};
use oc_contract::{Clock, View};
use opencity_bevy::game::Game;
use std::{fs::File, io::Write, time::{Duration, Instant}};

/// Lines for the text screen and at once for a file, so that it tells how far a machine came that stopped.
pub struct Log(Option<File>);
impl Log {
    pub fn new(file: Option<&str>) -> Log {
        Log(file.and_then(|f| File::create(f).ok()))
    }
    pub fn line(&mut self, text: String) {
        println!("{text}");
        if let Some(f) = &mut self.0 {
            let _ = writeln!(f, "{text}").and_then(|()| f.sync_data());
        }
    }
}

/// The screen, once there is a picture for it.
#[derive(Default)]
pub struct Shown {
    #[cfg(target_os = "dos")]
    screen: Option<dos::screen::Screen>,
    night: Option<bool>,
}

#[derive(Resource)]
pub struct Picture {
    pub city: City,
    front: Front,
    soft: Soft,
    sines: Sines,
    reciprocals: Reciprocals,
    low: bool,
    /// Steps of the rules from one picture to the next; 0 draws none.
    every: u32,
    steps: u32,
    pictures: u32,
    movers: usize,
    /// The rules, gathering, finding, drawing, copying.
    spent: [Duration; 5],
    /// The longest step of the rules.
    longest: Duration,
    begin: Instant,
    /// When the city was in memory and the first step done.
    ready: Option<Instant>,
    left: Instant,
    log: Log,
}

impl Picture {
    pub fn new(low: bool, every: u32, log: Log, begin: Instant) -> Result<Picture, String> {
        let mut city = City::read(include_bytes!("../../../opencity/amiga/data/city.oca")).map_err(|e| format!("city.oca: {e:?}"))?;
        city.movers.clear();
        Ok(Picture {
            city,
            front: Front::default(),
            soft: Soft::new(320, 200),
            sines: Sines::default(),
            reciprocals: Reciprocals::default(),
            low,
            every,
            steps: 0,
            pictures: 0,
            movers: 0,
            spent: [Duration::ZERO; 5],
            longest: Duration::ZERO,
            begin,
            ready: None,
            left: begin,
            log,
        })
    }
}

pub fn draw(mut picture: ResMut<Picture>, mut shown: NonSendMut<Shown>, game: Option<Res<Game>>, view: Res<View>, clock: Res<Clock>, people: People, cars: Cars) {
    if !game.is_some_and(|g| g.ready) {
        return;
    }
    let p = &mut *picture;
    let start = Instant::now();
    if p.ready.is_none() {
        p.ready = Some(start);
        let text = format!("ready_ms={} memory_kb={:?}", (start - p.begin).as_millis(), crate::memory());
        p.log.line(text);
    } else {
        let rules = start - p.left;
        p.spent[0] += rules;
        p.longest = p.longest.max(rules);
        p.steps += 1;
    }
    if p.every > 0 && p.steps.is_multiple_of(p.every) {
        let mut last = start;
        let mut close = |part: &mut Duration| {
            let now = Instant::now();
            *part += now - last;
            last = now;
        };
        gather(&mut p.city.movers, &clock, &people, &cars);
        p.movers = p.city.movers.len();
        let (f, night) = (view.forward, !(6.2..20.0).contains(&clock.hour));
        let eye = Eye { at: place(view.eye), yaw: turn(f.x.atan2(f.z)), pitch: turn((-f.y).clamp(-1.0, 1.0).asin()), night };
        close(&mut p.spent[1]);
        let mut sight = Sight::new(eye, p.soft.width, p.soft.height, &p.sines, &p.reciprocals);
        if p.low {
            sight.detail = Detail::LOW;
        }
        let mut work = Work::default();
        p.front.look(&p.city, &sight, &mut work);
        p.soft.work = work;
        close(&mut p.spent[2]);
        p.soft.draw(&p.city, &sight, &p.front, &p.reciprocals, &p.sines);
        close(&mut p.spent[3]);
        shown.show(&p.soft.pixels, &p.city, night);
        close(&mut p.spent[4]);
        p.pictures += 1;
    }
    if p.steps > 0 && p.steps.is_multiple_of(100) {
        let text = format!("step={} seconds={:.1} memory_kb={:?} rules_ms={:.1}", p.steps, clock.seconds, crate::memory(), p.spent[0].as_secs_f32() * 1000.0 / p.steps as f32);
        p.log.line(text);
    }
    p.left = Instant::now();
}

impl Shown {
    fn show(&mut self, pixels: &[u8], city: &City, night: bool) {
        let dark = self.night.replace(night) != Some(night);
        #[cfg(target_os = "dos")]
        {
            let screen = self.screen.get_or_insert_with(dos::screen::Screen::vga);
            if dark {
                screen.palette(&city.looks[night as usize].palette);
            }
            screen.show(pixels);
        }
        #[cfg(not(target_os = "dos"))]
        let _ = (pixels, city, dark);
    }
}

/// When the program ends: whoever ends it, and in whatever order the last step runs.
impl Drop for Picture {
    fn drop(&mut self) {
        #[cfg(target_os = "dos")]
        if self.pictures > 0 {
            dos::screen::text_mode();
        }
        let each = |d: Duration, n: u32| d.as_secs_f32() * 1000.0 / n.max(1) as f32;
        let [rules, gathering, finding, drawing, copying] = self.spent;
        let (steps, pictures) = (self.steps, self.pictures);
        let sum = self.soft.pixels.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        self.log.line(format!("steps={steps} pictures={pictures} movers={} memory_kb={:?}", self.movers, crate::memory()));
        self.log.line(format!("step_rules_ms={:.1} longest_ms={}", each(rules, steps), self.longest.as_millis()));
        let [gathering, finding, drawing, copying] = [gathering, finding, drawing, copying].map(|d| each(d, pictures));
        self.log.line(format!("picture_gathering_ms={gathering:.1} finding_ms={finding:.1} drawing_ms={drawing:.1} copying_ms={copying:.1}"));
        self.log.line(format!("last_picture={sum:016x}"));
    }
}
