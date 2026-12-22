//! A district of OpenCity on DOS. Bevy runs the world: the cars and people are entities, the camera is one, keys and
//! mouse arrive as Bevy input, and time is Bevy's. The picture comes from the software renderer that all our old machines
//! share.
//!
//! `CITY [WIDTHxHEIGHT] [view 1-5] [low] [split] [vesa] [frames N] [log FILE] [dump FILE.BMP]`. W A S D and the arrows fly, Page Up
//! and Down change the height, N is night, Escape ends. With `frames` the time in the city goes by in fixed steps, so the
//! last picture is the same on every machine; `split` also times the edges and the filling of the faces. `CITY check [log
//! FILE]` draws twenty pictures and compares them with a PC's.
//!
//! `CITY glide` paints with a Glide 2.x card, at 640x480 unless told otherwise; `points` keeps its texels sharp and `zbuffer`
//! has it compare depth by z. Without a driver or a card CITY says so and goes on by itself.
use bevy::{input::InputPlugin, input::mouse::AccumulatedMouseMotion, prelude::*};
use dos::{draw::{Font, bmp}, screen::{Mode, Screen}};
use glide::{Card as _, dos::Glide};
use dos_rt as _;
use oc_amiga_render::{city::City, fixed::*, front::{Detail, Eye, Front, V3, View, Work}, gl::Scene, models, soft::Soft};
use pictures::{Case, Kind, VIEWS};
use std::{fmt::Write, time::{Duration, Instant}};

/// Everything the picture needs. The renderer's own copy of the movers is filled from the entities every frame.
struct Picture {
    city: City,
    front: Front,
    soft: Soft,
    sines: Sines,
    reciprocals: Reciprocals,
    /// Where the software renderer's pictures go. Not there while a 3D card has the screen.
    screen: Option<Screen>,
    card: Option<OnCard>,
    font: Font,
    low: bool,
    night: bool,
    /// Finding what is seen, drawing it, copying it to the card.
    spent: [Duration; 3],
    /// Of the drawing: edges and filling, in counts of the timer. Only with `split`.
    parts: [u64; 2],
}

/// The city in the memory of a 3D card.
struct OnCard {
    gl: city_glide::Glide<Glide>,
    /// Made for the day or for the night.
    scene: Option<(bool, Scene)>,
}

#[derive(Resource)]
struct Run {
    limit: u32,
    dump: Option<String>,
    log: Option<String>,
    asked: String,
    begin: Instant,
    /// When the first picture was done. It is not counted: memory and caches are still cold.
    start: Instant,
    frames: u32,
    recent: (Instant, u32),
    label: String,
    /// The time spent outside `draw`: Bevy and the game's systems.
    left_draw: Instant,
    rules: Duration,
    /// The last picture of a 3D card.
    last: Vec<u16>,
}

