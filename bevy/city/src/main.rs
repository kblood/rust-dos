//! A district of OpenCity on DOS. Bevy runs the world: the cars and people are entities, the camera is one, keys and
//! mouse arrive as Bevy input, and time is Bevy's. The picture comes from the software renderer of the Amiga study.
//!
//! `CITY [WIDTHxHEIGHT] [view 1-5] [frames N] [dump FILE.BMP]`. W A S D and the arrows fly, Page Up and Down change the
//! height, N is night, Escape ends.
use bevy::{input::InputPlugin, input::mouse::AccumulatedMouseMotion, prelude::*};
use dos::{draw::{Font, bmp}, screen::Screen};
use dos_rt as _;
use oc_amiga_render::{city::City, fixed::*, front::{Eye, Front, V3, View, Work}, models, soft::Soft};
use std::time::{Duration, Instant};

/// Everything the picture needs. The renderer's own copy of the movers is filled from the entities every frame.
struct Picture {
    city: City,
    front: Front,
    soft: Soft,
    sines: Sines,
    reciprocals: Reciprocals,
    screen: Screen,
    font: Font,
    night: bool,
    /// Finding what is seen, drawing it, copying it to the card.
    spent: [Duration; 3],
}

#[derive(Resource)]
struct Run {
    limit: u32,
    dump: Option<String>,
    start: Instant,
    frames: u32,
    recent: (Instant, u32),
    label: String,
    /// The time spent outside `draw`: Bevy and the game's systems.
    left_draw: Instant,
    rules: Duration,
}

/// Drives straight on and begins again where its stretch of road does.
#[derive(Component)]
struct Mover {
    index: u16,
    speed: f32,
    from: Vec3,
    stretch: f32,
}
#[derive(Component)]
struct Flyer {
    yaw: f32,
    pitch: f32,
    night: bool,
}

const VIEWS: [([f32; 3], f32, f32, bool); 5] = [
    ([120.0, 3.2, 251.0], 84.0, 2.0, false),
    ([300.0, 5.5, 262.0], 48.0, 8.0, false),
    ([322.0, 1.7, 252.0], 306.0, -18.0, false),
    ([60.0, 96.0, 40.0], 42.0, 22.0, false),
    ([336.0, 9.0, 246.0], 302.0, -6.0, true),
];

/// Fixed point to metres and back.
fn metres_of(v: Fx) -> f32 {
    v as f32 / 65536.0
}
fn fixed(v: f32) -> Fx {
    (v * 65536.0) as i32
}

fn setup(mut commands: Commands, picture: NonSend<Picture>, view: Res<FirstView>) {
    let city = &picture.city;
    // How far a mover can go from its place without meeting a building.
    let free = |at: Vec3, way: Vec3| {
        let blocked = |p: Vec3| {
            // The renderer's tree finds the one object that may stand here.
            let object = city.leaves[city.leaf(fixed(p.x), fixed(p.z))];
            !(-40.0..520.0).contains(&p.x) || !(-40.0..520.0).contains(&p.z)
                || city.objects.get(object as usize).is_some_and(|o| (o.x0..o.x1).contains(&fixed(p.x)) && (o.z0..o.z1).contains(&fixed(p.z)))
        };
        (1..100).map(|i| i as f32 * 3.0).take_while(|&d| !blocked(at + way * d)).last().unwrap_or(0.0)
    };
    for (i, m) in city.movers.iter().enumerate() {
        let turn = m.yaw as f32 / 65536.0 * std::f32::consts::TAU;
        let (at, way) = (Vec3::new(metres_of(m.x), 0.0, metres_of(m.z)), Vec3::new(turn.sin(), 0.0, turn.cos()));
        let (behind, ahead) = (free(at, -way), free(at, way));
        commands.spawn((
            Transform::from_translation(at).looking_to(way, Vec3::Y),
            Mover { index: i as u16, speed: if m.kind == models::PERSON { 1.3 } else { 9.0 }, from: at - way * behind, stretch: behind + ahead },
        ));
    }
    let (at, yaw, pitch, night) = VIEWS[view.0];
    commands.spawn((Transform::from_translation(at.into()), Flyer { yaw, pitch, night }));
}
#[derive(Resource)]
struct FirstView(usize);

