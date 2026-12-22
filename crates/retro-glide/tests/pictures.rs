//! The renderer's own small scene on a card made of Rust, held against the software renderer's picture.
#[path = "../../../../bevy-retro/crates/draw/tests/scene/mod.rs"]
mod scene;
use glide::paper::Paper;
use retro_draw::{gl::Gl, soft::Soft, turn::Turn};
use retro_glide::{FogBy, Glide};
use scene::{keep, load, scene};

/// How far two pictures are apart on average, from 0 to 255.
fn apart(a: &[u16], b: &[u16]) -> f32 {
    let parts = |p: u16| [(p >> 11) << 3, (p >> 5 & 63) << 2, (p & 31) << 3];
    let sum: u32 = a.iter().zip(b).flat_map(|(a, b)| parts(*a).into_iter().zip(parts(*b))).map(|(a, b)| a.abs_diff(b) as u32).sum();
    sum as f32 / a.len() as f32 / 3.0
}

fn draw(strength: f32, fog: FogBy) {
    let mut paper = Paper::new(320, 200, 2 << 20);
    paper.fog_strength = strength;
    let (mut card, mut soft) = (Turn::new(Glide::new(paper)), Turn::new(Soft::new(320, 200)));
    load(&mut card);
    load(&mut soft);
    // The software renderer makes its palette from what it saw, so its first picture is still poor.
    scene(&mut soft, 0.0);
    soft.end();
    for (i, turned) in [0.0, 0.3, -0.5, 3.0].into_iter().enumerate() {
        scene(&mut card, turned);
        scene(&mut soft, turned);
        let (a, b) = (card.read().unwrap(), soft.read().unwrap());
        keep(&format!("glide-{fog:?}-{i}"), 320, &a);
        println!("{i}: {} {:?}", apart(&a, &b), card.told());
        keep(&format!("glide-soft-{i}"), 320, &b);
        assert!(apart(&a, &b) < 5.0, "picture {i} is {} off", apart(&a, &b));
        card.end();
        soft.end();
    }
    assert_eq!(card.fill.fog_by, Some(fog));
    assert_eq!(card.fill.left_out, 0);
}

#[test]
fn looks_like_the_software_renderer() {
    draw(1.0, FogBy::Table);
}
#[test]
fn a_card_with_a_wrong_table_gets_fog_by_corners() {
    draw(0.4, FogBy::Corner);
    // Fog that does nothing at all.
    draw(0.0, FogBy::Corner);
}
#[test]
fn little_memory_makes_textures_smaller() {
    let mut card = Turn::new(Glide::new(Paper::new(320, 200, 8 << 10)));
    load(&mut card);
    scene(&mut card, 0.0);
    assert!(card.fill.left_out > 0);
}