/// Drives straight on and begins again where its stretch of road does. Whole numbers, so that machines with and without
/// an FPU agree to the last digit.
#[derive(Component)]
struct Mover {
    index: u16,
    /// In a millisecond.
    speed: i64,
    from: (Fx, Fx),
    way: (Fx, Fx),
    stretch: i64,
    gone: i64,
}
impl Mover {
    fn place(&self) -> (Fx, Fx) {
        let along = |from: Fx, way: Fx| from + (self.gone * way as i64 >> 16) as Fx;
        (along(self.from.0, self.way.0), along(self.from.1, self.way.1))
    }
}
#[derive(Component)]
struct Flyer {
    yaw: f32,
    pitch: f32,
    night: bool,
}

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
    let free = |at: (Fx, Fx), way: (Fx, Fx)| {
        let blocked = |d: Fx| {
            let (x, z) = (at.0 + d * way.0, at.1 + d * way.1);
            // The renderer's tree finds the one object that may stand here.
            let object = city.leaves[city.leaf(x, z)];
            let edge = -40 << 16..520 << 16;
            !edge.contains(&x) || !edge.contains(&z)
                || city.objects.get(object as usize).is_some_and(|o| (o.x0..o.x1).contains(&x) && (o.z0..o.z1).contains(&z))
        };
        (3..300).step_by(3).take_while(|&d| !blocked(d)).last().unwrap_or(0)
    };
    for (i, m) in city.movers.iter().enumerate() {
        let (at, way) = ((m.x, m.z), (picture.sines.sin(m.yaw) >> 8, picture.sines.cos(m.yaw) >> 8));
        let (behind, ahead) = (free(at, (-way.0, -way.1)), free(at, way));
        let speed = if m.kind == models::PERSON { 1300 } else { 9000 } * 65536 / 1_000_000;
        let from = (at.0 - behind * way.0, at.1 - behind * way.1);
        let to = Vec3::new(metres_of(way.0), 0.0, metres_of(way.1));
        commands.spawn((
            Transform::from_xyz(metres_of(at.0), 0.0, metres_of(at.1)).looking_to(to, Vec3::Y),
            Mover { index: i as u16, speed, from, way, stretch: ((behind + ahead) as i64) << 16, gone: (behind as i64) << 16 },
        ));
    }
    let (at, yaw, pitch, night) = VIEWS[view.0];
    commands.spawn((Transform::from_translation(at.into()), Flyer { yaw, pitch, night }));
}
#[derive(Resource)]
struct FirstView(usize);