fn drive(mut movers: Query<(&mut Transform, &Mover)>, time: Res<Time>) {
    let step = time.delta_secs();
    for (mut at, m) in &mut movers {
        let way = at.forward().as_vec3();
        at.translation += way * m.speed * step;
        if at.translation.distance_squared(m.from) > m.stretch * m.stretch {
            at.translation = m.from;
        }
    }
}

fn fly(mut flyer: Query<(&mut Transform, &mut Flyer)>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<AccumulatedMouseMotion>, time: Res<Time>, mut exit: MessageWriter<AppExit>) {
    let (Ok((mut at, mut f)), step) = (flyer.single_mut(), time.delta_secs()) else { return };
    let axis = |more: KeyCode, less: KeyCode| keys.pressed(more) as i32 as f32 - keys.pressed(less) as i32 as f32;
    f.yaw += axis(KeyCode::ArrowLeft, KeyCode::ArrowRight) * 70.0 * step - mouse.delta.x * 0.12;
    f.pitch = (f.pitch + axis(KeyCode::ArrowDown, KeyCode::ArrowUp) * 40.0 * step + mouse.delta.y * 0.12).clamp(-40.0, 50.0);
    let turn = f.yaw.to_radians();
    let (ahead, right) = (Vec3::new(turn.sin(), 0.0, turn.cos()), Vec3::new(-turn.cos(), 0.0, turn.sin()));
    at.translation += (ahead * axis(KeyCode::KeyW, KeyCode::KeyS) + right * axis(KeyCode::KeyD, KeyCode::KeyA)) * 20.0 * step;
    at.translation.y = (at.translation.y + axis(KeyCode::PageUp, KeyCode::PageDown) * 15.0 * step).clamp(1.2, 200.0);
    f.night ^= keys.just_pressed(KeyCode::KeyN);
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}

fn draw(mut picture: NonSendMut<Picture>, movers: Query<(&Transform, &Mover)>, flyer: Query<(&Transform, &Flyer)>, mut run: ResMut<Run>, mut lit: Local<Option<bool>>, mut exit: MessageWriter<AppExit>) {
    let begin = Instant::now();
    if run.frames > 0 {
        let rules = begin - run.left_draw;
        run.rules += rules;
    }
    let p = &mut *picture;
    for (at, m) in &movers {
        let to = &mut p.city.movers[m.index as usize];
        (to.x, to.z) = (fixed(at.translation.x), fixed(at.translation.z));
    }
    let Ok((at, f)) = flyer.single() else { return };
    let turn = |degrees: f32| (degrees / 360.0 * 65536.0).round() as i32 as u16;
    let place = V3 { x: fixed(at.translation.x), y: fixed(at.translation.y), z: fixed(at.translation.z) };
    let eye = Eye { at: place, yaw: turn(f.yaw), pitch: turn(f.pitch), night: f.night };
    if lit.replace(f.night) != Some(f.night) {
        p.screen.palette(&p.city.looks[f.night as usize].palette);
        p.night = f.night;
    }
    let (w, h) = (p.soft.width, p.soft.height);
    let view = View::new(eye, w, h, &p.sines, &p.reciprocals);
    let mut work = Work::default();
    p.front.look(&p.city, &view, &mut work);
    p.soft.work = work;
    let looked = Instant::now();
    p.soft.draw(&p.city, &view, &p.front, &p.reciprocals, &p.sines);
    let drawn = Instant::now();
    run.frames += 1;
    if (drawn - run.recent.0).as_millis() >= 500 {
        run.label = format!("{:.1} fps", (run.frames - run.recent.1) as f32 / (drawn - run.recent.0).as_secs_f32());
        run.recent = (drawn, run.frames);
    }
    let (bright, dark) = extremes(&p.city.looks[f.night as usize].palette);
    p.font.text(&mut p.soft.pixels, w as usize, 5, 5, dark, &run.label);
    p.font.text(&mut p.soft.pixels, w as usize, 4, 4, bright, &run.label);
    p.screen.show(&p.soft.pixels);
    let shown = Instant::now();
    for (sum, part) in p.spent.iter_mut().zip([looked - begin, drawn - looked, shown - drawn]) {
        *sum += part;
    }
    run.left_draw = shown;
    if run.frames >= run.limit {
        exit.write(AppExit::Success);
    }
}

