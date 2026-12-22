//! Bevy itself on DOS: its schedules, ECS, states, observers, messages, transforms, input and real clock, checked.
//! Returns 0 only when every part did what it should.
use bevy::app::ScheduleRunnerPlugin;
use bevy::input::{ButtonState, InputPlugin, keyboard::{Key, KeyboardInput}};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
#[cfg(target_os = "dos")]
use dos_rt as _;
use std::time::{Duration, Instant};

#[derive(Component)]
struct Speed(Vec3);
#[derive(Component)]
struct Turret;
#[derive(Message)]
struct Arrived(Entity);
#[derive(Event)]
struct Shot(Vec3);
#[derive(Resource, Default)]
struct Seen {
    frames: u32,
    arrived: u32,
    shots: u32,
    entered: u32,
    space: u32,
}
#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
enum Stage {
    #[default]
    Loading,
    Playing,
}

fn drive(mut cars: Query<(Entity, &mut Transform, &Speed)>, time: Res<Time>, mut arrived: MessageWriter<Arrived>) {
    for (car, mut at, speed) in &mut cars {
        at.translation += speed.0 * time.delta_secs();
        at.rotate_y(time.delta_secs());
        if at.translation.x > 5.0 {
            arrived.write(Arrived(car));
        }
    }
}
fn arrive(mut arrived: MessageReader<Arrived>, mut seen: ResMut<Seen>, mut commands: Commands) {
    for a in arrived.read() {
        seen.arrived += 1;
        commands.entity(a.0).despawn();
        commands.trigger(Shot(Vec3::Y));
    }
}

fn main() -> AppExit {
    let start = Instant::now();
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(Duration::from_millis(20))),
        StatesPlugin,
        TransformPlugin,
        InputPlugin,
    ))
    .init_resource::<Seen>()
    .init_state::<Stage>()
    .add_message::<Arrived>()
    .add_observer(|shot: On<Shot>, mut seen: ResMut<Seen>| seen.shots += shot.0.y as u32)
    .add_systems(Startup, |mut commands: Commands, mut next: ResMut<NextState<Stage>>| {
        for i in 0..50 {
            commands
                .spawn((Transform::from_xyz(0.0, 0.0, i as f32), Speed(Vec3::X * (4.0 + i as f32))))
                .with_child((Transform::from_xyz(0.0, 2.0, 0.0), Turret));
        }
        commands.spawn((Transform::from_xyz(1.0, 2.0, 3.0), Children::spawn_one((Transform::from_xyz(0.0, 2.0, 0.0), Turret))));
        next.set(Stage::Playing);
    })
    .add_systems(OnEnter(Stage::Playing), |mut seen: ResMut<Seen>| seen.entered += 1)
    .add_systems(Update, (drive, arrive).chain().run_if(in_state(Stage::Playing)))
    .add_systems(PreUpdate, (|mut keys: MessageWriter<KeyboardInput>, seen: Res<Seen>| {
        if seen.frames == 10 {
            keys.write(KeyboardInput { key_code: KeyCode::Space, logical_key: Key::Space, state: ButtonState::Pressed, text: None, repeat: false, window: Entity::PLACEHOLDER });
        }
    }).before(bevy::input::InputSystems))
    .add_systems(Last, |mut seen: ResMut<Seen>, time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, left: Query<&GlobalTransform, With<Turret>>, mut exit: MessageWriter<AppExit>| {
        seen.frames += 1;
        seen.space += keys.just_pressed(KeyCode::Space) as u32;
        if time.elapsed_secs() < 2.0 {
            return;
        }
        println!("{} frames in {:.2} s, {} arrived, {} shots, {} turrets left", seen.frames, time.elapsed_secs(), seen.arrived, seen.shots, left.iter().count());
        let still = left.iter().next().map(|t| t.translation());
        let checks = [
            ("the state was entered once", seen.entered == 1),
            ("50 cars arrived and were despawned with their children", seen.arrived == 50 && left.iter().count() == 1),
            ("observers ran", seen.shots == 50),
            ("one key press", seen.space == 1),
            ("child transforms follow their parent", still == Some(Vec3::new(1.0, 4.0, 3.0))),
        ];
        for (name, good) in checks {
            println!("{} {name}", if good { "ok  " } else { "FAIL" });
        }
        exit.write(if checks.iter().all(|c| c.1) { AppExit::Success } else { AppExit::error() });
    });
    println!("Bevy app built in {} ms", start.elapsed().as_millis());
    app.run()
}