fn drive(mut movers: Query<(&mut Transform, &mut Mover)>, time: Res<Time>) {
    let step = time.delta().as_millis() as i64;
    for (mut at, mut m) in &mut movers {
        m.gone += m.speed * step;
        if m.gone > m.stretch {
            m.gone = 0;
        }
        let (x, z) = m.place();
        (at.translation.x, at.translation.z) = (metres_of(x), metres_of(z));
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

fn draw(mut picture: NonSendMut<Picture>, movers: Query<&Mover>, flyer: Query<(&Transform, &Flyer)>, mut run: ResMut<Run>, mut lit: Local<Option<bool>>, mut exit: MessageWriter<AppExit>) {
    let begin = Instant::now();
    if run.frames > 0 {
        let rules = begin - run.left_draw;
        run.rules += rules;
    }
    let p = &mut *picture;
    for m in &movers {
        let to = &mut p.city.movers[m.index as usize];
        (to.x, to.z) = m.place();
    }
    let Ok((at, f)) = flyer.single() else { return };
    let turn = |degrees: f32| (degrees / 360.0 * 65536.0).round() as i32 as u16;
    let place = V3 { x: fixed(at.translation.x), y: fixed(at.translation.y), z: fixed(at.translation.z) };
    let eye = Eye { at: place, yaw: turn(f.yaw), pitch: turn(f.pitch), night: f.night };
    if lit.replace(f.night) != Some(f.night) {
        if let Some(screen) = &mut p.screen {
            screen.palette(&p.city.looks[f.night as usize].palette);
        }
        p.night = f.night;
    }
    let (w, h) = (p.soft.width, p.soft.height);
    let mut view = View::new(eye, w, h, &p.sines, &p.reciprocals);
    if p.low {
        view.detail = Detail::LOW;
    }
    let mut work = Work::default();
    p.front.look(&p.city, &view, &mut work);
    p.soft.work = work;
    let looked = Instant::now();
    if let Some(OnCard { gl, scene }) = &mut p.card {
        if scene.as_ref().is_none_or(|s| s.0 != f.night) {
            *scene = Some((f.night, Scene::new(&p.city, f.night, gl)));
        }
        let metres = (view.detail.far >> 16) as u32;
        gl.haze = (metres / 2, metres);
        if let Some((_, scene)) = scene {
            scene.draw(&p.city, &view, &p.front, &p.sines, gl);
        }
    } else {
        p.soft.draw(&p.city, &view, &p.front, &p.reciprocals, &p.sines);
    }
    let drawn = Instant::now();
    run.frames += 1;
    if (drawn - run.recent.0).as_millis() >= 500 {
        run.label = format!("{:.1} fps", (run.frames - run.recent.1) as f32 / (drawn - run.recent.0).as_secs_f32());
        run.recent = (drawn, run.frames);
    }
    if run.limit == u32::MAX {
        let (bright, dark) = extremes(&p.city.looks[f.night as usize].palette);
        p.font.text(&mut p.soft.pixels, w as usize, 5, 5, dark, &run.label);
        p.font.text(&mut p.soft.pixels, w as usize, 4, 4, bright, &run.label);
    }
    if let Some(screen) = &mut p.screen {
        screen.show(&p.soft.pixels);
    }
    if let Some(OnCard { gl, .. }) = &mut p.card {
        if run.frames >= run.limit {
            // The next `swap` would take the picture away.
            run.last = gl.card.read();
        }
        gl.card.swap(run.limit == u32::MAX);
    }
    let shown = Instant::now();
    for (sum, part) in p.parts.iter_mut().zip(p.soft.spent) {
        *sum += part as u64;
    }
    for (sum, part) in p.spent.iter_mut().zip([looked - begin, drawn - looked, shown - drawn]) {
        *sum += part;
    }
    run.left_draw = shown;
    if run.frames == 1 {
        run.start = shown;
        run.rules = Duration::ZERO;
        p.spent = [Duration::ZERO; 3];
        p.parts = [0; 2];
    }
    if run.frames >= run.limit {
        exit.write(AppExit::Success);
    }
}

/// The brightest and the darkest colour.
fn extremes(palette: &[u8]) -> (u8, u8) {
    let light = |i: &usize| palette[i * 3..][..3].iter().map(|&c| c as u32).sum::<u32>();
    ((0..256).max_by_key(light).unwrap_or(0) as u8, (0..256).min_by_key(light).unwrap_or(0) as u8)
}

/// The city, the same file for every machine.
fn city() -> Result<City, String> {
    City::read(include_bytes!("../../render/data/downtown.oca")).map_err(|e| format!("{e:?}"))
}
fn screen(width: usize, height: usize, vesa: bool) -> Result<Screen, String> {
    let screen = match (width, height) {
        (320, 200) => return Ok(Screen::vga()),
        _ if vesa => Screen::vesa(width, height),
        _ => Screen::svga(width, height),
    };
    screen.map_err(|e| e.to_string())
}

fn main() -> Result<std::process::ExitCode, String> {
    let begin = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |word: &str| args.iter().any(|a| a.eq_ignore_ascii_case(word));
    let after = |word: &str| args.iter().position(|a| a.eq_ignore_ascii_case(word)).and_then(|i| args.get(i + 1));
    let number = |word: &str, other: u32| after(word).map_or(Ok(other), |n| n.parse().map_err(|_| format!("{word} needs a number")));
    let log = after("log").cloned();
    if has("check") {
        return check(log.as_deref());
    }
    // One more than asked for, because the first is not counted.
    let limit = number("frames", u32::MAX - 1)?.saturating_add(1);
    let first = (number("view", 1)? as usize).clamp(1, 5) - 1;
    let size = args.iter().find_map(|a| a.split_once(['x', 'X']).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))));
    let (mut width, mut height): (usize, usize) = size.unwrap_or((320, 200));
    let mut asked = format!("{width}x{height}");

    let city = city()?;
    let mut card = None;
    if has("glide") || has("/glide") {
        let size = size.unwrap_or((640, 480));
        match Glide::open(glide::dos::Setup { size: (size.0 as u32, size.1 as u32), w_buffer: !has("zbuffer"), dither: true }, |_| ()) {
            Ok(found) => {
                (width, height) = size;
                asked = format!("{width}x{height}");
                let mut gl = city_glide::Glide::new(found);
                gl.smooth = !has("points");
                card = Some(OnCard { gl, scene: None });
            }
            Err(e) => println!("{e}\nThe picture will be drawn without it."),
        }
    }
    let screen = card.is_none().then(|| {
        screen(width, height, has("vesa")).unwrap_or_else(|e| {
            println!("No {asked} picture on this machine ({e}). It will be 320x200 instead.");
            (width, height) = (320, 200);
            Screen::vga()
        })
    });
    let mut picture = Picture {
        city,
        front: Front::default(),
        soft: Soft::new(width as i32, height as i32),
        sines: Sines::default(),
        reciprocals: Reciprocals::default(),
        screen,
        card,
        font: Font::rom(),
        low: has("low"),
        parts: [0; 2],
        night: false,
        spent: [Duration::ZERO; 3],
    };
    let now = Instant::now();
    if has("split") {
        // Two readings of the timer for each face cost a little time of their own.
        picture.soft.clock = Some(|| dos_rt::clock::counts() as u32);
    }
    let run = Run { limit, dump: after("dump").cloned(), log, asked, begin, start: now, frames: 0, recent: (now, 0), label: String::new(), left_draw: now, rules: Duration::ZERO, last: Vec::new() };
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, InputPlugin, dos_bevy::DosInputPlugin))
        .insert_non_send(picture)
        .insert_resource(FirstView(first))
        .insert_resource(run)
        .add_systems(Startup, setup)
        .add_systems(Update, (fly, drive))
        .add_systems(Last, draw)
        .add_systems(Last, report.after(draw).run_if(|m: MessageReader<AppExit>| !m.is_empty()));
    if limit < u32::MAX {
        // The same pictures on every machine, whatever its speed.
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_millis(33)));
    }
    app.run();
    Ok(std::process::ExitCode::SUCCESS)
}

