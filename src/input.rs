//! Keys and mouse as the bytes programs expect (xterm).

use alacritty_terminal::term::TermMode;
use eframe::egui::{Key, Modifiers};

/// None: it is an ordinary letter, which arrives as text
pub fn key(k: Key, m: Modifiers, mode: TermMode) -> Option<Vec<u8>> {
    let n = 1 + m.shift as u8 + 2 * m.alt as u8 + 4 * m.ctrl as u8;
    let app = mode.contains(TermMode::APP_CURSOR);
    let esc = |s: &str| if m.alt { format!("\x1b{s}").into_bytes() } else { s.as_bytes().to_vec() };
    let letter = |c: char| if n > 1 { format!("\x1b[1;{n}{c}") } else if app { format!("\x1bO{c}") } else { format!("\x1b[{c}") };
    let function = |c: char| if n > 1 { format!("\x1b[1;{n}{c}") } else { format!("\x1bO{c}") };
    let tilde = |c: u8| if n > 1 { format!("\x1b[{c};{n}~") } else { format!("\x1b[{c}~") };
    let s = match k {
        Key::ArrowUp => letter('A'), Key::ArrowDown => letter('B'), Key::ArrowRight => letter('C'), Key::ArrowLeft => letter('D'),
        Key::Home => letter('H'), Key::End => letter('F'),
        Key::Insert => tilde(2), Key::Delete => tilde(3), Key::PageUp => tilde(5), Key::PageDown => tilde(6),
        Key::F1 => function('P'), Key::F2 => function('Q'), Key::F3 => function('R'), Key::F4 => function('S'),
        Key::F5 => tilde(15), Key::F6 => tilde(17), Key::F7 => tilde(18), Key::F8 => tilde(19), Key::F9 => tilde(20), Key::F10 => tilde(21), Key::F11 => tilde(23), Key::F12 => tilde(24),
        Key::Enter => return Some(esc("\r")),
        Key::Escape => return Some(esc("\x1b")),
        Key::Tab => return Some(if m.shift { b"\x1b[Z".to_vec() } else { esc("\t") }),
        Key::Backspace => return Some(esc(if m.ctrl { "\x08" } else { "\x7f" })),
        Key::Space if m.ctrl => return Some(esc("\0")),
        _ if m.ctrl => {
            let name = k.symbol_or_name();
            let c = match (k, name.as_bytes()) {
                (_, [c @ b'A'..=b'Z']) => c & 0x1f,
                (Key::OpenBracket | Key::Num3, _) => 0x1b, (Key::Backslash | Key::Num4, _) => 0x1c, (Key::CloseBracket | Key::Num5, _) => 0x1d,
                (Key::Num6, _) => 0x1e, (Key::Minus | Key::Slash | Key::Num7, _) => 0x1f, (Key::Num8, _) => 0x7f, (Key::Num2, _) => 0,
                _ => return None,
            };
            return Some(if m.alt { vec![0x1b, c] } else { vec![c] });
        }
        _ => return None,
    };
    Some(s.into_bytes())
}

/// `button`: 0 left, 1 middle, 2 right, 3 none, 64 up and 65 down on the wheel
pub fn mouse(button: u8, col: usize, row: usize, pressed: bool, moved: bool, m: Modifiers, mode: TermMode) -> Vec<u8> {
    let b = button + 32 * moved as u8 + 4 * m.shift as u8 + 8 * m.alt as u8 + 16 * m.ctrl as u8;
    if mode.contains(TermMode::SGR_MOUSE) { return format!("\x1b[<{b};{};{}{}", col + 1, row + 1, if pressed { 'M' } else { 'm' }).into_bytes(); }
    // the old way knows neither which button was let go nor places beyond 223
    let b = if pressed { b } else { b | 3 };
    if col > 222 || row > 222 { return Vec::new(); }
    vec![0x1b, b'[', b'M', 32 + b, 33 + col as u8, 33 + row as u8]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn like_xterm() {
        let (no, ctrl, alt, shift) = (Modifiers::NONE, Modifiers { ctrl: true, command: true, ..Modifiers::NONE }, Modifiers::ALT, Modifiers::SHIFT);
        let k = |k, m, mode| String::from_utf8(key(k, m, mode).unwrap()).unwrap();
        assert_eq!(k(Key::ArrowUp, no, TermMode::NONE), "\x1b[A");
        assert_eq!(k(Key::ArrowUp, no, TermMode::APP_CURSOR), "\x1bOA");
        assert_eq!(k(Key::ArrowRight, ctrl, TermMode::APP_CURSOR), "\x1b[1;5C");
        assert_eq!(k(Key::C, ctrl, TermMode::NONE), "\x03");
        assert_eq!(k(Key::Z, ctrl, TermMode::NONE), "\x1a");
        assert_eq!(k(Key::OpenBracket, ctrl, TermMode::NONE), "\x1b");
        assert_eq!(k(Key::Backspace, alt, TermMode::NONE), "\x1b\x7f");
        assert_eq!(k(Key::Tab, shift, TermMode::NONE), "\x1b[Z");
        assert_eq!(k(Key::Delete, shift, TermMode::NONE), "\x1b[3;2~");
        assert_eq!(k(Key::F5, no, TermMode::NONE), "\x1b[15~");
        assert!(key(Key::A, no, TermMode::NONE).is_none());
        assert_eq!(mouse(0, 4, 2, true, false, no, TermMode::SGR_MOUSE), b"\x1b[<0;5;3M");
        assert_eq!(mouse(0, 4, 2, false, false, no, TermMode::NONE), b"\x1b[M#%#");
        assert!(mouse(0, 300, 2, true, false, no, TermMode::NONE).is_empty());
    }
}
