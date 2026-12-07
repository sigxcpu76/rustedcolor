use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cTransport, Led, Mode, ModeColorMode, ModeFlags,
    RgbColor, RgbController, Zone, ZoneType,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tracing::{debug, info};

use super::spd::{JEDEC_PATRIOT, SpdSlot};

pub const VIPER_ADDR: u8 = 0x77;

const VIPER_REG_START: u8 = 0xFF;
const VIPER_REG_STATIC: u8 = 0x01;
const VIPER_REG_APPLY: u8 = 0x35;
const VIPER_REG_LED_BASE: u8 = 0x30;
const VIPER_REG_COLOR_BASE: u8 = 0x3B;
const VIPER_REG_MODE: u8 = 0x03;

const VIPER_MODE_DIRECT_HW: u8 = 0x07;

pub const VIPER_MODE_DIRECT: i32 = 0xFFFF;
pub const VIPER_MODE_DARK: i32 = 0x00;
pub const VIPER_MODE_BREATHING: i32 = 0x01;
pub const VIPER_MODE_VIPER: i32 = 0x02;
pub const VIPER_MODE_HEARTBEAT: i32 = 0x03;
pub const VIPER_MODE_MARQUEE: i32 = 0x04;
pub const VIPER_MODE_RAINDROP: i32 = 0x05;
pub const VIPER_MODE_AURORA: i32 = 0x06;
pub const VIPER_MODE_NEON: i32 = 0x08;

const VIPER_SPEED_MIN: u32 = 0xC8;
const VIPER_SPEED_MAX: u32 = 0x14;
const VIPER_SPEED_DEFAULT: u32 = 0x64;

fn viper_mode_params(mode_val: i32) -> (i32, i32, i32) {
    // Returns (steps, sub_steps, fixed_speed) matching PatriotViperController.h
    match mode_val {
        VIPER_MODE_DARK => (-1, -1, -1),
        VIPER_MODE_BREATHING => (4, 1, 0x06),
        VIPER_MODE_VIPER => (4, 6, 0x3C),
        VIPER_MODE_HEARTBEAT => (6, 59, 0x3C),
        VIPER_MODE_MARQUEE => (3, 30, 0x3C),
        VIPER_MODE_RAINDROP => (-1, -1, -1),
        VIPER_MODE_AURORA => (4, 0, 0x3C),
        VIPER_MODE_NEON => (0, 5, 0x3C),
        _ => (-1, -1, -1),
    }
}

fn viper_get_delay(mode: u8, sub_step: i32, loop_end: bool) -> u64 {
    if loop_end {
        match mode as i32 {
            VIPER_MODE_VIPER => 7000,
            VIPER_MODE_BREATHING => 3000,
            VIPER_MODE_NEON => 600,
            VIPER_MODE_AURORA => 300,
            _ => 0,
        }
    } else if sub_step == 0 {
        match mode as i32 {
            VIPER_MODE_VIPER | VIPER_MODE_BREATHING => 3000,
            _ => 0,
        }
    } else if sub_step == 4 && mode as i32 == VIPER_MODE_VIPER {
        1000
    } else if sub_step == 5 && mode as i32 == VIPER_MODE_VIPER {
        590
    } else if mode as i32 == VIPER_MODE_NEON {
        600
    } else if mode as i32 == VIPER_MODE_HEARTBEAT {
        100
    } else if mode as i32 == VIPER_MODE_MARQUEE {
        300
    } else {
        0
    }
}

pub fn test_patriot_viper_controller(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    bus.write_quick(addr, 0).is_ok()
}

pub struct PatriotViperController {
    bus: Arc<Mutex<Box<dyn I2cTransport>>>,
    addr: u8,
    slots_valid: u8,
    hw_mode: u8,
    hw_speed: u8,
    state: ControllerState,
    stop_flag: Arc<(Mutex<bool>, Condvar)>,
    keepalive_handle: Option<JoinHandle<()>>,
}

impl Drop for PatriotViperController {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.stop_flag;
        if let Ok(mut stopped) = lock.lock() {
            *stopped = true;
            cvar.notify_all();
        }
        if let Some(handle) = self.keepalive_handle.take() {
            let _ = handle.join();
        }
    }
}