/// To the text screen or wherever the output goes, and to a file.
fn tell(text: &str, log: Option<&str>) {
    // Back to text first, or the lines would land in the picture.
    dos::screen::text_mode();
    print!("{text}");
    if let Some(Err(e)) = log.map(|file| std::fs::write(file, text)) {
        println!("{}: {e}", log.unwrap_or_default());
    }
}
fn ms(d: Duration, frames: u32) -> f32 {
    d.as_secs_f32() * 1000.0 / frames.max(1) as f32
}
const BUILD: &str = match option_env!("RUST_DOS_TARGET") {
    Some(name) => name,
    None => "unknown",
};

/// One `name=value` a line, for people and scripts.
fn report(picture: NonSend<Picture>, run: Res<Run>, movers: Query<&Mover>) {
    let total = run.start.elapsed();
    if let Some(card) = &picture.card {
        return report_card(&picture, card, &run, total);
    }
    let Some(screen) = &picture.screen else { return };
    let Mode { width, height, number, .. } = screen.mode();
    let card = screen.read();
    if let Some(file) = &run.dump {
        let palette = &picture.city.looks[picture.night as usize].palette;
        let _ = std::fs::write(file, bmp(width, height, palette, &card));
    }
    let [finding, drawing, copying] = picture.spent;
    let (frames, start) = (run.frames.saturating_sub(1), run.start - run.begin);
    let speed = (width * height) as f32 * frames as f32 / 1024.0 / copying.as_secs_f32().max(1e-6);
    let mut t = String::new();
    let _ = writeln!(t, "program=CITY\nbuild={BUILD}\nasked={}\nsize={width}x{height}\nscreen={}\nmode={number:X}h", run.asked, screen.mode().name());
    let _ = writeln!(t, "detail={}\nmovers={}", if picture.low { "low" } else { "full" }, movers.iter().count());
    let _ = writeln!(t, "start_ms={}\nframes={frames}\nms={}\nfps={:.2}", start.as_millis(), total.as_millis(), frames as f32 / total.as_secs_f32());
    let _ = writeln!(t, "frame_rules_ms={:.2}\nframe_finding_ms={:.2}\nframe_drawing_ms={:.2}\nframe_copying_ms={:.2}", ms(run.rules, frames), ms(finding, frames), ms(drawing, frames), ms(copying, frames));
    if picture.soft.clock.is_some() {
        let [edges, filling] = picture.parts.map(|n| n as f32 / 1193.182 / frames.max(1) as f32);
        let _ = writeln!(t, "frame_edges_ms={edges:.2}\nframe_filling_ms={filling:.2}");
    }
    let _ = writeln!(t, "copy_kb_per_s={speed:.0}\nlast_drawn={:08x}\nlast_on_card={:08x}", pictures::crc(picture.soft.pixels.iter().copied()), pictures::crc(card));
    let w = &picture.soft.work;
    let _ = writeln!(t, "last_faces={}\nlast_rows={}\nlast_runs={}\nlast_pieces={}\nlast_textured_pixels={}\nlast_flat_pixels={}\nlast_open_pixels={}", w.faces, w.rows, w.runs, w.pieces, w.textured, w.flat, w.sky);
    tell(&t, run.log.as_deref());
}