/// The brightest and the darkest colour.
fn extremes(palette: &[u8]) -> (u8, u8) {
    let light = |i: &usize| palette[i * 3..][..3].iter().map(|&c| c as u32).sum::<u32>();
    ((0..256).max_by_key(light).unwrap_or(0) as u8, (0..256).min_by_key(light).unwrap_or(0) as u8)
}

fn main() -> Result<(), String> {
    let begin = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |word: &str| args.iter().position(|a| a.eq_ignore_ascii_case(word)).and_then(|i| args.get(i + 1));
    let number = |word: &str, other: u32| after(word).map_or(Ok(other), |n| n.parse().map_err(|_| format!("{word} needs a number")));
    let limit = number("frames", u32::MAX)?;
    let first = (number("view", 1)? as usize).clamp(1, 5) - 1;
    let size = args.iter().find_map(|a| a.split_once(['x', 'X']).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))));
    let (width, height): (usize, usize) = size.unwrap_or((320, 200));

    let city = City::read(include_bytes!("../../render/data/downtown.oca")).map_err(|e| format!("{e:?}"))?;
    let screen = if (width, height) == (320, 200) { Screen::vga() } else { Screen::vesa(width, height).map_err(|e| e.to_string())? };
    let picture = Picture {
        city,
        front: Front::default(),
        soft: Soft::new(width as i32, height as i32),
        sines: Sines::default(),
        reciprocals: Reciprocals::default(),
        screen,
        font: Font::rom(),
        night: false,
        spent: [Duration::ZERO; 3],
    };
    let now = Instant::now();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, InputPlugin, dos_bevy::DosInputPlugin))
        .insert_non_send(picture)
        .insert_resource(FirstView(first))
        .insert_resource(Run { limit, dump: after("dump").cloned(), start: now, frames: 0, recent: (now, 0), label: String::new(), left_draw: now, rules: Duration::ZERO })
        .add_systems(Startup, setup)
        .add_systems(Update, (fly, drive))
        .add_systems(Last, draw)
        .add_systems(Last, report.after(draw).run_if(|m: MessageReader<AppExit>| !m.is_empty()));
    if limit < u32::MAX {
        // The same pictures on every machine, whatever its speed.
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_millis(33)));
    }
    let ready = begin.elapsed();
    app.run();
    println!("ready to run after {} ms", ready.as_millis());
    Ok(())
}

fn report(picture: NonSend<Picture>, run: Res<Run>, movers: Query<&Mover>) {
    let seconds = run.start.elapsed().as_secs_f32();
    let mode = picture.screen.mode();
    if let Some(file) = &run.dump {
        let palette = &picture.city.looks[picture.night as usize].palette;
        let _ = std::fs::write(file, bmp(mode.width, mode.height, palette, &picture.screen.read()));
    }
    // Back to text first, or the lines would land in the picture.
    dos_rt::exit::run_cleanups();
    let ms = |d: Duration| d.as_secs_f32() * 1000.0 / run.frames as f32;
    println!("mode {:X}h, {}x{}, {} cars and people as Bevy entities", mode.number, mode.width, mode.height, movers.iter().count());
    println!("{} frames in {seconds:.2} s: {:.1} frames a second", run.frames, run.frames as f32 / seconds);
    println!("each frame: Bevy and rules {:.2} ms, finding {:.2} ms, drawing {:.2} ms, copying {:.2} ms", ms(run.rules), ms(picture.spent[0]), ms(picture.spent[1]), ms(picture.spent[2]));
    let w = &picture.soft.work;
    println!("last frame: {} faces, {} hidden, {} rows, {} runs, {} pieces, {} textured and {} flat pixels, {} multiplies, {} reciprocals", w.faces, w.hidden, w.rows, w.runs, w.pieces, w.textured, w.flat, w.multiplies, w.reciprocals);
}
