use hidapi::HidApi;
use rustedcolor_core::{HidDeviceInfo, HidTransport, NativeHidDevice, RgbColor, RgbController};

#[derive(Clone, Copy, Debug)]
pub struct HidMatch {
    pub vid: u16,
    pub pid: Option<u16>,
    pub interface: Option<i32>,
    pub usage_page: Option<u16>,
    pub usage: Option<u16>,
}

impl HidMatch {
    pub const fn new(
        vid: u16,
        pid: Option<u16>,
        interface: Option<i32>,
        usage_page: Option<u16>,
        usage: Option<u16>,
    ) -> Self {
        Self {
            vid,
            pid,
            interface,
            usage_page,
            usage,
        }
    }

    pub const fn ipu(vid: u16, pid: u16, interface: i32, usage_page: u16, usage: u16) -> Self {
        Self::new(vid, Some(pid), Some(interface), Some(usage_page), Some(usage))
    }

    pub const fn ip(vid: u16, pid: u16, interface: i32, usage_page: u16) -> Self {
        Self::new(vid, Some(pid), Some(interface), Some(usage_page), None)
    }

    pub const fn pu(vid: u16, pid: u16, usage_page: u16, usage: u16) -> Self {
        Self::new(vid, Some(pid), None, Some(usage_page), Some(usage))
    }

    pub const fn page_only(vid: u16, pid: u16, usage_page: u16) -> Self {
        Self::new(vid, Some(pid), None, Some(usage_page), None)
    }

    pub const fn iface(vid: u16, pid: u16, interface: i32) -> Self {
        Self::new(vid, Some(pid), Some(interface), None, None)
    }

    pub const fn pid_only(vid: u16, pid: u16) -> Self {
        Self::new(vid, Some(pid), None, None, None)
    }

    pub fn matches(&self, info: &HidDeviceInfo) -> bool {
        if info.vendor_id != self.vid {
            return false;
        }
        if let Some(pid) = self.pid
            && info.product_id != pid
        {
            return false;
        }
        if let Some(iface) = self.interface
            && info.interface_number != iface
        {
            return false;
        }
        if let Some(up) = self.usage_page
            && info.usage_page != up
        {
            return false;
        }
        if let Some(u) = self.usage
            && info.usage != u
        {
            return false;
        }
        true
    }
}

pub fn open_hid_transport(api: &HidApi, info: &HidDeviceInfo) -> Option<Box<dyn HidTransport>> {
    NativeHidDevice::open_path(api, &info.path)
        .ok()
        .map(|dev| Box::new(dev) as Box<dyn HidTransport>)
}

pub fn detect_matching_hid(
    api: &HidApi,
    devices: &[HidDeviceInfo],
    m: HidMatch,
    mut build: impl FnMut(Box<dyn HidTransport>, &HidDeviceInfo) -> Option<Box<dyn RgbController>>,
) -> Vec<Box<dyn RgbController>> {
    let mut out = Vec::new();
    for info in devices {
        if m.matches(info)
            && let Some(t) = open_hid_transport(api, info)
            && let Some(ctrl) = build(t, info)
        {
            out.push(ctrl);
        }
    }
    out
}