/// The same for a 3D card.
fn report_card(picture: &Picture, OnCard { gl, .. }: &OnCard, run: &Run, total: Duration) {
    let (width, height) = gl.card.size();
    if let Some(file) = &run.dump {
        let _ = std::fs::write(file, glide::trial::bmp((width, height), &run.last));
    }
    let [finding, drawing, showing] = picture.spent;
    let (frames, start) = (run.frames.saturating_sub(1), run.start - run.begin);
    let mut t = String::new();
    let _ = writeln!(t, "program=CITY\nbuild={BUILD}\nasked={}\nsize={width}x{height}\nscreen=glide\ndetail={}", run.asked, if picture.low { "low" } else { "full" });
    let _ = writeln!(t, "start_ms={}\nframes={frames}\nms={}\nfps={:.2}", start.as_millis(), total.as_millis(), frames as f32 / total.as_secs_f32());
    let _ = writeln!(t, "frame_rules_ms={:.2}\nframe_finding_ms={:.2}\nframe_drawing_ms={:.2}\nframe_showing_ms={:.2}", ms(run.rules, frames), ms(finding, frames), ms(drawing, frames), ms(showing, frames));
    let w = &gl.work;
    let _ = writeln!(t, "last_on_card={:08x}\nlast_quads={}\nlast_turned_away={}\nlast_cut={}\nlast_polygons={}\nlast_triangles={}\ntexture_halvings_left_out={}", pictures::crc(run.last.iter().flat_map(|p| p.to_le_bytes())), w.quads, w.turned_away, w.cut, w.polygons, w.triangles, gl.left_out);
    glide::dos::close();
    tell(&t, run.log.as_deref());
}

/// Twenty pictures against a PC's. Those of 8 bits also go to the card and back, if it can show their size.
fn check(log: Option<&str>) -> Result<std::process::ExitCode, String> {
    let city = city()?;
    let mut t = format!("program=CITY check\nbuild={BUILD}\n");
    let mut wrong = 0;
    for five in &pictures::CASES {
        let Case { size: (w, h), kind, .. } = five[0];
        let mut screen = if kind == Kind::Deep { None } else { screen(w as usize, h as usize, false).ok() };
        let name = screen.as_ref().map_or("none", |s| s.mode().name());
        for case in five {
            let start = Instant::now();
            let (sum, pixels) = pictures::draw(&city, case);
            let took = start.elapsed();
            let card = screen.as_mut().zip(pixels).map(|(screen, pixels)| {
                screen.palette(&city.looks[VIEWS[case.view].3 as usize].palette);
                screen.show(&pixels);
                pictures::crc(screen.read())
            });
            let good = sum == case.sum && card.is_none_or(|c| c == case.sum);
            wrong += !good as u32;
            let _ = write!(t, "{} {w}x{h} {kind:?} view {}: {sum:08x}, wanted {:08x}, ", if good { "ok  " } else { "FAIL" }, case.view + 1, case.sum);
            let _ = writeln!(t, "{}, {} ms", card.map_or("not shown".into(), |c| format!("{name} card {c:08x}")), took.as_millis());
        }
    }
    let _ = writeln!(t, "{} passed, {wrong} failed", 20 - wrong);
    tell(&t, log);
    Ok(if wrong == 0 { std::process::ExitCode::SUCCESS } else { std::process::ExitCode::FAILURE })
}
