use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone,
    ZoneType,
};
use tracing::{info, warn};

pub const CORSAIR_VID: u16 = 0x1B1C;
const CORSAIR_PKT_LEN: usize = 65;
const CORSAIR_READ_LEN: usize = 17;
const CORSAIR_READ_TIMEOUT_MS: i32 = 15;

#[derive(Clone, Copy)]
pub struct CorsairNodeSpec {
    pub pid: u16,
    pub name: &'static str,
    pub channels: usize,
}

pub const CORSAIR_NODES: &[CorsairNodeSpec] = &[
    CorsairNodeSpec { pid: 0x0C1A, name: "Corsair Lighting Node Core", channels: 1 },
    CorsairNodeSpec { pid: 0x0C0B, name: "Corsair Lighting Node Pro", channels: 2 },
    CorsairNodeSpec { pid: 0x0C10, name: "Corsair Commander Pro", channels: 2 },
    CorsairNodeSpec { pid: 0x0C1E, name: "Corsair LS100 Lighting Kit", channels: 1 },
    CorsairNodeSpec { pid: 0x1D00, name: "Corsair 1000D Obsidian", channels: 2 },
    CorsairNodeSpec { pid: 0x1D04, name: "Corsair SPEC OMEGA RGB", channels: 2 },
    CorsairNodeSpec { pid: 0x0C23, name: "Corsair LT100", channels: 2 },
];

pub const CORSAIR_LIGHTING_NODE_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(CORSAIR_VID), Some(0x0C1A)),
    (Some(CORSAIR_VID), Some(0x0C0B)),
    (Some(CORSAIR_VID), Some(0x0C10)),
    (Some(CORSAIR_VID), Some(0x0C1E)),
    (Some(CORSAIR_VID), Some(0x1D00)),
    (Some(CORSAIR_VID), Some(0x1D04)),
    (Some(CORSAIR_VID), Some(0x0C23)),
];

const PKT_FIRMWARE: u8 = 0x02;
const PKT_DIRECT: u8 = 0x32;
const PKT_COMMIT: u8 = 0x33;
const PKT_BEGIN: u8 = 0x34;
const PKT_EFFECT_CONFIG: u8 = 0x35;
const PKT_RESET: u8 = 0x37;
const PKT_PORT_STATE: u8 = 0x38;
const PKT_BRIGHTNESS: u8 = 0x39;

const PORT_STATE_HARDWARE: u8 = 0x01;
const PORT_STATE_SOFTWARE: u8 = 0x02;

const SPEED_FAST: u32 = 0;
const SPEED_MEDIUM: u32 = 1;
const SPEED_SLOW: u32 = 2;

const MODE_RAINBOW_WAVE: i32 = 0x00;
const MODE_COLOR_SHIFT: i32 = 0x01;
const MODE_COLOR_PULSE: i32 = 0x02;
const MODE_COLOR_WAVE: i32 = 0x03;
const MODE_STATIC: i32 = 0x04;
const MODE_TEMPERATURE: i32 = 0x05;
const MODE_VISOR: i32 = 0x06;
const MODE_MARQUEE: i32 = 0x07;
const MODE_BLINK: i32 = 0x08;
const MODE_SEQUENTIAL: i32 = 0x09;
const MODE_RAINBOW: i32 = 0x0A;
const MODE_DIRECT: i32 = 0xFFFF;

pub struct CorsairLightingNodeController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CorsairLightingNodeController {
    pub fn open_with_pid(
        dev: Box<dyn HidTransport>,
        pid: u16,
        location: String,
    ) -> Result<Self> {
        let spec = CORSAIR_NODES
            .iter()
            .find(|s| s.pid == pid)
            .ok_or_else(|| anyhow::anyhow!("Unsupported Corsair Lighting Node PID 0x{:04X}", pid))?;
        Self::open(dev, spec, location)
    }