pub fn hid_write_padded<const N: usize>(dev: &dyn HidTransport, payload: &[u8]) -> anyhow::Result<usize> {
    let mut buf = [0u8; N];
    let n = payload.len().min(N);
    buf[..n].copy_from_slice(&payload[..n]);
    dev.write(&buf)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hsv {
    pub hue: u32,
    pub saturation: u8,
    pub value: u8,
}

pub fn rgb2hsv(color: RgbColor) -> Hsv {
    let r = color.r() as i32;
    let g = color.g() as i32;
    let b = color.b() as i32;
    let min_c = r.min(g).min(b);
    let max_c = r.max(g).max(b);
    let delta = max_c - min_c;

    if delta == 0 || max_c == 0 {
        return Hsv {
            hue: 0,
            saturation: 0,
            value: max_c as u8,
        };
    }

    let mut h = if r == max_c {
        ((g - b) * 60) / delta
    } else if g == max_c {
        ((b - r) * 60) / delta + 120
    } else {
        ((r - g) * 60) / delta + 240
    };
    if h < 0 {
        h += 360;
    }

    let sat = ((256 * delta - 8) / max_c).clamp(0, 255) as u8;
    Hsv {
        hue: h as u32,
        saturation: sat,
        value: max_c as u8,
    }
}

pub fn hsv2rgb(hsv: Hsv) -> RgbColor {
    if hsv.saturation == 0 {
        return RgbColor::from_rgb(hsv.value, hsv.value, hsv.value);
    }

    let h = (hsv.hue % 360) as i32;
    let s = hsv.saturation as i32;
    let v = hsv.value as i32;
    let i = h / 60;
    let p = (256 * v - s * v) / 256;

    let (r, g, b) = if (i & 1) != 0 {
        let q = (256 * 60 * v - h * s * v + 60 * s * v * i) / (256 * 60);
        match i {
            1 => (q, v, p),
            3 => (p, q, v),
            _ => (v, p, q),
        }
    } else {
        let t = (256 * 60 * v + h * s * v - 60 * s * v * (i + 1)) / (256 * 60);
        match i {
            0 => (v, t, p),
            2 => (p, v, t),
            _ => (t, p, v),
        }
    };

    RgbColor::from_rgb(
        r.clamp(0, 255) as u8,
        g.clamp(0, 255) as u8,
        b.clamp(0, 255) as u8,
    )
}

#[allow(dead_code)]
pub mod key_names {
    pub const KEY_EN_UNUSED: &str = "";
    pub const ZONE_EN_KEYBOARD: &str = "Keyboard";

    pub const KEY_EN_ESCAPE: &str = "Key: Escape";
    pub const KEY_EN_F1: &str = "Key: F1";
    pub const KEY_EN_F2: &str = "Key: F2";
    pub const KEY_EN_F3: &str = "Key: F3";
    pub const KEY_EN_F4: &str = "Key: F4";
    pub const KEY_EN_F5: &str = "Key: F5";
    pub const KEY_EN_F6: &str = "Key: F6";
    pub const KEY_EN_F7: &str = "Key: F7";
    pub const KEY_EN_F8: &str = "Key: F8";
    pub const KEY_EN_F9: &str = "Key: F9";
    pub const KEY_EN_F10: &str = "Key: F10";
    pub const KEY_EN_F11: &str = "Key: F11";
    pub const KEY_EN_F12: &str = "Key: F12";
    pub const KEY_EN_PRINT_SCREEN: &str = "Key: Print Screen";
    pub const KEY_EN_SCROLL_LOCK: &str = "Key: Scroll Lock";
    pub const KEY_EN_PAUSE_BREAK: &str = "Key: Pause/Break";
    pub const KEY_EN_POWER: &str = "Key: Power";

    pub const KEY_EN_BACK_TICK: &str = "Key: `";
    pub const KEY_EN_1: &str = "Key: 1";
    pub const KEY_EN_2: &str = "Key: 2";
    pub const KEY_EN_3: &str = "Key: 3";
    pub const KEY_EN_4: &str = "Key: 4";
    pub const KEY_EN_5: &str = "Key: 5";
    pub const KEY_EN_6: &str = "Key: 6";
    pub const KEY_EN_7: &str = "Key: 7";
    pub const KEY_EN_8: &str = "Key: 8";
    pub const KEY_EN_9: &str = "Key: 9";
    pub const KEY_EN_0: &str = "Key: 0";
    pub const KEY_EN_MINUS: &str = "Key: -";
    pub const KEY_EN_PLUS: &str = "Key: +";
    pub const KEY_EN_EQUALS: &str = "Key: =";
    pub const KEY_EN_BACKSPACE: &str = "Key: Backspace";
    pub const KEY_EN_INSERT: &str = "Key: Insert";
    pub const KEY_EN_HOME: &str = "Key: Home";
    pub const KEY_EN_PAGE_UP: &str = "Key: Page Up";

    pub const KEY_EN_TAB: &str = "Key: Tab";
    pub const KEY_EN_Q: &str = "Key: Q";
    pub const KEY_EN_W: &str = "Key: W";
    pub const KEY_EN_E: &str = "Key: E";
    pub const KEY_EN_R: &str = "Key: R";
    pub const KEY_EN_T: &str = "Key: T";
    pub const KEY_EN_Y: &str = "Key: Y";
    pub const KEY_EN_U: &str = "Key: U";
    pub const KEY_EN_I: &str = "Key: I";
    pub const KEY_EN_O: &str = "Key: O";
    pub const KEY_EN_P: &str = "Key: P";
    pub const KEY_EN_LEFT_BRACKET: &str = "Key: [";
    pub const KEY_EN_RIGHT_BRACKET: &str = "Key: ]";
    pub const KEY_EN_BACK_SLASH: &str = "Key: \\";
    pub const KEY_EN_ANSI_BACK_SLASH: &str = "Key: \\ (ANSI)";
    pub const KEY_EN_DELETE: &str = "Key: Delete";
    pub const KEY_EN_END: &str = "Key: End";
    pub const KEY_EN_PAGE_DOWN: &str = "Key: Page Down";

    pub const KEY_EN_CAPS_LOCK: &str = "Key: Caps Lock";
    pub const KEY_EN_A: &str = "Key: A";
    pub const KEY_EN_S: &str = "Key: S";
    pub const KEY_EN_D: &str = "Key: D";
    pub const KEY_EN_F: &str = "Key: F";
    pub const KEY_EN_G: &str = "Key: G";
    pub const KEY_EN_H: &str = "Key: H";
    pub const KEY_EN_J: &str = "Key: J";
    pub const KEY_EN_K: &str = "Key: K";
    pub const KEY_EN_L: &str = "Key: L";
    pub const KEY_EN_SEMICOLON: &str = "Key: ;";
    pub const KEY_EN_QUOTE: &str = "Key: '";
    pub const KEY_EN_POUND: &str = "Key: #";
    pub const KEY_EN_ANSI_ENTER: &str = "Key: Enter";
    pub const KEY_EN_ISO_ENTER: &str = "Key: Enter (ISO)";

    pub const KEY_EN_LEFT_SHIFT: &str = "Key: Left Shift";
    pub const KEY_EN_ISO_BACK_SLASH: &str = "Key: \\ (ISO)";
    pub const KEY_EN_Z: &str = "Key: Z";
    pub const KEY_EN_X: &str = "Key: X";
    pub const KEY_EN_C: &str = "Key: C";
    pub const KEY_EN_V: &str = "Key: V";
    pub const KEY_EN_B: &str = "Key: B";
    pub const KEY_EN_N: &str = "Key: N";
    pub const KEY_EN_M: &str = "Key: M";
    pub const KEY_EN_COMMA: &str = "Key: ,";
    pub const KEY_EN_PERIOD: &str = "Key: .";
    pub const KEY_EN_FORWARD_SLASH: &str = "Key: /";
    pub const KEY_EN_RIGHT_SHIFT: &str = "Key: Right Shift";
    pub const KEY_EN_UP_ARROW: &str = "Key: Up Arrow";

    pub const KEY_EN_LEFT_CONTROL: &str = "Key: Left Control";
    pub const KEY_EN_LEFT_WINDOWS: &str = "Key: Left Windows";
    pub const KEY_EN_LEFT_FUNCTION: &str = "Key: Left Fn";
    pub const KEY_EN_LEFT_ALT: &str = "Key: Left Alt";
    pub const KEY_EN_SPACE: &str = "Key: Space";
    pub const KEY_EN_RIGHT_ALT: &str = "Key: Right Alt";
    pub const KEY_EN_RIGHT_FUNCTION: &str = "Key: Right Fn";
    pub const KEY_EN_RIGHT_WINDOWS: &str = "Key: Right Windows";
    pub const KEY_EN_MENU: &str = "Key: Menu";
    pub const KEY_EN_RIGHT_CONTROL: &str = "Key: Right Control";
    pub const KEY_EN_LEFT_ARROW: &str = "Key: Left Arrow";
    pub const KEY_EN_DOWN_ARROW: &str = "Key: Down Arrow";
    pub const KEY_EN_RIGHT_ARROW: &str = "Key: Right Arrow";

    pub const KEY_EN_NUMPAD_LOCK: &str = "Key: Num Lock";
    pub const KEY_EN_NUMPAD_DIVIDE: &str = "Key: Number Pad /";
    pub const KEY_EN_NUMPAD_TIMES: &str = "Key: Number Pad *";
    pub const KEY_EN_NUMPAD_MINUS: &str = "Key: Number Pad -";
    pub const KEY_EN_NUMPAD_PLUS: &str = "Key: Number Pad +";
    pub const KEY_EN_NUMPAD_PERIOD: &str = "Key: Number Pad .";
    pub const KEY_EN_NUMPAD_ENTER: &str = "Key: Number Pad Enter";
    pub const KEY_EN_NUMPAD_EQUAL: &str = "Key: Number Pad =";
    pub const KEY_EN_NUMPAD_0: &str = "Key: Number Pad 0";
    pub const KEY_EN_NUMPAD_1: &str = "Key: Number Pad 1";
    pub const KEY_EN_NUMPAD_2: &str = "Key: Number Pad 2";
    pub const KEY_EN_NUMPAD_3: &str = "Key: Number Pad 3";
    pub const KEY_EN_NUMPAD_4: &str = "Key: Number Pad 4";
    pub const KEY_EN_NUMPAD_5: &str = "Key: Number Pad 5";
    pub const KEY_EN_NUMPAD_6: &str = "Key: Number Pad 6";
    pub const KEY_EN_NUMPAD_7: &str = "Key: Number Pad 7";
    pub const KEY_EN_NUMPAD_8: &str = "Key: Number Pad 8";
    pub const KEY_EN_NUMPAD_9: &str = "Key: Number Pad 9";

    pub const KEY_EN_MEDIA_PLAY_PAUSE: &str = "Key: Media Play/Pause";
    pub const KEY_EN_MEDIA_PREVIOUS: &str = "Key: Media Previous";
    pub const KEY_EN_MEDIA_NEXT: &str = "Key: Media Next";
    pub const KEY_EN_MEDIA_STOP: &str = "Key: Media Stop";
    pub const KEY_EN_MEDIA_MUTE: &str = "Key: Media Mute";
    pub const KEY_EN_MEDIA_VOLUME_DOWN: &str = "Key: Media Volume -";
    pub const KEY_EN_MEDIA_VOLUME_UP: &str = "Key: Media Volume +";
    pub const KEY_EN_BRIGHTNESS: &str = "Key: Brightness";
    pub const KEY_EN_WINDOWS_LOCK: &str = "Key: Windows Lock";

    pub const KEY_EN_F13: &str = "Key: F13";
    pub const KEY_EN_F14: &str = "Key: F14";
    pub const KEY_EN_F15: &str = "Key: F15";
    pub const KEY_EN_F16: &str = "Key: F16";
    pub const KEY_EN_F17: &str = "Key: F17";
    pub const KEY_EN_F18: &str = "Key: F18";
    pub const KEY_EN_F19: &str = "Key: F19";
    pub const KEY_EN_F20: &str = "Key: F20";
    pub const KEY_EN_F21: &str = "Key: F21";
    pub const KEY_EN_F22: &str = "Key: F22";
    pub const KEY_EN_F23: &str = "Key: F23";
    pub const KEY_EN_F24: &str = "Key: F24";

    pub const KEY_JP_RO: &str = "Key: _";
    pub const KEY_JP_EJ: &str = "Key: E/J";
    pub const KEY_JP_ZENKAKU: &str = "Key: 半角/全角";
    pub const KEY_JP_KANA: &str = "Key: かな";
    pub const KEY_JP_HENKAN: &str = "Key: 変換";
    pub const KEY_JP_MUHENKAN: &str = "Key: 無変換";
    pub const KEY_JP_YEN: &str = "Key: ¥";
    pub const KEY_JP_AT: &str = "Key: @";
    pub const KEY_JP_CHEVRON: &str = "Key: ^";
    pub const KEY_JP_COLON: &str = "Key: :";
    pub const KEY_JP_KATAKANA: &str = "Key: カタカナ";
    pub const KEY_JP_HIRAGANA: &str = "Key: ひらがな";

    pub const KEY_KR_HAN: &str = "Key: 한/영";
    pub const KEY_KR_HANJA: &str = "Key: 한자";

    pub const KEY_NORD_AAL: &str = "Key: Å";
    pub const KEY_NORD_A_OE: &str = "Key: Ä Ø";
    pub const KEY_NORD_O_AE: &str = "Key: Ö Æ";
    pub const KEY_NORD_HALF: &str = "Key: § ½";
    pub const KEY_NORD_HYPHEN: &str = "Key: - _";
    pub const KEY_NORD_PLUS_QUESTION: &str = "Key: + ?";
    pub const KEY_NORD_ACUTE_GRAVE: &str = "Key: ´ `";
    pub const KEY_NORD_DOTS_CARET: &str = "Key: ¨ ^";
    pub const KEY_NORD_QUOTE: &str = "Key: ' *";
    pub const KEY_NORD_ANGLE_BRACKET: &str = "Key: < >";

    pub const KEY_DE_ESZETT: &str = "Key: ß";
    pub const KEY_DE_DIAERESIS_A: &str = "Key: Ä";
    pub const KEY_DE_DIAERESIS_O: &str = "Key: Ö";
    pub const KEY_DE_DIAERESIS_U: &str = "Key: Ü";

    pub const KEY_FR_SUPER_2: &str = "Key: ²";
    pub const KEY_FR_AMPERSAND: &str = "Key: &";
    pub const KEY_FR_ACUTE_E: &str = "Key: é";
    pub const KEY_FR_DOUBLEQUOTE: &str = "Key: \"";
    pub const KEY_FR_LEFT_PARENTHESIS: &str = "Key: (";
    pub const KEY_FR_GRAVE_E: &str = "Key: è";
    pub const KEY_FR_UNDERSCORE: &str = "Key: _";
    pub const KEY_FR_CEDILLA_C: &str = "Key: ç";
    pub const KEY_FR_GRAVE_A: &str = "Key: à";
    pub const KEY_FR_RIGHT_PARENTHESIS: &str = "Key: )";
    pub const KEY_FR_DOLLAR: &str = "Key: $";
    pub const KEY_FR_GRAVE_U: &str = "Key: ù";
    pub const KEY_FR_ASTERIX: &str = "Key: *";
    pub const KEY_FR_EXCLAIMATION: &str = "Key: !";

    pub const KEY_ES_OPEN_QUESTION_MARK: &str = "Key: ¿/¡";
    pub const KEY_ES_TILDE: &str = "Key: ´/¨";
    pub const KEY_ES_ENIE: &str = "Key: Ñ";
    pub const KEY_BR_TILDE: &str = "Key: ~";
}
