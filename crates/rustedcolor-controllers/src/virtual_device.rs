use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, Mode, ModeColorMode, ModeFlags, RgbColor,
    RgbController, Zone, ZoneType,
};

/// Virtual in-memory RGB controller for testing and previewing effects without physical hardware.
pub struct VirtualController {
    state: ControllerState,
}

impl VirtualController {
    pub fn new(name: impl Into<String>, led_count: u32) -> Self {
        let mut leds = Vec::with_capacity(led_count as usize);
        for i in 0..led_count {
            leds.push(Led {
                name: format!("Virtual LED {}", i + 1),
                value: i,
            });
        }
        Self {
            state: ControllerState {
                name: name.into(),
                vendor: "OpenRGB-rs".into(),
                description: "Virtual RGB Strip".into(),
                version: "1.0".into(),
                serial: "VIRTUAL-001".into(),
                location: "Virtual".into(),
                device_type: DeviceType::Virtual,
                flags: ControllerFlags::VIRTUAL,
                modes: vec![Mode {
                    name: "Direct".into(),
                    value: 0,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                }],
                active_mode: 0,
                zones: vec![Zone {
                    name: "Virtual Strip".into(),
                    zone_type: ZoneType::Linear,
                    start_idx: 0,
                    leds_count: led_count,
                    leds_min: 1,
                    leds_max: 256,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                }],
                leds,
                colors: vec![RgbColor::BLACK; led_count as usize],
            },
        }
    }
}

impl RgbController for VirtualController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}
