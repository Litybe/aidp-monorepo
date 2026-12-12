//! xterm byte sequence of a key press, from a DOM `KeyboardEvent.key` (text keys travel as text).
use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
pub struct KeyEv {
    pub key: String,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub shift: bool,
}

pub fn key_bytes(k: &KeyEv, app: bool) -> Option<Vec<u8>> {
    let m = 1 + k.shift as u8 + 2 * k.alt as u8 + 4 * k.ctrl as u8;
    let csi = |c: char| -> Vec<u8> {
        if m > 1 {
            format!("\x1b[1;{m}{c}").into_bytes()
        } else if app {
            format!("\x1bO{c}").into_bytes()
        } else {
            format!("\x1b[{c}").into_bytes()
        }
    };
    // F1-F4: SS3 alone, CSI 1;m with modifiers.
    let ss3 = |c: char| -> Vec<u8> {
        if m > 1 {
            format!("\x1b[1;{m}{c}").into_bytes()
        } else {
            format!("\x1bO{c}").into_bytes()
        }
    };
    let tilde = |n: u8| format!("\x1b[{n}~").into_bytes();
    Some(match k.key.as_str() {
        "Enter" if k.shift || k.alt => b"\x1b\r".to_vec(),
        "Enter" => b"\r".to_vec(),
        "Backspace" if k.alt => b"\x1b\x7f".to_vec(),
        "Backspace" if k.ctrl => vec![0x17],
        "Backspace" => vec![0x7f],
        "Tab" if k.shift => b"\x1b[Z".to_vec(),
        "Tab" => b"\t".to_vec(),
        "Escape" => vec![0x1b],
        "ArrowUp" => csi('A'),
        "ArrowDown" => csi('B'),
        "ArrowRight" => csi('C'),
        "ArrowLeft" => csi('D'),
        "Home" => csi('H'),
        "End" => csi('F'),
        "PageUp" => tilde(5),
        "PageDown" => tilde(6),
        "Insert" => tilde(2),
        "Delete" => tilde(3),
        "F1" => ss3('P'),
        "F2" => ss3('Q'),
        "F3" => ss3('R'),
        "F4" => ss3('S'),
        "F5" => tilde(15),
        "F6" => tilde(17),
        "F7" => tilde(18),
        "F8" => tilde(19),
        "F9" => tilde(20),
        "F10" => tilde(21),
        "F11" => tilde(23),
        "F12" => tilde(24),
        s => {
            let mut it = s.chars();
            let c = it.next().filter(|_| it.next().is_none())?;
            if k.alt && !k.ctrl {
                format!("\x1b{c}").into_bytes()
            } else if k.ctrl && !k.alt {
                match c.to_ascii_lowercase() {
                    l @ 'a'..='z' => vec![l as u8 - b'a' + 1],
                    '[' => vec![0x1b],
                    '\\' => vec![0x1c],
                    ']' => vec![0x1d],
                    ' ' | '@' => vec![0],
                    '-' | '/' => vec![0x1f],
                    _ => return None,
                }
            } else {
                return None;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(key: &str, ctrl: bool, alt: bool, shift: bool) -> KeyEv {
        KeyEv {
            key: key.into(),
            ctrl,
            alt,
            shift,
        }
    }

    #[test]
    fn keys() {
        let n = |s| k(s, false, false, false);
        assert_eq!(key_bytes(&n("Enter"), false), Some(b"\r".to_vec()));
        assert_eq!(key_bytes(&n("ArrowUp"), true), Some(b"\x1bOA".to_vec()));
        assert_eq!(key_bytes(&n("ArrowUp"), false), Some(b"\x1b[A".to_vec()));
        assert_eq!(key_bytes(&k("c", true, false, false), false), Some(vec![3]));
        assert_eq!(key_bytes(&n("c"), false), None);
        assert_eq!(
            key_bytes(&k("ArrowLeft", true, false, false), false),
            Some(b"\x1b[1;5D".to_vec())
        );
        assert_eq!(
            key_bytes(&k("b", false, true, false), false),
            Some(b"\x1bb".to_vec())
        );
        assert_eq!(
            key_bytes(&k("Tab", false, false, true), false),
            Some(b"\x1b[Z".to_vec())
        );
        assert_eq!(key_bytes(&n("Shift"), false), None);
        let enter = |c, a, s| key_bytes(&k("Enter", c, a, s), false);
        assert_eq!(enter(false, false, true), Some(b"\x1b\r".to_vec()));
        assert_eq!(enter(false, true, false), Some(b"\x1b\r".to_vec()));
        assert_eq!(
            key_bytes(&k("Backspace", false, true, false), false),
            Some(b"\x1b\x7f".to_vec())
        );
        assert_eq!(
            key_bytes(&k("Backspace", true, false, false), false),
            Some(vec![0x17])
        );
        assert_eq!(key_bytes(&n("F1"), false), Some(b"\x1bOP".to_vec()));
        assert_eq!(
            key_bytes(&k("F2", true, false, false), false),
            Some(b"\x1b[1;5Q".to_vec())
        );
        assert_eq!(
            key_bytes(&k("-", true, false, false), false),
            Some(vec![0x1f])
        );
        assert_eq!(
            key_bytes(&k("/", true, false, false), false),
            Some(vec![0x1f])
        );
    }
}