impl PatriotViperController {
    pub fn new(bus: Box<dyn I2cTransport>, addr: u8, slots_valid: u8) -> Self {
        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: VIPER_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Dark".into(),
                value: VIPER_MODE_DARK,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: VIPER_MODE_BREATHING,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_RANDOM_COLOR,
                speed_min: 0x06,
                speed_max: 0x06,
                speed: 0x06,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
            Mode {
                name: "Viper".into(),
                value: VIPER_MODE_VIPER,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_RANDOM_COLOR,
                speed_min: 0x3C,
                speed_max: 0x3C,
                speed: 0x3C,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
            Mode {
                name: "Heartbeat".into(),
                value: VIPER_MODE_HEARTBEAT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_RANDOM_COLOR,
                speed_min: 0x3C,
                speed_max: 0x3C,
                speed: 0x3C,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
            Mode {
                name: "Marquee".into(),
                value: VIPER_MODE_MARQUEE,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_RANDOM_COLOR,
                speed_min: 0x3C,
                speed_max: 0x3C,
                speed: 0x3C,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
            Mode {
                name: "Raindrop".into(),
                value: VIPER_MODE_RAINDROP,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR,
                speed_min: VIPER_SPEED_MIN,
                speed_max: VIPER_SPEED_MAX,
                speed: VIPER_SPEED_DEFAULT,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
            Mode {
                name: "Aurora".into(),
                value: VIPER_MODE_AURORA,
                flags: ModeFlags::HAS_RANDOM_COLOR,
                speed_min: 0x3C,
                speed_max: 0x3C,
                speed: 0x3C,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
            Mode {
                name: "Neon".into(),
                value: VIPER_MODE_NEON,
                flags: ModeFlags::HAS_RANDOM_COLOR,
                speed_min: 0x3C,
                speed_max: 0x3C,
                speed: 0x3C,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
        ];

        let zones = vec![Zone {
            name: "Patriot Viper RGB".into(),
            zone_type: ZoneType::Linear,
            leds_min: 5,
            leds_max: 5,
            leds_count: 5,
            start_idx: 0,
            ..Default::default()
        }];
        let leds = (0..5)
            .map(|i| Led {
                name: format!("Patriot Viper RGB LED {}", i + 1),
                value: i as u32,
            })
            .collect::<Vec<_>>();
        let colors = vec![RgbColor::default(); 5];

        let state = ControllerState {
            name: "Patriot Viper RGB".into(),
            vendor: "Patriot".into(),
            description: "Patriot Viper Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Dram,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors,
        };

        Self {
            bus: Arc::new(Mutex::new(bus)),
            addr,
            slots_valid,
            hw_mode: VIPER_MODE_DARK as u8,
            hw_speed: VIPER_SPEED_DEFAULT as u8,
            state,
            stop_flag: Arc::new((Mutex::new(false), Condvar::new())),
            keepalive_handle: None,
        }
    }

    pub fn slots_valid(&self) -> u8 {
        self.slots_valid
    }

    fn viper_reg_write_inner(
        bus: &mut dyn I2cTransport,
        addr: u8,
        reg: u8,
        val0: u8,
        val1: u8,
        val2: u8,
    ) -> Result<()> {
        bus.write_byte_data(addr, reg, val0)?;
        bus.write_byte_data(addr, val2, val1)?;
        Ok(())
    }

    fn viper_reg_write(&self, reg: u8, val0: u8, val1: u8, val2: u8) -> Result<()> {
        let mut bus = self.bus.lock().map_err(|_| anyhow::anyhow!("mutex poisoned"))?;
        Self::viper_reg_write_inner(bus.as_mut(), self.addr, reg, val0, val1, val2)
    }

    fn set_direct_led(&self, led: usize, c: RgbColor) -> Result<()> {
        self.viper_reg_write(VIPER_REG_START, 0xFF, 0xFF, 0xFF)?;
        self.viper_reg_write(VIPER_REG_STATIC, 0x04, 0x00, 0x00)?;
        self.viper_reg_write(VIPER_REG_LED_BASE + led as u8, c.r(), c.b(), c.g())?;
        self.viper_reg_write(VIPER_REG_APPLY, 0x01, 0x00, 0x00)?;
        Ok(())
    }

    fn set_direct_colors(&self) -> Result<()> {
        for (i, &c) in self.state.colors.iter().enumerate() {
            self.set_direct_led(i, c)?;
        }
        Ok(())
    }

    fn set_effect_led(&self, led: usize, c: RgbColor) -> Result<()> {
        self.viper_reg_write(VIPER_REG_START, 0xFF, 0xFF, 0xFF)?;
        self.viper_reg_write(VIPER_REG_STATIC, 0x04, 0x00, 0x00)?;
        self.viper_reg_write(VIPER_REG_COLOR_BASE + led as u8, c.r(), c.b(), c.g())?;
        self.viper_reg_write(VIPER_REG_MODE, self.hw_mode, 0x00, self.hw_speed)?;
        self.viper_reg_write(VIPER_REG_MODE, 0xAA, 0x00, 0x00)?;
        self.viper_reg_write(VIPER_REG_MODE, 0xFA, 0x00, 0x00)?;
        Ok(())
    }

    fn set_effect_colors(&self) -> Result<()> {
        for (i, &c) in self.state.colors.iter().enumerate() {
            self.set_effect_led(i, c)?;
        }
        Ok(())
    }

    fn stop_keepalive(&mut self) {
        let (lock, cvar) = &*self.stop_flag;
        if let Ok(mut stopped) = lock.lock() {
            *stopped = true;
            cvar.notify_all();
        }
        if let Some(handle) = self.keepalive_handle.take() {
            let _ = handle.join();
        }
        if let Ok(mut stopped) = lock.lock() {
            *stopped = false;
        }
    }
}

impl RgbController for PatriotViperController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode_val = self.state.modes[self.state.active_mode].value;
        if mode_val == VIPER_MODE_DIRECT {
            self.set_direct_colors()
        } else {
            self.set_effect_colors()
        }
    }

    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, led: usize) -> Result<()> {
        let mode_val = self.state.modes[self.state.active_mode].value;
        let c = self.state.colors[led];
        if mode_val == VIPER_MODE_DIRECT {
            self.set_direct_led(led, c)
        } else {
            self.set_effect_led(led, c)
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.stop_keepalive();

        let mode = &self.state.modes[self.state.active_mode];
        let mode_val = mode.value;
        let req_speed = mode.speed as u8;
        let color_mode = mode.color_mode;

        if mode_val == VIPER_MODE_DIRECT {
            self.viper_reg_write(VIPER_REG_START, 0xFF, 0xFF, 0xFF)?;
            self.viper_reg_write(VIPER_REG_STATIC, 0x04, 0x00, 0x00)?;
            self.viper_reg_write(VIPER_REG_MODE, VIPER_MODE_DIRECT_HW, 0x00, 0x00)?;
            return Ok(());
        }

        let (steps, sub_steps, fixed_speed) = viper_mode_params(mode_val);
        let mode_byte = mode_val as u8;
        let speed = if fixed_speed == -1 {
            req_speed
        } else {
            fixed_speed as u8
        };
        self.hw_mode = mode_byte;
        self.hw_speed = speed;

        if color_mode == ModeColorMode::Random {
            self.viper_reg_write(VIPER_REG_START, 0xFF, 0xFF, 0xFF)?;
            self.viper_reg_write(VIPER_REG_STATIC, 0x04, 0x00, 0x00)?;
            self.viper_reg_write(VIPER_REG_MODE, VIPER_MODE_DARK as u8, 0x00, 0x00)?;
            self.viper_reg_write(VIPER_REG_MODE, 0xAA, 0x00, 0x00)?;
            self.viper_reg_write(VIPER_REG_MODE, 0xFA, 0x00, 0x00)?;
        }

        if steps == -1 {
            self.viper_reg_write(VIPER_REG_START, 0xFF, 0xFF, 0xFF)?;
            self.viper_reg_write(VIPER_REG_STATIC, 0x04, 0x00, 0x00)?;
            self.viper_reg_write(VIPER_REG_MODE, mode_byte, 0x00, speed)?;
            self.viper_reg_write(VIPER_REG_MODE, 0xAA, 0x00, 0x00)?;
            self.viper_reg_write(VIPER_REG_MODE, 0xFA, 0x00, 0x00)?;
            return Ok(());
        }

        let bus = Arc::clone(&self.bus);
        let stop_flag = Arc::clone(&self.stop_flag);
        let addr = self.addr;
        let ready = Arc::new(AtomicBool::new(false));
        let ready_clone = Arc::clone(&ready);
        self.keepalive_handle = Some(thread::spawn(move || {
            ready_clone.store(true, Ordering::Release);
            let mut cur_step = 0i32;
            let mut cur_sub_step = 0i32;
            let (lock, cvar) = &*stop_flag;
            loop {
                if let Ok(g) = lock.lock()
                    && *g
                {
                    return;
                }
                if let Ok(mut b) = bus.lock() {
                    if cur_sub_step == 0 {
                        let _ = Self::viper_reg_write_inner(
                            b.as_mut(),
                            addr,
                            VIPER_REG_MODE,
                            mode_byte,
                            cur_step as u8,
                            speed,
                        );
                    }
                    let _ = Self::viper_reg_write_inner(
                        b.as_mut(),
                        addr,
                        VIPER_REG_MODE,
                        0xAA,
                        0x00,
                        cur_sub_step as u8,
                    );
                }

                let loop_end = cur_sub_step == sub_steps;
                let delay_ms = viper_get_delay(mode_byte, cur_sub_step, loop_end);

                if loop_end {
                    cur_sub_step = 0;
                    cur_step = if cur_step == steps { 0 } else { cur_step + 1 };
                } else {
                    cur_sub_step += 1;
                }

                let guard = match lock.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
                if *guard {
                    return;
                }
                if delay_ms > 0 {
                    let (guard, timeout) = match cvar.wait_timeout(guard, Duration::from_millis(delay_ms)) {
                        Ok(res) => res,
                        Err(_) => return,
                    };
                    if *guard || !timeout.timed_out() {
                        return;
                    }
                }
            }
        }));
        while !ready.load(Ordering::Acquire) {
            thread::yield_now();
        }
        Ok(())
    }
}

pub fn detect_patriot_viper_on_bus(
    mut bus: Box<dyn I2cTransport>,
    slots: &mut [SpdSlot],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let mut slots_valid: u8 = 0;

    for slot in slots.iter_mut() {
        if slot.jedec_id != JEDEC_PATRIOT {
            continue;
        }
        let mut sig = [0u8; 8];
        for (i, byte) in sig.iter_mut().enumerate() {
            *byte = slot.manufacturer_data(bus.as_mut(), i as u16);
        }
        if &sig == b"MICSYS_D" && slot.index() < 8 {
            slots_valid |= 1 << slot.index();
        }
    }

    if slots_valid != 0 {
        debug!("Patriot Viper checking 0x{:02X} on {}", VIPER_ADDR, bus.dev_path());
        if test_patriot_viper_controller(bus.as_mut(), VIPER_ADDR) {
            info!(
                "Detected Patriot Viper RGB (slots_valid=0x{:02X}) at {} (0x{:02X})",
                slots_valid,
                bus.dev_path(),
                VIPER_ADDR
            );
            out.push(Box::new(PatriotViperController::new(
                bus,
                VIPER_ADDR,
                slots_valid,
            )));
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockI2cTransport;

    #[test]
    fn direct_dark_and_raindrop_sequences_match_upstream() {
        // 1) Direct mode switch + Direct color update framing
        let direct_mock = MockI2cTransport::new("SMBus", "/dev/i2c-0");
        direct_mock.set_present_addrs(&[VIPER_ADDR]);
        let mut ctrl = PatriotViperController::new(Box::new(direct_mock.clone()), VIPER_ADDR, 0x01);
        ctrl.state_mut().active_mode = 0; // Direct
        ctrl.device_update_mode().unwrap();
        let writes = direct_mock.byte_writes();
        assert_eq!(
            writes,
            vec![
                (VIPER_ADDR, 0xFF, 0xFF),
                (VIPER_ADDR, 0xFF, 0xFF),
                (VIPER_ADDR, 0x01, 0x04),
                (VIPER_ADDR, 0x00, 0x00),
                (VIPER_ADDR, VIPER_REG_MODE, VIPER_MODE_DIRECT_HW),
                (VIPER_ADDR, 0x00, 0x00),
            ]
        );
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        ctrl.device_update_single_led(0).unwrap();
        let all_writes = direct_mock.byte_writes();
        assert_eq!(
            &all_writes[writes.len()..],
            &[
                (VIPER_ADDR, 0xFF, 0xFF),
                (VIPER_ADDR, 0xFF, 0xFF),
                (VIPER_ADDR, 0x01, 0x04),
                (VIPER_ADDR, 0x00, 0x00),
                (VIPER_ADDR, 0x30, 0x11), // R
                (VIPER_ADDR, 0x22, 0x33), // reg=G, val=B
                (VIPER_ADDR, 0x35, 0x01),
                (VIPER_ADDR, 0x00, 0x00),
            ]
        );

        // 2) Dark mode ends with 0xAA then 0xFA and no keepalive thread
        let dark_mock = MockI2cTransport::new("SMBus", "/dev/i2c-0");
        dark_mock.set_present_addrs(&[VIPER_ADDR]);
        let mut dark_ctrl = PatriotViperController::new(Box::new(dark_mock.clone()), VIPER_ADDR, 0x01);
        dark_ctrl.state_mut().active_mode = 1; // Dark
        dark_ctrl.device_update_mode().unwrap();
        assert!(dark_ctrl.keepalive_handle.is_none());
        assert_eq!(
            dark_mock.byte_writes(),
            vec![
                (VIPER_ADDR, 0xFF, 0xFF),
                (VIPER_ADDR, 0xFF, 0xFF),
                (VIPER_ADDR, 0x01, 0x04),
                (VIPER_ADDR, 0x00, 0x00),
                (VIPER_ADDR, VIPER_REG_MODE, 0x00),
                (VIPER_ADDR, 0x00, 0x00),
                (VIPER_ADDR, VIPER_REG_MODE, 0xAA),
                (VIPER_ADDR, 0x00, 0x00),
                (VIPER_ADDR, VIPER_REG_MODE, 0xFA),
                (VIPER_ADDR, 0x00, 0x00),
            ]
        );

        // 3) Raindrop runs synchronously with speed + 0xAA + 0xFA and NO keepalive thread
        let rain_mock = MockI2cTransport::new("SMBus", "/dev/i2c-0");
        rain_mock.set_present_addrs(&[VIPER_ADDR]);
        let mut rain_ctrl = PatriotViperController::new(Box::new(rain_mock.clone()), VIPER_ADDR, 0x01);
        let rain_idx = rain_ctrl
            .state()
            .modes
            .iter()
            .position(|m| m.value == VIPER_MODE_RAINDROP)
            .expect("raindrop mode");
        rain_ctrl.state_mut().active_mode = rain_idx;
        rain_ctrl.state_mut().modes[rain_idx].color_mode = ModeColorMode::PerLed;
        rain_ctrl.state_mut().modes[rain_idx].speed = 0x55;
        rain_ctrl.device_update_mode().unwrap();
        assert!(rain_ctrl.keepalive_handle.is_none());
        assert_eq!(
            rain_mock.byte_writes(),
            vec![
                (VIPER_ADDR, 0xFF, 0xFF),
                (VIPER_ADDR, 0xFF, 0xFF),
                (VIPER_ADDR, 0x01, 0x04),
                (VIPER_ADDR, 0x00, 0x00),
                (VIPER_ADDR, VIPER_REG_MODE, VIPER_MODE_RAINDROP as u8),
                (VIPER_ADDR, 0x55, 0x00),
                (VIPER_ADDR, VIPER_REG_MODE, 0xAA),
                (VIPER_ADDR, 0x00, 0x00),
                (VIPER_ADDR, VIPER_REG_MODE, 0xFA),
                (VIPER_ADDR, 0x00, 0x00),
            ]
        );
    }
}
