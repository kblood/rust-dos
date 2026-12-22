//! MS-DOS as bevy-retro's machine. Every part gives itself back when the program ends, also after a panic.
use dos::{
    joystick::{Joystick, Stick},
    keyboard::Keyboard,
    mouse::{Motion, Mouse},
    opl::{Opl, Timbre},
    screen::{self, Screen},
};
use dos_getrandom as _;
use dos_rt::{archive, threads};
use glide::dos::{Error, Glide, Setup};
use retro_draw::turn::Turn;
use retro_platform::{Button, Event, Key, Machine, Opened, PadButton, Picture, Tone, Wanted, Wave};
use std::path::PathBuf;

/// All files of the game in one, with long names; `retro build dos` makes it from the game's `assets` folder.
const ARCHIVE: &str = "ASSETS.DAT";
const FOLDER: &str = "ASSETS";

pub fn machine() -> Box<dyn Machine> {
    // Bevy asks for threads in a few places; here they run one after the other.
    threads::in_turn(true);
    if !mounted() {
        _ = archive::mount(ARCHIVE.as_bytes(), FOLDER.as_bytes());
    }
    Box::new(Dos::default())
}
/// `machine` may be asked for more than once.
fn mounted() -> bool {
    static DONE: dos_rt::Global<bool> = dos_rt::Global::new(false);
    let was = DONE.read();
    DONE.write(true);
    was
}

#[derive(Default)]
struct Dos {
    screen: Option<Screen>,
    keyboard: Option<Keyboard>,
    mouse: Option<Mouse>,
    buttons: Motion,
    joystick: Option<Joystick>,
    stick: Stick,
    opl: Option<Opl>,
    card: bool,
}

impl Machine for Dos {
    fn open(&mut self, wanted: &Wanted) -> Result<Opened, String> {
        let opened = |width, height, card, name| Opened { width, height, card, aspect: 4.0 / 3.0, name };
        if wanted.blind {
            return Ok(opened(wanted.width, wanted.height, None, format!("none {}x{}", wanted.width, wanted.height)));
        }
        self.keyboard = Keyboard::new();
        self.mouse = Mouse::new();
        self.joystick = Joystick::new();
        self.opl = Opl::new();
        if wanted.card {
            // Cards of that kind begin at 640x480, and small pictures cost them no less.
            let size = if wanted.width >= 800 { (800, 600) } else { (640, 480) };
            match Glide::open(Setup { size, ..Setup::default() }, |_| ()) {
                Ok(card) => {
                    self.card = true;
                    let gl = Turn::new(retro_glide::Glide::new(card));
                    return Ok(opened(size.0 as u16, size.1 as u16, Some(Box::new(gl)), format!("Glide {}x{}", size.0, size.1)));
                }
                // The usual case, and no reason for words.
                Err(Error::NoDriver) => {}
                Err(e) => eprintln!("{e} Drawing without it."),
            }
        }
        let (w, h) = (wanted.width as usize, wanted.height as usize);
        // Every VGA has this one; anything else needs a card that is known, or a VESA BIOS.
        let screen = if w <= 320 && h <= 240 { Screen::vga() } else { Screen::svga(w, h).or_else(|_| Screen::svga(640, 480)).unwrap_or_else(|_| Screen::vga()) };
        let mode = screen.mode();
        self.screen = Some(screen);
        Ok(opened(mode.width as u16, mode.height as u16, None, format!("{} {}x{}", mode.name(), mode.width, mode.height)))
    }

