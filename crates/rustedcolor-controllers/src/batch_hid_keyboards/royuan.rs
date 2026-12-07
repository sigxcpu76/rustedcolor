use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const ROYUAN_KEYBOARD_VID: u16 = 0x3151;

const ROYUAN_AKKO_B_SERIES_PID: u16 = 0x4003;
const ROYUAN_EPOMAKER_TH80_PRO_USB_PID: u16 = 0x4010;
const ROYUAN_EPOMAKER_TH80_PRO_DONGLE_PID: u16 = 0x4011;
const ROYUAN_ATTACKSHARK_K86_USB_PID: u16 = 0x4015;
const ROYUAN_SKYLOONG_GK68HE_PRO_PID: u16 = 0x5029;

const ROYUAN_REPORT_LENGTH: usize = 64;
const ROYUAN_COMMAND_SET_LED_PARAMS: u8 = 0x07;
const ROYUAN_COMMAND_GET_LED_PARAMS: u8 = 0x87;
const ROYUAN_COMMAND_SET_DIRECT_COLOR: u8 = 0x0E;
const ROYUAN_COMMAND_SET_USERPIC: u8 = 0x0C;

const ROYUAN_PRE_SET_DELAY_MS: u64 = 500;
const ROYUAN_POST_SET_DELAY_MS: u64 = 1500;

