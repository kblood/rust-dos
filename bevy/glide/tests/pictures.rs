//! Draws the usual views on a card made of Rust and holds them against the software renderer.
use city_glide::Glide;
use glide::{Card, paper::Paper, trial::{apart, bmp}};
use oc_amiga_render::{city::City, fixed::*, front::*, gl::Scene, soft::{Format, Paint, Soft}};

const W: i32 = 640;
const H: i32 = 480;

#[test]
fn the_card_shows_what_the_software_shows() {
    let city = City::read(include_bytes!("../../render/data/downtown.oca")).unwrap();
    let (sines, r) = (Sines::default(), Reciprocals::default());
    for room in [4 << 20, 1 << 20] {
        for view in 0..5 {
            let eye = pictures::eye(view);
            let mut gl = Glide::new(Paper::new(W as u32, H as u32, room));
            let mut scene = Scene::new(&city, eye.night, &mut gl);
            let v = View::new(eye, W, H, &sines, &r);
            let mut front = Front::default();
            front.look(&city, &v, &mut Work::default());
            scene.draw(&city, &v, &front, &sines, &mut gl);
            let card = gl.card.read();
            let mut soft = Soft::new_16(W, H);
            soft.draw_16(&Paint::new(&city.looks[eye.night as usize], Format::Rgb565), &city, &v, &front, &r, &sines);
            if let Some(dir) = std::env::var_os("PICTURES") {
                for (name, pixels) in [(format!("card{}-{}.bmp", view + 1, room >> 20), &card), (format!("soft{}.bmp", view + 1), &soft.pixels)] {
                    std::fs::write(std::path::Path::new(&dir).join(name), bmp((W as u32, H as u32), pixels)).unwrap();
                }
            }
            // The card's sky has one colour, that of the haze; the software's has more. Everything else must be alike.
            let sky = *card.iter().max_by_key(|&&p| (p == card[W as usize / 2], p)).unwrap();
            let painted = card.iter().zip(&soft.pixels).filter(|p| *p.0 != sky);
            let (all, wrong) = painted.fold((0, 0), |(all, wrong), (a, b)| (all + 1, wrong + (apart(*a, *b) > 60) as u32));
            println!("view {} with {} MB: {:.1} % far apart, {:?}, left out {}", view + 1, room >> 20, wrong as f32 * 100.0 / all as f32, gl.work, gl.left_out);
            // View 3 looks up at walls full of small windows, where the two choose different halvings.
            assert!(wrong * 4 < all, "view {}", view + 1);
            assert_eq!(gl.left_out, (room < 2 << 20) as u32);
        }
    }
}