    fn open(dev: Box<dyn HidTransport>, spec: &CorsairNodeSpec, location: String) -> Result<Self> {
        let zones: Vec<Zone> = (0..spec.channels)
            .map(|ch| Zone {
                name: format!("Corsair RGB Header {}", ch + 1),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 0,
                leds_min: 0,
                leds_max: 204,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            })
            .collect();

        let mut state = ControllerState {
            name: spec.name.into(),
            vendor: "Corsair".into(),
            description: "Corsair Lighting Node Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes: build_modes(),
            active_mode: 0,
            zones,
            leds: Vec::new(),
            colors: Vec::new(),
        };
        state.setup_colors();

        let mut ctrl = Self { dev, state };
        ctrl.query_firmware();
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn write_and_read(&self, pkt: &[u8; CORSAIR_PKT_LEN]) -> Result<[u8; CORSAIR_READ_LEN]> {
        self.dev.write(pkt)?;
        let mut resp = [0u8; CORSAIR_READ_LEN];
        let n = self
            .dev
            .read_timeout(&mut resp, CORSAIR_READ_TIMEOUT_MS)
            .unwrap_or(0);
        if n == 0 {
            resp.fill(0);
        }
        Ok(resp)
    }

    fn query_firmware(&mut self) {
        let mut pkt = [0u8; CORSAIR_PKT_LEN];
        pkt[1] = PKT_FIRMWARE;
        if let Ok(resp) = self.write_and_read(&pkt)
            && (resp[1] != 0 || resp[2] != 0 || resp[3] != 0)
        {
            self.state.version = format!("{}.{}.{}", resp[1], resp[2], resp[3]);
        }
    }

    fn send_port_state(&self, channel: u8, state: u8) -> Result<()> {
        let mut pkt = [0u8; CORSAIR_PKT_LEN];
        pkt[1] = PKT_PORT_STATE;
        pkt[2] = channel;
        pkt[3] = state;
        let _ = self.write_and_read(&pkt)?;
        Ok(())
    }

    fn send_reset(&self, channel: u8) -> Result<()> {
        let mut pkt = [0u8; CORSAIR_PKT_LEN];
        pkt[1] = PKT_RESET;
        pkt[2] = channel;
        let _ = self.write_and_read(&pkt)?;
        Ok(())
    }

    fn send_begin(&self, channel: u8) -> Result<()> {
        let mut pkt = [0u8; CORSAIR_PKT_LEN];
        pkt[1] = PKT_BEGIN;
        pkt[2] = channel;
        let _ = self.write_and_read(&pkt)?;
        Ok(())
    }

    fn send_commit(&self) -> Result<()> {
        let mut pkt = [0u8; CORSAIR_PKT_LEN];
        pkt[1] = PKT_COMMIT;
        pkt[2] = 0xFF;
        let _ = self.write_and_read(&pkt)?;
        Ok(())
    }

    fn send_brightness(&self, channel: u8, brightness: u8) -> Result<()> {
        let mut pkt = [0u8; CORSAIR_PKT_LEN];
        pkt[1] = PKT_BRIGHTNESS;
        pkt[2] = channel;
        pkt[3] = brightness.min(100);
        let _ = self.write_and_read(&pkt)?;
        Ok(())
    }

    fn send_channel_direct(&self, channel: u8, colors: &[RgbColor]) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        self.send_port_state(channel, PORT_STATE_SOFTWARE)?;

        let mut offset = 0usize;
        while offset < colors.len() {
            let chunk = &colors[offset..(offset + 50).min(colors.len())];
            for (color_plane, extract) in [
                (0u8, (|c: RgbColor| c.r()) as fn(RgbColor) -> u8),
                (1u8, (|c: RgbColor| c.g()) as fn(RgbColor) -> u8),
                (2u8, (|c: RgbColor| c.b()) as fn(RgbColor) -> u8),
            ] {
                let mut pkt = [0u8; CORSAIR_PKT_LEN];
                pkt[1] = PKT_DIRECT;
                pkt[2] = channel;
                pkt[3] = offset as u8;
                pkt[4] = chunk.len() as u8;
                pkt[5] = color_plane;
                for (i, &c) in chunk.iter().enumerate() {
                    pkt[6 + i] = extract(c);
                }
                let _ = self.write_and_read(&pkt)?;
            }
            offset += chunk.len();
        }

        self.send_commit()?;
        Ok(())
    }

    fn send_channel_effect(
        &self,
        channel: u8,
        num_leds: u8,
        mode: &Mode,
    ) -> Result<()> {
        self.send_reset(channel)?;
        self.send_begin(channel)?;
        self.send_port_state(channel, PORT_STATE_HARDWARE)?;

        let mut pkt = [0u8; CORSAIR_PKT_LEN];
        pkt[1] = PKT_EFFECT_CONFIG;
        pkt[2] = channel;
        pkt[3] = 0x00;
        pkt[4] = num_leds;
        pkt[5] = mode.value as u8;
        pkt[6] = mode.speed.min(2) as u8;
        pkt[7] = if mode.direction == ModeDirection::Right {
            1
        } else {
            0
        };
        pkt[8] = u8::from(mode.color_mode == ModeColorMode::Random);
        pkt[9] = 0x00;

        if mode.color_mode == ModeColorMode::ModeSpecific {
            for (i, c) in mode.colors.iter().take(3).enumerate() {
                pkt[10 + i * 3] = c.r();
                pkt[11 + i * 3] = c.g();
                pkt[12 + i * 3] = c.b();
            }
        }

        let _ = self.write_and_read(&pkt)?;
        self.send_commit()?;
        Ok(())
    }
}