    fn events(&mut self, out: &mut Vec<Event>) {
        while let Some(e) = self.keyboard.as_mut().and_then(Keyboard::poll) {
            if let Some(key) = key(e.key.0).filter(|_| !e.repeat) {
                out.push(Event::Key { key, down: e.pressed });
            }
        }
        if let Some(mouse) = &mut self.mouse {
            let (now, was) = (mouse.motion(), self.buttons);
            if (now.x, now.y) != (0, 0) {
                out.push(Event::Move { x: now.x as i32, y: now.y as i32 });
            }
            for (button, was, is) in
                [(Button::Left, was.left, now.left), (Button::Right, was.right, now.right), (Button::Middle, was.middle, now.middle)]
            {
                if was != is {
                    out.push(Event::Button { button, down: is });
                }
            }
            self.buttons = now;
        }
        if let Some(joystick) = &mut self.joystick {
            let (now, was) = (joystick.read(), self.stick);
            if (now.x, now.y) != (was.x, was.y) {
                out.push(Event::Stick { pad: 0, x: now.x, y: -now.y });
            }
            for (i, button) in [PadButton::South, PadButton::East, PadButton::West, PadButton::North].into_iter().enumerate() {
                if now.buttons[i] != was.buttons[i] {
                    out.push(Event::Pad { pad: 0, button, down: now.buttons[i] });
                }
            }
            self.stick = now;
        }
    }

    fn show(&mut self, picture: &Picture) {
        let Some(screen) = &mut self.screen else { return };
        if picture.wait {
            screen.wait_retrace();
        }
        if picture.new_palette {
            screen.palette(picture.palette.as_flattened());
        }
        screen.show(picture.pixels);
    }

    fn tone(&mut self, voice: u8, tone: Option<Tone>) {
        let Some(opl) = &mut self.opl else { return };
        match tone {
            Some(t) => {
                let timbre = match t.wave {
                    Wave::Square => Timbre::Square,
                    Wave::Soft => Timbre::Soft,
                    Wave::Saw => Timbre::Saw,
                    Wave::Noise => Timbre::Noise,
                };
                opl.play(voice, t.hz, t.volume, timbre);
            }
            None => opl.stop(voice),
        }
    }

    fn assets(&self) -> PathBuf {
        FOLDER.into()
    }

    fn close(&mut self) {
        (self.keyboard, self.mouse, self.joystick, self.opl) = (None, None, None, None);
        if self.card {
            glide::dos::close();
        }
        if self.screen.take().is_some() || self.card {
            screen::text_mode();
        }
        self.card = false;
    }
}

/// Scan codes from 1 on.
#[rustfmt::skip]
const FROM_1: [Key; 0x53] = {
    use Key::*;
    [
        Escape, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0, Minus, Equal, Backspace, Tab,
        KeyQ, KeyW, KeyE, KeyR, KeyT, KeyY, KeyU, KeyI, KeyO, KeyP, BracketLeft, BracketRight, Enter, ControlLeft,
        KeyA, KeyS, KeyD, KeyF, KeyG, KeyH, KeyJ, KeyK, KeyL, Semicolon, Quote, Backquote, ShiftLeft, Backslash,
        KeyZ, KeyX, KeyC, KeyV, KeyB, KeyN, KeyM, Comma, Period, Slash, ShiftRight, NumpadMultiply, AltLeft, Space, CapsLock,
        // Num Lock and Scroll Lock have no names here; the holes are filtered out below.
        F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, Escape, Escape,
        Numpad7, Numpad8, Numpad9, NumpadSubtract, Numpad4, Numpad5, Numpad6, NumpadAdd, Numpad1, Numpad2, Numpad3, Numpad0, NumpadDecimal,
    ]
};
// Two places that show whether the table has slipped.
const _: () = assert!(matches!(FROM_1[0x38], Key::Space) && matches!(FROM_1[0x52], Key::NumpadDecimal) && matches!(FROM_1[0x3A], Key::F1));

/// A key's place by its scan code; those that send E0 first have bit 7 set.
#[rustfmt::skip]
fn key(code: u8) -> Option<Key> {
    use Key::*;
    Some(match code {
        0x45 | 0x46 => return None,
        0x01..=0x53 => FROM_1[code as usize - 1],
        0x57 => F11, 0x58 => F12,
        0x9C => NumpadEnter, 0x9D => ControlRight, 0xB5 => NumpadDivide, 0xB8 => AltRight,
        0xC7 => Home, 0xC8 => ArrowUp, 0xC9 => PageUp, 0xCB => ArrowLeft, 0xCD => ArrowRight, 0xCF => End, 0xD0 => ArrowDown,
        0xD1 => PageDown, 0xD2 => Insert, 0xD3 => Delete, 0xDB => SuperLeft, 0xDC => SuperRight,
        _ => return None,
    })
}