const GK68HE_PRO_LED_COUNT: usize = 67;
const ROYUAN_NA: u32 = 0xFFFF_FFFF;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RoyuanProtocol {
    Legacy,
    AkkoBSeries,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RoyuanChecksum {
    NextPowerOfTwo,
    OnesComplement,
}

#[derive(Clone)]
pub struct RoyuanProfile {
    pub protocol: RoyuanProtocol,
    pub checksum: RoyuanChecksum,
    pub speed_max: u8,
    pub speed_default: u8,
    pub brightness_max: u8,
    pub brightness_default: u8,
    pub option_default: u8,
    pub solid_option_default: u8,
    pub dazzle_default: u8,
    pub direct_mode_id: u8,
    pub reverse_speed: bool,
    pub supports_readback: bool,
    pub supports_direct_mode: bool,
    pub solid_option_overrides_static: bool,
    pub paced_writes: bool,
    pub fallback_name: &'static str,
}

impl RoyuanProfile {
    pub fn epomaker_legacy() -> Self {
        Self {
            protocol: RoyuanProtocol::Legacy,
            checksum: RoyuanChecksum::NextPowerOfTwo,
            speed_max: 0x05,
            speed_default: 0x04,
            brightness_max: 0x04,
            brightness_default: 0x04,
            option_default: 0x00,
            solid_option_default: 0x00,
            dazzle_default: 0x07,
            direct_mode_id: 0x00,
            reverse_speed: false,
            supports_readback: false,
            supports_direct_mode: false,
            solid_option_overrides_static: false,
            paced_writes: false,
            fallback_name: "ROYUAN Keyboard",
        }
    }

    pub fn akko_b_series() -> Self {
        Self {
            protocol: RoyuanProtocol::AkkoBSeries,
            checksum: RoyuanChecksum::OnesComplement,
            speed_max: 0x04,
            speed_default: 0x00,
            brightness_max: 0x04,
            brightness_default: 0x03,
            option_default: 0x07,
            solid_option_default: 0x07,
            dazzle_default: 0x00,
            direct_mode_id: 0x00,
            reverse_speed: true,
            supports_readback: true,
            supports_direct_mode: false,
            solid_option_overrides_static: true,
            paced_writes: true,
            fallback_name: "Akko 3068B Plus / PC75B Plus",
        }
    }

    pub fn dukharo_vn66() -> Self {
        Self {
            fallback_name: "ROYUAN Dukharo VN66 Wired",
            ..Self::akko_b_series()
        }
    }

    pub fn gk68he_pro() -> Self {
        Self {
            protocol: RoyuanProtocol::AkkoBSeries,
            checksum: RoyuanChecksum::OnesComplement,
            speed_max: 0x04,
            speed_default: 0x02,
            brightness_max: 0x04,
            brightness_default: 0x04,
            option_default: 0x08,
            solid_option_default: 0x07,
            dazzle_default: 0x00,
            direct_mode_id: 0x15,
            reverse_speed: true,
            supports_readback: true,
            supports_direct_mode: true,
            solid_option_overrides_static: true,
            paced_writes: false,
            fallback_name: "Skyloong GK68HE Pro",
        }
    }
}

struct PacedWriteState {
    pending: Option<[u8; ROYUAN_REPORT_LENGTH + 1]>,
    pending_since: Instant,
    running: bool,
}

pub struct RoyuanCore {
    dev: Arc<Mutex<Box<dyn HidTransport>>>,
    location: String,
    device_name: String,
    profile: RoyuanProfile,
    valid: bool,
    current_mode: u8,
    current_speed: u8,
    current_brightness: u8,
    current_dazzle: u8,
    current_option: u8,
    current_red: u8,
    current_green: u8,
    current_blue: u8,
    paced: Option<Arc<(Mutex<PacedWriteState>, Condvar)>>,
    write_thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for RoyuanCore {
    fn drop(&mut self) {
        if let Some(paced) = &self.paced {
            {
                let (lock, cvar) = &**paced;
                if let Ok(mut st) = lock.lock() {
                    st.running = false;
                    cvar.notify_all();
                }
            }
            if let Some(handle) = self.write_thread.take() {
                let _ = handle.join();
            }
        }
    }
}

impl RoyuanCore {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, profile: RoyuanProfile) -> Self {
        let mut device_name = String::new();
        if !info.manufacturer.is_empty() {
            device_name.push_str(&info.manufacturer);
        }
        if !info.product_string.is_empty() {
            if !device_name.is_empty() {
                device_name.push(' ');
            }
            device_name.push_str(&info.product_string);
        }
        if device_name.is_empty() {
            device_name = profile.fallback_name.to_string();
        }

        let dev = Arc::new(Mutex::new(dev));
        let (paced, write_thread) = if profile.paced_writes {
            let state = Arc::new((
                Mutex::new(PacedWriteState {
                    pending: None,
                    pending_since: Instant::now(),
                    running: true,
                }),
                Condvar::new(),
            ));
            let state_w = Arc::clone(&state);
            let dev_w = Arc::clone(&dev);
            let handle = std::thread::spawn(move || {
                let (lock, cvar) = &*state_w;
                let mut next_transfer = Instant::now();
                let mut guard = match lock.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
                while guard.running {
                    if guard.pending.is_none() {
                        guard = match cvar.wait(guard) {
                            Ok(g) => g,
                            Err(_) => return,
                        };
                        continue;
                    }
                    let target = next_transfer
                        .max(guard.pending_since + Duration::from_millis(ROYUAN_PRE_SET_DELAY_MS));
                    let now = Instant::now();
                    if target > now {
                        let res = cvar.wait_timeout(guard, target - now);
                        guard = match res {
                            Ok((g, _)) => g,
                            Err(_) => return,
                        };
                        continue;
                    }
                    let Some(buf) = guard.pending.take() else {
                        continue;
                    };
                    drop(guard);
                    if let Ok(d) = dev_w.lock() {
                        let _ = d.send_feature_report(&buf);
                    }
                    next_transfer =
                        Instant::now() + Duration::from_millis(ROYUAN_POST_SET_DELAY_MS);
                    guard = match lock.lock() {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                }
            });
            (Some(state), Some(handle))
        } else {
            (None, None)
        };

        let mut core = Self {
            dev,
            location: format!("HID: {}", info.path_str),
            device_name,
            current_mode: 0x01,
            current_speed: profile.speed_default,
            current_brightness: profile.brightness_default,
            current_dazzle: profile.dazzle_default,
            current_option: profile.option_default,
            current_red: 0,
            current_green: 0,
            current_blue: 0,
            profile,
            valid: false,
            paced,
            write_thread,
        };
        core.valid = !core.profile.supports_readback || core.read_state();
        core
    }

    fn calculate_checksum(&self, data: &[u8]) -> u8 {
        let sum: u32 = data.iter().map(|&b| b as u32).sum();
        if self.profile.checksum == RoyuanChecksum::OnesComplement {
            return (0xFFu32.wrapping_sub(sum & 0xFF)) as u8;
        }
        let mut next_pow2 = 1u32;
        while next_pow2 < sum {
            next_pow2 <<= 1;
        }
        (next_pow2.wrapping_sub(sum).wrapping_sub(1) & 0xFF) as u8
    }

    fn read_state(&mut self) -> bool {
        let mut req = [0u8; ROYUAN_REPORT_LENGTH + 1];
        req[1] = ROYUAN_COMMAND_GET_LED_PARAMS;
        req[8] = self.calculate_checksum(&req[1..8]);
        let Ok(d) = self.dev.lock() else {
            return false;
        };
        if d.send_feature_report(&req).is_err() {
            return false;
        }
        for _ in 0..5 {
            let mut resp = [0u8; ROYUAN_REPORT_LENGTH + 1];
            match d.get_feature_report(&mut resp) {
                Ok(n) if n > 8 && resp[1] == ROYUAN_COMMAND_GET_LED_PARAMS => {
                    self.current_mode = resp[2];
                    self.current_speed = if self.profile.reverse_speed {
                        if resp[3] <= self.profile.speed_max {
                            self.profile.speed_max - resp[3]
                        } else {
                            self.profile.speed_default
                        }
                    } else {
                        resp[3].min(self.profile.speed_max)
                    };
                    self.current_brightness = resp[4].min(self.profile.brightness_max);
                    self.current_option = resp[5];
                    self.current_red = resp[6];
                    self.current_green = resp[7];
                    self.current_blue = resp[8];
                    return true;
                }
                Ok(0) | Err(_) => return false,
                _ => {}
            }
        }
        false
    }

    fn send_update(&self) {
        let mut buf = [0u8; ROYUAN_REPORT_LENGTH + 1];
        buf[1] = ROYUAN_COMMAND_SET_LED_PARAMS;
        buf[2] = self.current_mode;
        buf[3] = if self.profile.reverse_speed {
            self.profile.speed_max - self.current_speed.min(self.profile.speed_max)
        } else {
            self.current_speed.min(self.profile.speed_max)
        };
        buf[4] = self.current_brightness.min(self.profile.brightness_max);
        buf[5] = if self.profile.solid_option_overrides_static && self.current_mode == 0x01 {
            self.profile.solid_option_default
        } else {
            self.current_option | self.current_dazzle
        };
        buf[6] = self.current_red;
        buf[7] = self.current_green;
        buf[8] = self.current_blue;
        buf[9] = self.calculate_checksum(&buf[1..9]);
        if let Some(paced) = &self.paced {
            let (lock, cvar) = &**paced;
            if let Ok(mut st) = lock.lock() {
                if st.pending.is_none() {
                    st.pending_since = Instant::now();
                }
                st.pending = Some(buf);
                cvar.notify_all();
            }
        } else if let Ok(d) = self.dev.lock() {
            let _ = d.send_feature_report(&buf);
        }
    }

    fn send_direct_color(&self) {
        let mut buf = [0u8; ROYUAN_REPORT_LENGTH + 1];
        buf[1] = ROYUAN_COMMAND_SET_DIRECT_COLOR;
        buf[2] = self.current_red;
        buf[3] = self.current_green;
        buf[4] = self.current_blue;
        buf[8] = self.calculate_checksum(&buf[1..8]);
        if let Ok(d) = self.dev.lock() {
            let _ = d.send_feature_report(&buf);
        }
    }

    fn set_dazzle(&mut self, is_dazzle: bool) {
        if self.profile.protocol == RoyuanProtocol::Legacy {
            self.current_dazzle = if is_dazzle { 0x08 } else { 0x07 };
        }
    }

    fn set_option(&mut self, option: u8) {
        self.current_option = option;
    }

    fn set_mode(&mut self, mode: u8, speed: u8, brightness: u8) {
        self.current_mode = mode;
        self.current_speed = speed.min(self.profile.speed_max);
        self.current_brightness = brightness.min(self.profile.brightness_max);
        self.send_update();
        if self.profile.supports_direct_mode && mode == self.profile.direct_mode_id {
            self.send_direct_color();
        }
    }

    fn set_color(&mut self, r: u8, g: u8, b: u8) {
        self.current_red = r;
        self.current_green = g;
        self.current_blue = b;
        if self.profile.supports_direct_mode && self.current_mode == self.profile.direct_mode_id {
            self.send_direct_color();
            return;
        }
        self.send_update();
    }

    fn set_mode_and_color(
        &mut self,
        mode: u8,
        speed: u8,
        brightness: u8,
        option: u8,
        r: u8,
        g: u8,
        b: u8,
    ) {
        self.current_mode = mode;
        self.current_speed = speed.min(self.profile.speed_max);
        self.current_brightness = brightness.min(self.profile.brightness_max);
        self.current_option = option;
        self.current_red = r;
        self.current_green = g;
        self.current_blue = b;
        self.send_update();
        if self.profile.supports_direct_mode && mode == self.profile.direct_mode_id {
            self.send_direct_color();
        }
    }

    fn set_user_pic(&self, slot_colors: &[u8; 128 * 3], layer: u8) {
        const FRAME_SIZES: [usize; 7] = [56, 56, 56, 56, 56, 56, 48];
        const FRAME_LEN_LO: [u8; 7] = [56, 56, 56, 56, 56, 56, 42];
        const FRAME_LEN_HI: [u8; 7] = [0, 0, 0, 0, 0, 0, 1];
        let mut offset = 0usize;
        for frame in 0..7 {
            let mut buf = [0u8; ROYUAN_REPORT_LENGTH + 1];
            buf[1] = ROYUAN_COMMAND_SET_USERPIC;
            buf[2] = layer;
            buf[3] = 0xFF;
            buf[4] = frame as u8;
            buf[5] = FRAME_LEN_LO[frame];
            buf[6] = FRAME_LEN_HI[frame];
            let sz = FRAME_SIZES[frame];
            buf[9..9 + sz].copy_from_slice(&slot_colors[offset..offset + sz]);
            offset += sz;
            buf[8] = self.calculate_checksum(&buf[1..8]);
            if let Ok(d) = self.dev.lock() {
                let _ = d.send_feature_report(&buf);
            }
        }
    }
}

// =========================================================================
// 1. Akko / Dukharo B-Series Keyboard Controller
// =========================================================================

pub struct AkkoKeyboardController {
    core: RoyuanCore,
    state: ControllerState,
}

impl AkkoKeyboardController {
    pub fn new(core: RoyuanCore) -> Self {
        let mut name = core.device_name.clone();
        let (vendor, description) = if name.contains("Dukharo") || name.contains("VN66") {
            ("Dukharo".to_string(), "Dukharo VN66 lighting controller".to_string())
        } else {
            name = "Akko 3068B Plus / PC75B Plus".to_string();
            ("Akko".to_string(), "Akko 3068B Plus / PC75B Plus lighting controller".to_string())
        };

        let mk_per_led = |mname: &str, val: i32, extra_flags: ModeFlags| Mode {
            name: mname.to_string(),
            value: val,
            flags: ModeFlags::AUTOMATIC_SAVE
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | extra_flags,
            color_mode: ModeColorMode::PerLed,
            brightness_min: 0,
            brightness_max: 4,
            brightness: 3,
            speed_min: 0,
            speed_max: 4,
            speed: 0,
            direction: ModeDirection::Right,
            ..Default::default()
        };

        let mut modes = vec![
            Mode {
                name: "Off".to_string(),
                value: 0x00,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: 0x01,
                flags: ModeFlags::AUTOMATIC_SAVE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 3,
                ..Default::default()
            },
            mk_per_led("Breathing", 0x02, ModeFlags::empty()),
            mk_per_led("Wave", 0x04, ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD),
            mk_per_led("Ripple", 0x05, ModeFlags::empty()),
            mk_per_led("Reactive", 0x08, ModeFlags::empty()),
            Mode {
                name: "Neon".to_string(),
                value: 0x03,
                flags: ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 3,
                speed_min: 0,
                speed_max: 4,
                speed: 0,
                ..Default::default()
            },
            mk_per_led("Raindrop", 0x06, ModeFlags::empty()),
            mk_per_led("Snake", 0x07, ModeFlags::empty()),
            mk_per_led("Converge", 0x09, ModeFlags::empty()),
            mk_per_led("Sine Wave", 0x0A, ModeFlags::empty()),
            mk_per_led("Kaleidoscope", 0x0B, ModeFlags::empty()),
            mk_per_led("Line Wave", 0x0C, ModeFlags::HAS_DIRECTION_LR),
            mk_per_led("Laser", 0x0E, ModeFlags::empty()),
            mk_per_led("Circle Wave", 0x0F, ModeFlags::empty()),
            mk_per_led("Dazzle", 0x10, ModeFlags::empty()),
            mk_per_led("Rain Down", 0x11, ModeFlags::empty()),
            mk_per_led("Meteor", 0x12, ModeFlags::empty()),
            mk_per_led("Reactive Off", 0x13, ModeFlags::empty()),
            mk_per_led("Train", 0x17, ModeFlags::empty()),
            mk_per_led("Fireworks", 0x18, ModeFlags::HAS_DIRECTION_LR),
        ];

        let active_mode = modes
            .iter()
            .position(|m| m.value == core.current_mode as i32)
            .unwrap_or(0);
        if modes[active_mode].flags.contains(ModeFlags::HAS_BRIGHTNESS) {
            modes[active_mode].brightness = core.current_brightness as u32;
        }
        if modes[active_mode].flags.contains(ModeFlags::HAS_SPEED) {
            modes[active_mode].speed = core.current_speed as u32;
        }
        if modes[active_mode].flags.contains(ModeFlags::HAS_RANDOM_COLOR)
            && (core.current_option & 0x0F) == 0x08
        {
            modes[active_mode].color_mode = ModeColorMode::Random;
        }
        if modes[active_mode].flags.contains(ModeFlags::HAS_DIRECTION_LR) {
            modes[active_mode].direction = match core.current_option >> 4 {
                0x01 => ModeDirection::Left,
                0x02 => ModeDirection::Down,
                0x03 => ModeDirection::Up,
                _ => ModeDirection::Right,
            };
        }

        let seed = RgbColor::from_rgb(core.current_red, core.current_green, core.current_blue);
        let mut state = ControllerState {
            location: core.location.clone(),
            name,
            vendor,
            description,
            device_type: DeviceType::Keyboard,
            zones: vec![Zone {
                name: "Keyboard".to_string(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: 0,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![Led { name: "Keyboard LEDs".to_string(), value: 0 }],
            modes,
            active_mode,
            ..Default::default()
        };
        state.setup_colors();
        state.colors = vec![seed];
        Self { core, state }
    }
}

impl AkkoKeyboardController {
    fn compute_option_and_color(&self) -> (u8, u8, u8, u8) {
        let m = &self.state.modes[self.state.active_mode];
        let c = self.state.colors[0];
        let (mut r, mut g, mut b) = (c.r(), c.g(), c.b());
        let mut opt = 0x08u8;
        if !m.flags.contains(ModeFlags::HAS_PER_LED_COLOR) {
            r = 0;
            g = 0;
            b = 0;
        } else if m.color_mode == ModeColorMode::PerLed {
            opt = 0x07;
        }
        if m.flags.contains(ModeFlags::HAS_DIRECTION_LR) {
            opt |= match m.direction {
                ModeDirection::Left => 0x01 << 4,
                ModeDirection::Down => 0x02 << 4,
                ModeDirection::Up => 0x03 << 4,
                _ => 0,
            };
        }
        (opt, r, g, b)
    }
}

impl RgbController for AkkoKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let (opt, r, g, b) = self.compute_option_and_color();
        self.core.set_option(opt);
        self.core.set_color(r, g, b);
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let (val, spd, bri) = {
            let m = &self.state.modes[self.state.active_mode];
            (m.value as u8, m.speed as u8, m.brightness as u8)
        };
        let (opt, r, g, b) = self.compute_option_and_color();
        self.core.set_mode_and_color(val, spd, bri, opt, r, g, b);
        Ok(())
    }
}

// =========================================================================
// 2. Skyloong GK68HE Pro Controller
// =========================================================================

static GK68HE_MATRIX_MAP: [u32; 5 * 16] = [
    0,  1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12, 13, ROYUAN_NA, ROYUAN_NA,
    14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, ROYUAN_NA, 28,
    29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, ROYUAN_NA, ROYUAN_NA, 42,
    43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, ROYUAN_NA, ROYUAN_NA, 55, 56,
    57, 58, 59, 60, ROYUAN_NA, ROYUAN_NA, ROYUAN_NA, ROYUAN_NA, ROYUAN_NA, ROYUAN_NA, 61, 62, 63, 64, 65, 66,
];

static GK68HE_LED_SLOTS: [u8; GK68HE_PRO_LED_COUNT] = [
    0, 6, 12, 18, 24, 30, 36, 42, 48, 54, 60, 66, 72, 78,
    1, 7, 13, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 79, 85,
    2, 8, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 80, 86,
    3, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 75, 81, 87,
    4, 10, 16, 40, 58, 64, 70, 76, 82, 88,
];

static GK68HE_LED_NAMES: [&str; GK68HE_PRO_LED_COUNT] = [
    KEY_EN_ESCAPE, KEY_EN_1, KEY_EN_2, KEY_EN_3, KEY_EN_4,
    KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9,
    KEY_EN_0, KEY_EN_MINUS, KEY_EN_EQUALS, KEY_EN_BACKSPACE,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R,
    KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I, KEY_EN_O,
    KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_BACK_SLASH, KEY_EN_DELETE,
    KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F,
    KEY_EN_G, KEY_EN_H, KEY_EN_J, KEY_EN_K, KEY_EN_L,
    KEY_EN_SEMICOLON, KEY_EN_QUOTE, KEY_EN_ANSI_ENTER, KEY_EN_PAGE_UP,
    KEY_EN_LEFT_SHIFT, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V,
    KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD,
    KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW, KEY_EN_PAGE_DOWN,
    KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_RIGHT_ALT,
    KEY_EN_RIGHT_FUNCTION, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW,
];

pub struct SkyloongGk68HeProController {
    core: RoyuanCore,
    mode_options: Vec<u8>,
    flashed_colors: [u8; GK68HE_PRO_LED_COUNT * 3],
    layer_flashed: bool,
    state: ControllerState,
}

impl SkyloongGk68HeProController {
    pub fn new(core: RoyuanCore) -> Self {
        let mk_rand = |name: &str, value: i32, extra: ModeFlags| Mode {
            name: name.to_string(),
            value,
            flags: ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::HAS_RANDOM_COLOR
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::AUTOMATIC_SAVE
                | extra,
            speed_min: 0,
            speed_max: 4,
            speed: 2,
            brightness_min: 0,
            brightness_max: 4,
            brightness: 4,
            colors_min: 1,
            colors_max: 1,
            color_mode: ModeColorMode::Random,
            colors: vec![RgbColor::BLACK; 1],
            direction: ModeDirection::Right,
            ..Default::default()
        };

        let mut modes = Vec::new();
        let mut opts = Vec::new();
        let mut push_m = |m: Mode, opt: u8| {
            modes.push(m);
            opts.push(opt);
        };

        push_m(
            Mode {
                name: "Direct".to_string(),
                value: core.profile.direct_mode_id as i32,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                colors_min: 1,
                colors_max: 1,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            0x00,
        );
        push_m(
            Mode {
                name: "Static".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                colors_min: 1,
                colors_max: 1,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            0x07,
        );
        push_m(mk_rand("Breathing", 0x02, ModeFlags::empty()), 0x08);
        push_m(
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: 0x03,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                colors_min: 1,
                colors_max: 1,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            0x07,
        );
        push_m(mk_rand("Wave", 0x04, ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD), 0x08);
        push_m(mk_rand("Ripple", 0x05, ModeFlags::empty()), 0x08);
        push_m(mk_rand("Starlight", 0x06, ModeFlags::empty()), 0x08);
        push_m(mk_rand("Stream", 0x07, ModeFlags::HAS_DIRECTION_LR), 0x08);
        push_m(mk_rand("Reactive", 0x08, ModeFlags::empty()), 0x08);
        push_m(mk_rand("Mountain Wave", 0x09, ModeFlags::empty()), 0x08);
        push_m(mk_rand("Sine Wave", 0x0A, ModeFlags::empty()), 0x08);
        push_m(mk_rand("Color Spring", 0x0B, ModeFlags::empty()), 0x08);
        push_m(mk_rand("Flower Wave", 0x0C, ModeFlags::HAS_DIRECTION_LR), 0x08);
        for p in 0..5u8 {
            push_m(
                Mode {
                    name: format!("Custom Static Profile {}", p + 1),
                    value: 0x0D,
                    flags: ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::HAS_PER_LED_COLOR
                        | ModeFlags::AUTOMATIC_SAVE,
                    brightness_min: 0,
                    brightness_max: 4,
                    brightness: 4,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                p << 4,
            );
        }
        push_m(mk_rand("Kill Two Birds", 0x0E, ModeFlags::empty()), 0x08);
        push_m(mk_rand("Circle Wave", 0x0F, ModeFlags::HAS_DIRECTION_LR), 0x08);
        push_m(mk_rand("Colorful Cross", 0x10, ModeFlags::empty()), 0x08);
        push_m(mk_rand("Snow Fall", 0x11, ModeFlags::empty()), 0x08);
        push_m(mk_rand("Meteor", 0x12, ModeFlags::empty()), 0x08);
        push_m(mk_rand("Traceless Snowstep", 0x13, ModeFlags::empty()), 0x08);

        let active_mode = modes
            .iter()
            .position(|m| m.value == core.current_mode as i32)
            .unwrap_or(0);
        if modes[active_mode].flags.contains(ModeFlags::HAS_BRIGHTNESS) {
            modes[active_mode].brightness = core.current_brightness as u32;
        }
        if modes[active_mode].flags.contains(ModeFlags::HAS_SPEED) {
            modes[active_mode].speed = core.current_speed as u32;
        }
        let seed = RgbColor::from_rgb(core.current_red, core.current_green, core.current_blue);
        for m in &mut modes {
            if m.flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) && !m.colors.is_empty() {
                m.colors[0] = seed;
            }
        }

        let leds: Vec<Led> = (0..GK68HE_PRO_LED_COUNT)
            .map(|i| Led {
                name: GK68HE_LED_NAMES[i].to_string(),
                value: GK68HE_LED_SLOTS[i] as u32,
            })
            .collect();
        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: GK68HE_PRO_LED_COUNT as u32,
            leds_max: GK68HE_PRO_LED_COUNT as u32,
            leds_count: GK68HE_PRO_LED_COUNT as u32,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 5,
                width: 16,
                map: GK68HE_MATRIX_MAP.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];
        let mut flashed_colors = [0u8; GK68HE_PRO_LED_COUNT * 3];
        for i in 0..GK68HE_PRO_LED_COUNT {
            flashed_colors[i * 3] = seed.r();
            flashed_colors[i * 3 + 1] = seed.g();
            flashed_colors[i * 3 + 2] = seed.b();
        }

        let mut state = ControllerState {
            name: "Skyloong GK68HE Pro".to_string(),
            vendor: "Skyloong".to_string(),
            description: "Skyloong GK68HE Pro lighting controller".to_string(),
            location: core.location.clone(),
            device_type: DeviceType::Keyboard,
            zones,
            leds,
            modes,
            active_mode,
            ..Default::default()
        };
        state.setup_colors();
        state.colors = vec![seed; GK68HE_PRO_LED_COUNT];

        Self {
            core,
            mode_options: opts,
            flashed_colors,
            layer_flashed: true,
            state,
        }
    }
}

impl RgbController for SkyloongGk68HeProController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == 0x0D {
            let changed = !self.layer_flashed
                || self.state.colors.iter().enumerate().any(|(i, c)| {
                    c.r() != self.flashed_colors[i * 3]
                        || c.g() != self.flashed_colors[i * 3 + 1]
                        || c.b() != self.flashed_colors[i * 3 + 2]
                });
            if changed {
                let mut slots = [0u8; 128 * 3];
                for (i, c) in self.state.colors.iter().take(GK68HE_PRO_LED_COUNT).enumerate() {
                    let s = GK68HE_LED_SLOTS[i] as usize;
                    slots[s * 3] = c.r();
                    slots[s * 3 + 1] = c.g();
                    slots[s * 3 + 2] = c.b();
                    self.flashed_colors[i * 3] = c.r();
                    self.flashed_colors[i * 3 + 1] = c.g();
                    self.flashed_colors[i * 3 + 2] = c.b();
                }
                let opt = self.mode_options[self.state.active_mode];
                let m = &self.state.modes[self.state.active_mode];
                self.core.set_user_pic(&slots, opt >> 4);
                self.core.set_option(opt);
                self.core.set_mode(m.value as u8, m.speed as u8, m.brightness as u8);
                self.layer_flashed = true;
            }
            return Ok(());
        }
        let c = self.state.colors[0];
        self.core.set_color(c.r(), c.g(), c.b());
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let mut opt = self.mode_options[self.state.active_mode];
        if m.flags.intersects(ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD) {
            let dir_nibble = match m.direction {
                ModeDirection::Left => 1,
                ModeDirection::Right => 0,
                ModeDirection::Up => 3,
                ModeDirection::Down => 2,
                _ => 1,
            };
            opt = if m.color_mode == ModeColorMode::Random { 0x08 } else { 0x07 };
            opt |= dir_nibble << 4;
        } else if m.color_mode == ModeColorMode::Random {
            opt = 0x08;
        } else if m.color_mode == ModeColorMode::ModeSpecific {
            opt = 0x07;
        }
        let c = if m.color_mode == ModeColorMode::ModeSpecific {
            m.colors.first().copied().unwrap_or(self.state.colors[0])
        } else {
            self.state.colors[0]
        };
        self.core.set_option(opt);
        self.core.set_mode(m.value as u8, m.speed as u8, m.brightness as u8);
        self.core.set_color(c.r(), c.g(), c.b());
        Ok(())
    }
}

// =========================================================================
// 3. Epomaker / Attack Shark Legacy Controller (TH80 Pro, K86)
// =========================================================================

pub struct EpomakerController {
    core: RoyuanCore,
    state: ControllerState,
}

impl EpomakerController {
    pub fn new(core: RoyuanCore) -> Self {
        let mk_col = |name: &str, value: i32, extra_flags: ModeFlags, max_spd: u32| Mode {
            name: name.to_string(),
            value,
            flags: extra_flags
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::HAS_RANDOM_COLOR,
            color_mode: ModeColorMode::PerLed,
            brightness_min: 0,
            brightness_max: 4,
            brightness: 4,
            speed_min: 0,
            speed_max: max_spd,
            speed: 4,
            direction: ModeDirection::Left,
            ..Default::default()
        };

        let modes = vec![
            Mode {
                name: "Off".to_string(),
                value: 0,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Direct".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                speed_min: 0,
                speed_max: 5,
                speed: 4,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: 0x03,
                flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                speed_min: 0,
                speed_max: 4,
                speed: 4,
                ..Default::default()
            },
            mk_col("Drift", 0x04, ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD, 5),
            Mode {
                name: "Waves ripple".to_string(),
                value: 0x05,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            mk_col("Stars twinkle", 0x06, ModeFlags::empty(), 5),
            mk_col("Steady stream", 0x07, ModeFlags::HAS_DIRECTION_LR, 5),
            mk_col("Reactive", 0x08, ModeFlags::AUTOMATIC_SAVE, 5),
            mk_col("Peaks rising one after another", 0x09, ModeFlags::AUTOMATIC_SAVE, 5),
            mk_col("Sine wave", 0x0A, ModeFlags::AUTOMATIC_SAVE, 5),
            mk_col("Caispring Surging", 0x0B, ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_DIRECTION_LR, 5),
            mk_col("Flowers blooming", 0x0C, ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_DIRECTION_LR, 5),
            mk_col("Laser", 0x0E, ModeFlags::AUTOMATIC_SAVE, 5),
            mk_col("Peak turn", 0x0F, ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_DIRECTION_LR, 4),
            mk_col("Inclined Rain", 0x10, ModeFlags::AUTOMATIC_SAVE, 5),
            mk_col("Snow", 0x11, ModeFlags::AUTOMATIC_SAVE, 4),
            mk_col("Meteor", 0x12, ModeFlags::AUTOMATIC_SAVE, 4),
            mk_col("Through the snow (non trace)", 0x13, ModeFlags::AUTOMATIC_SAVE, 4),
        ];

        let mut state = ControllerState {
            name: core.device_name.clone(),
            vendor: "Epomaker".to_string(),
            description: core.device_name.clone(),
            location: core.location.clone(),
            device_type: DeviceType::Keyboard,
            zones: vec![Zone {
                name: "Keyboard".to_string(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: 0,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![Led { name: "Keyboard LEDs".to_string(), value: 0 }],
            modes,
            active_mode: 0,
            ..Default::default()
        };
        state.setup_colors();

        Self { core, state }
    }
}

impl RgbController for EpomakerController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let is_rand = self.state.modes[self.state.active_mode].color_mode == ModeColorMode::Random;
        let c = self.state.colors[0];
        self.core.set_dazzle(is_rand);
        self.core.set_color(c.r(), c.g(), c.b());
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let opt = match m.value {
            0x04 => match m.direction {
                ModeDirection::Left => 0x10,
                ModeDirection::Right => 0x00,
                ModeDirection::Up => 0x30,
                ModeDirection::Down => 0x20,
                _ => 0x00,
            },
            0x07 | 0x0B | 0x0F => match m.direction {
                ModeDirection::Right => 0x10,
                _ => 0x00,
            },
            0x0C => match m.direction {
                ModeDirection::Left => 0x10,
                _ => 0x00,
            },
            _ => 0x00,
        };
        let is_rand = m.color_mode == ModeColorMode::Random;
        let (val, spd, bri) = (m.value as u8, m.speed as u8, m.brightness as u8);
        self.core.set_option(opt);
        self.core.set_dazzle(is_rand);
        self.core.set_mode(val, spd, bri);
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (6 upstream registrations)
// =========================================================================

pub const ROYUAN_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(ROYUAN_KEYBOARD_VID), Some(ROYUAN_AKKO_B_SERIES_PID)),
    (Some(ROYUAN_KEYBOARD_VID), Some(ROYUAN_SKYLOONG_GK68HE_PRO_PID)),
    (Some(ROYUAN_KEYBOARD_VID), Some(ROYUAN_EPOMAKER_TH80_PRO_USB_PID)),
    (Some(ROYUAN_KEYBOARD_VID), Some(ROYUAN_EPOMAKER_TH80_PRO_DONGLE_PID)),
    (Some(ROYUAN_KEYBOARD_VID), Some(ROYUAN_ATTACKSHARK_K86_USB_PID)),
];

pub fn royuan_akko_detector(m: HidMatch) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            let is_dukharo = info.product_string.contains("Dukharo")
                || info.product_string.contains("VN66");
            if info.interface_number == 0 && is_dukharo {
                return None;
            }
            let profile = if is_dukharo {
                RoyuanProfile::dukharo_vn66()
            } else {
                RoyuanProfile::akko_b_series()
            };
            let core = RoyuanCore::new(dev, info, profile);
            if !core.valid {
                return None;
            }
            Some(Box::new(AkkoKeyboardController::new(core)))
        })
    })
}