fn build_modes() -> Vec<Mode> {
    let hw_flags = ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE;
    vec![
        Mode {
            name: "Direct".into(),
            value: MODE_DIRECT,
            flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::REQUIRES_ENTIRE_DEVICE,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        },
        Mode {
            name: "Rainbow Wave".into(),
            value: MODE_RAINBOW_WAVE,
            flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | hw_flags,
            speed_min: SPEED_SLOW,
            speed_max: SPEED_FAST,
            speed: SPEED_MEDIUM,
            direction: ModeDirection::Right,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::None,
            ..Default::default()
        },
        Mode {
            name: "Color Shift".into(),
            value: MODE_COLOR_SHIFT,
            flags: ModeFlags::HAS_SPEED
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | hw_flags,
            colors_min: 2,
            colors_max: 2,
            colors: vec![RgbColor::BLACK; 2],
            speed_min: SPEED_SLOW,
            speed_max: SPEED_FAST,
            speed: SPEED_MEDIUM,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        },
        Mode {
            name: "Color Pulse".into(),
            value: MODE_COLOR_PULSE,
            flags: ModeFlags::HAS_SPEED
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | hw_flags,
            colors_min: 2,
            colors_max: 2,
            colors: vec![RgbColor::BLACK; 2],
            speed_min: SPEED_SLOW,
            speed_max: SPEED_FAST,
            speed: SPEED_MEDIUM,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        },
        Mode {
            name: "Color Wave".into(),
            value: MODE_COLOR_WAVE,
            flags: ModeFlags::HAS_SPEED
                | ModeFlags::HAS_DIRECTION_LR
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | hw_flags,
            colors_min: 2,
            colors_max: 2,
            colors: vec![RgbColor::BLACK; 2],
            speed_min: SPEED_SLOW,
            speed_max: SPEED_FAST,
            speed: SPEED_MEDIUM,
            direction: ModeDirection::Right,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        },
        Mode {
            name: "Static".into(),
            value: MODE_STATIC,
            flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | hw_flags,
            colors_min: 1,
            colors_max: 1,
            colors: vec![RgbColor::BLACK; 1],
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        },
        Mode {
            name: "Temperature".into(),
            value: MODE_TEMPERATURE,
            flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | hw_flags,
            colors_min: 3,
            colors_max: 3,
            colors: vec![RgbColor::BLACK; 3],
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        },
        Mode {
            name: "Visor".into(),
            value: MODE_VISOR,
            flags: ModeFlags::HAS_SPEED
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | hw_flags,
            colors_min: 2,
            colors_max: 2,
            colors: vec![RgbColor::BLACK; 2],
            speed_min: SPEED_SLOW,
            speed_max: SPEED_FAST,
            speed: SPEED_MEDIUM,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        },
        Mode {
            name: "Marquee".into(),
            value: MODE_MARQUEE,
            flags: ModeFlags::HAS_SPEED
                | ModeFlags::HAS_DIRECTION_LR
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | hw_flags,
            colors_min: 1,
            colors_max: 1,
            colors: vec![RgbColor::BLACK; 1],
            speed_min: SPEED_SLOW,
            speed_max: SPEED_FAST,
            speed: SPEED_MEDIUM,
            direction: ModeDirection::Right,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        },
        Mode {
            name: "Blink".into(),
            value: MODE_BLINK,
            flags: ModeFlags::HAS_SPEED
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | hw_flags,
            colors_min: 2,
            colors_max: 2,
            colors: vec![RgbColor::BLACK; 2],
            speed_min: SPEED_SLOW,
            speed_max: SPEED_FAST,
            speed: SPEED_MEDIUM,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        },
        Mode {
            name: "Sequential".into(),
            value: MODE_SEQUENTIAL,
            flags: ModeFlags::HAS_SPEED
                | ModeFlags::HAS_DIRECTION_LR
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | hw_flags,
            colors_min: 1,
            colors_max: 1,
            colors: vec![RgbColor::BLACK; 1],
            speed_min: SPEED_SLOW,
            speed_max: SPEED_FAST,
            speed: SPEED_MEDIUM,
            direction: ModeDirection::Right,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        },
        Mode {
            name: "Rainbow".into(),
            value: MODE_RAINBOW,
            flags: ModeFlags::HAS_SPEED | hw_flags,
            speed_min: SPEED_SLOW,
            speed_max: SPEED_FAST,
            speed: SPEED_MEDIUM,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::None,
            ..Default::default()
        },
    ]
}

