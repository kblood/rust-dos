//! Keyboard and mouse of a DOS machine as Bevy input: what `bevy_winit` does on a PC. Add it after `InputPlugin`.
use bevy::input::{
    ButtonState, InputSystems,
    keyboard::{Key as Logical, KeyboardInput},
    mouse::{MouseButtonInput, MouseMotion},
};
use bevy::prelude::*;
use dos::keyboard::{Key, Keyboard};
use dos::mouse::{Motion, Mouse};

pub struct DosInputPlugin;

impl Plugin for DosInputPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreUpdate, read_devices.before(InputSystems));
        if let Some(k) = Keyboard::new() {
            app.insert_non_send(k);
        }
        if let Some(m) = Mouse::new() {
            app.insert_non_send(m);
        }
    }
}

fn read_devices(
    keyboard: Option<NonSendMut<Keyboard>>,
    mouse: Option<NonSendMut<Mouse>>,
    mut last: Local<Motion>,
    mut keys: MessageWriter<KeyboardInput>,
    mut buttons: MessageWriter<MouseButtonInput>,
    mut moved: MessageWriter<MouseMotion>,
) {
    // There is no window; Bevy only carries this along.
    let window = Entity::PLACEHOLDER;
    let state = |down: bool| if down { ButtonState::Pressed } else { ButtonState::Released };
    if let Some(mut k) = keyboard {
        while let Some(event) = k.poll() {
            let (key_code, logical_key) = translate(event.key);
            keys.write(KeyboardInput { key_code, logical_key, state: state(event.pressed), text: None, repeat: event.repeat, window });
        }
    }
    if let Some(mut m) = mouse {
        let now = m.motion();
        if (now.x, now.y) != (0, 0) {
            moved.write(MouseMotion { delta: Vec2::new(now.x as f32, now.y as f32) });
        }
        for (button, was, is) in
            [(MouseButton::Left, last.left, now.left), (MouseButton::Right, last.right, now.right), (MouseButton::Middle, last.middle, now.middle)]
        {
            if was != is {
                buttons.write(MouseButtonInput { button, state: state(is), window });
            }
        }
        *last = now;
    }
}

/// The key by its place, and what it means on a US keyboard.
#[rustfmt::skip]
pub fn translate(key: Key) -> (KeyCode, Logical) {
    use KeyCode::*;
    let letter = |code: KeyCode, c: &str| (code, Logical::Character(c.into()));
    match key.0 {
        0x01 => (Escape, Logical::Escape), 0x0E => (Backspace, Logical::Backspace), 0x0F => (Tab, Logical::Tab),
        0x1C => (Enter, Logical::Enter), 0x9C => (NumpadEnter, Logical::Enter), 0x39 => (Space, Logical::Space),
        0x1D => (ControlLeft, Logical::Control), 0x9D => (ControlRight, Logical::Control),
        0x2A => (ShiftLeft, Logical::Shift), 0x36 => (ShiftRight, Logical::Shift),
        0x38 => (AltLeft, Logical::Alt), 0xB8 => (AltRight, Logical::AltGraph), 0x3A => (CapsLock, Logical::CapsLock),
        0x02 => letter(Digit1, "1"), 0x03 => letter(Digit2, "2"), 0x04 => letter(Digit3, "3"), 0x05 => letter(Digit4, "4"),
        0x06 => letter(Digit5, "5"), 0x07 => letter(Digit6, "6"), 0x08 => letter(Digit7, "7"), 0x09 => letter(Digit8, "8"),
        0x0A => letter(Digit9, "9"), 0x0B => letter(Digit0, "0"), 0x0C => letter(Minus, "-"), 0x0D => letter(Equal, "="),
        0x10 => letter(KeyQ, "q"), 0x11 => letter(KeyW, "w"), 0x12 => letter(KeyE, "e"), 0x13 => letter(KeyR, "r"),
        0x14 => letter(KeyT, "t"), 0x15 => letter(KeyY, "y"), 0x16 => letter(KeyU, "u"), 0x17 => letter(KeyI, "i"),
        0x18 => letter(KeyO, "o"), 0x19 => letter(KeyP, "p"), 0x1A => letter(BracketLeft, "["), 0x1B => letter(BracketRight, "]"),
        0x1E => letter(KeyA, "a"), 0x1F => letter(KeyS, "s"), 0x20 => letter(KeyD, "d"), 0x21 => letter(KeyF, "f"),
        0x22 => letter(KeyG, "g"), 0x23 => letter(KeyH, "h"), 0x24 => letter(KeyJ, "j"), 0x25 => letter(KeyK, "k"),
        0x26 => letter(KeyL, "l"), 0x27 => letter(Semicolon, ";"), 0x28 => letter(Quote, "'"), 0x29 => letter(Backquote, "`"),
        0x2B => letter(Backslash, "\\"), 0x2C => letter(KeyZ, "z"), 0x2D => letter(KeyX, "x"), 0x2E => letter(KeyC, "c"),
        0x2F => letter(KeyV, "v"), 0x30 => letter(KeyB, "b"), 0x31 => letter(KeyN, "n"), 0x32 => letter(KeyM, "m"),
        0x33 => letter(Comma, ","), 0x34 => letter(Period, "."), 0x35 => letter(Slash, "/"),
        0x3B => (F1, Logical::F1), 0x3C => (F2, Logical::F2), 0x3D => (F3, Logical::F3), 0x3E => (F4, Logical::F4),
        0x3F => (F5, Logical::F5), 0x40 => (F6, Logical::F6), 0x41 => (F7, Logical::F7), 0x42 => (F8, Logical::F8),
        0x43 => (F9, Logical::F9), 0x44 => (F10, Logical::F10), 0x57 => (F11, Logical::F11), 0x58 => (F12, Logical::F12),
        0xC7 => (Home, Logical::Home), 0xC8 => (ArrowUp, Logical::ArrowUp), 0xC9 => (PageUp, Logical::PageUp),
        0xCB => (ArrowLeft, Logical::ArrowLeft), 0xCD => (ArrowRight, Logical::ArrowRight), 0xCF => (End, Logical::End),
        0xD0 => (ArrowDown, Logical::ArrowDown), 0xD1 => (PageDown, Logical::PageDown),
        0xD2 => (Insert, Logical::Insert), 0xD3 => (Delete, Logical::Delete),
        other => (Unidentified(bevy::input::keyboard::NativeKeyCode::Windows(other as u16)), Logical::Dead(None)),
    }
}