pub fn royuan_gk68he_detector(m: HidMatch) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            let core = RoyuanCore::new(dev, info, RoyuanProfile::gk68he_pro());
            if !core.valid {
                return None;
            }
            Some(Box::new(SkyloongGk68HeProController::new(core)))
        })
    })
}

pub fn royuan_legacy_detector(m: HidMatch) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            let core = RoyuanCore::new(dev, info, RoyuanProfile::epomaker_legacy());
            Some(Box::new(EpomakerController::new(core)))
        })
    })
}

pub(super) const DETECTOR_MATCHES: &[HidMatch] = &[
    HidMatch::iface(ROYUAN_KEYBOARD_VID, ROYUAN_AKKO_B_SERIES_PID, 0),
    HidMatch::ip(ROYUAN_KEYBOARD_VID, ROYUAN_AKKO_B_SERIES_PID, 1, 0xFFFF),
    HidMatch::iface(ROYUAN_KEYBOARD_VID, ROYUAN_SKYLOONG_GK68HE_PRO_PID, 2),
    HidMatch::iface(ROYUAN_KEYBOARD_VID, ROYUAN_EPOMAKER_TH80_PRO_USB_PID, 2),
    HidMatch::iface(ROYUAN_KEYBOARD_VID, ROYUAN_EPOMAKER_TH80_PRO_DONGLE_PID, 2),
    HidMatch::iface(ROYUAN_KEYBOARD_VID, ROYUAN_ATTACKSHARK_K86_USB_PID, 2),
];

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Akko 3068B Plus / PC75B Plus",
        royuan_akko_detector(DETECTOR_MATCHES[0]),
    );
    rm.register_hid_detector(
        "Akko 3068B Plus / Dukharo VN66 (Vendor)",
        royuan_akko_detector(DETECTOR_MATCHES[1]),
    );
    rm.register_hid_detector(
        "Skyloong GK68HE Pro",
        royuan_gk68he_detector(DETECTOR_MATCHES[2]),
    );
    rm.register_hid_detector(
        "Epomaker TH80 Pro (USB Cable)",
        royuan_legacy_detector(DETECTOR_MATCHES[3]),
    );
    rm.register_hid_detector(
        "Epomaker TH80 Pro (USB Dongle)",
        royuan_legacy_detector(DETECTOR_MATCHES[4]),
    );
    rm.register_hid_detector(
        "Attack Shark K86 (USB Cable)",
        royuan_legacy_detector(DETECTOR_MATCHES[5]),
    );

    rm.register_usb_hid_udev_ids("RoyuanKeyboardController", ROYUAN_UDEV_IDS);
}