impl RgbController for CorsairLightingNodeController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(MODE_DIRECT);
        if mode_val != MODE_DIRECT {
            return Ok(());
        }
        for z_idx in 0..self.state.zones.len() {
            if let Some(cols) = self.state.zone_colors(z_idx) {
                let cols = cols.to_vec();
                self.send_channel_direct(z_idx as u8, &cols)?;
            }
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        let mode_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(MODE_DIRECT);
        if mode_val != MODE_DIRECT {
            return Ok(());
        }
        if let Some(cols) = self.state.zone_colors(zone_idx) {
            let cols = cols.to_vec();
            self.send_channel_direct(zone_idx as u8, &cols)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value == MODE_DIRECT {
            self.device_update_leds()?;
        } else {
            for z_idx in 0..self.state.zones.len() {
                let leds_count = self.state.zones[z_idx].leds_count as u8;
                self.send_channel_effect(z_idx as u8, leds_count, &mode)?;
            }
        }
        let brightness = if mode.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
            mode.brightness.min(100) as u8
        } else {
            100
        };
        for ch in 0..self.state.zones.len() {
            self.send_brightness(ch as u8, brightness)?;
        }
        Ok(())
    }
}

pub fn detect_corsair_lighting_node(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != CORSAIR_VID {
            continue;
        }
        let Some(spec) = CORSAIR_NODES.iter().find(|s| s.pid == info.product_id) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match CorsairLightingNodeController::open(
                Box::new(dev),
                spec,
                format!("HID: {}", info.path_str),
            ) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {}: {e}", spec.name),
            },
            Err(e) => warn!("Failed to open {}: {e}", spec.name),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;

    #[test]
    fn lighting_node_all_7_pids_and_direct_framing() {
        assert_eq!(CORSAIR_NODES.len(), 7);
        for spec in CORSAIR_NODES {
            let mock = MockHidTransport::new();
            mock.push_read_response(vec![0x00, 0x00, 0x0A, 0x04]);
            let mut ctrl = CorsairLightingNodeController::open_with_pid(
                Box::new(mock.clone()),
                spec.pid,
                "HID: mock".into(),
            )
            .unwrap();
            assert_eq!(ctrl.state().version, "0.10.4");
            assert_eq!(ctrl.state().zones.len(), spec.channels);

            ctrl.resize_zone(0, 10).unwrap();
            ctrl.state_mut()
                .set_zone_leds(0, RgbColor::from_rgb(0x11, 0x22, 0x33))
                .unwrap();
            ctrl.device_update_leds().unwrap();

            let writes = mock.writes();
            // Firmware query + port state + R + G + B + commit = 6 writes
            assert_eq!(writes[0][1], PKT_FIRMWARE);
            assert_eq!(writes[1][1], PKT_PORT_STATE);
            assert_eq!(writes[1][3], PORT_STATE_SOFTWARE);
            assert_eq!(writes[2][1], PKT_DIRECT);
            assert_eq!(writes[2][4], 10);
            assert_eq!(writes[2][5], 0); // R plane
            assert_eq!(writes[2][6], 0x11);
            assert_eq!(writes[3][5], 1); // G plane
            assert_eq!(writes[3][6], 0x22);
            assert_eq!(writes[4][5], 2); // B plane
            assert_eq!(writes[4][6], 0x33);
            assert_eq!(writes[5][1], PKT_COMMIT);
            assert_eq!(writes[5][2], 0xFF);
        }
    }

    #[test]
    fn lighting_node_hardware_effect_framing() {
        let mock = MockHidTransport::new();
        let mut ctrl = CorsairLightingNodeController::open_with_pid(
            Box::new(mock.clone()),
            0x0C1E, // LS100
            "HID: mock".into(),
        )
        .unwrap();
        ctrl.resize_zone(0, 15).unwrap();
        let static_idx = ctrl.state().find_mode_index("Static").unwrap();
        ctrl.state_mut().active_mode = static_idx;
        ctrl.state_mut().modes[static_idx].colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        ctrl.device_update_mode().unwrap();

        let writes = mock.writes();
        assert!(writes.iter().any(|w| w[1] == PKT_RESET && w[2] == 0));
        assert!(writes.iter().any(|w| w[1] == PKT_BEGIN && w[2] == 0));
        assert!(writes
            .iter()
            .any(|w| w[1] == PKT_EFFECT_CONFIG && w[4] == 15 && w[5] == MODE_STATIC as u8 && w[10] == 0xAA));
        assert!(writes.iter().any(|w| w[1] == PKT_BRIGHTNESS && w[3] == 100));
    }
}
