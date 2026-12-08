use anyhow::Result;
#[cfg(target_os = "linux")]
use rustedcolor_core::LinuxDevPortSuperIo;
#[cfg(target_os = "windows")]
use rustedcolor_core::WindowsPawnIoSuperIo;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, Mode, ModeColorMode, ModeFlags, RgbColor,
    RgbController, SuperIoTransport, Zone, ZoneType, read_dmi_board_name, read_dmi_board_vendor,
};
use tracing::debug;

pub const SIO_ITE8620_ID: u16 = 0x8620;
pub const SIO_ITE8628_ID: u16 = 0x8628;
pub const SIO_ITE8686_ID: u16 = 0x8686;
pub const SIO_ITE8688_ID: u16 = 0x8688;
pub const SIO_ITE8728_ID: u16 = 0x8728;
pub const SIO_ITE8792_ID_MASKED: u16 = 0x8790;
pub const SIO_REG_DEVID: u8 = 0x20;
pub const SIO_ID_MASK: u16 = 0xFFF8;

const GIGABYTE_SUPERIO_ADDRS: [u16; 2] = [0x2E, 0x4E];
const GIGABYTE_COMPATIBLE_BOARDS: [&str; 2] = ["X570 UD", "Z390 DESIGNARE-CF"];

const GIGABYTE_MODE1_STATIC: i32 = 0x00;
const GIGABYTE_MODE1_RAINBOW: i32 = 0x01;
const GIGABYTE_MODE1_BREATHING: i32 = 0x02;
const GIGABYTE_MODE1_FLASHING: i32 = 0x03;

fn superio_enter(sio: &mut dyn SuperIoTransport, sioaddr: u16) -> Result<()> {
    sio.outb(sioaddr, 0x87)?;
    sio.outb(sioaddr, 0x87)?;
    Ok(())
}

fn superio_inb(sio: &mut dyn SuperIoTransport, sioaddr: u16, reg: u8) -> Result<u8> {
    sio.outb(sioaddr, reg)?;
    sio.inb(sioaddr + 1)
}

fn superio_outb(sio: &mut dyn SuperIoTransport, sioaddr: u16, reg: u8, val: u8) -> Result<()> {
    sio.outb(sioaddr, reg)?;
    sio.outb(sioaddr + 1, val)
}

fn gigabyte_superio_enter(sio: &mut dyn SuperIoTransport, sioaddr: u16) -> Result<()> {
    superio_enter(sio, sioaddr)?;
    let _ = superio_inb(sio, sioaddr, 0x87)?;
    let _ = superio_inb(sio, sioaddr, 0x01)?;
    let _ = superio_inb(sio, sioaddr, 0x55)?;
    let _ = superio_inb(sio, sioaddr, 0x55)?;
    Ok(())
}

pub struct GigabyteSuperIoRgbController {
    sio: Box<dyn SuperIoTransport>,
    sioaddr: u16,
    state: ControllerState,
}

impl GigabyteSuperIoRgbController {
    pub fn new(sio: Box<dyn SuperIoTransport>, sioaddr: u16, dev_name: impl Into<String>) -> Self {
        let dev_name = dev_name.into();
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: GIGABYTE_MODE1_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".into(),
                value: GIGABYTE_MODE1_RAINBOW,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: GIGABYTE_MODE1_BREATHING,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Flashing".into(),
                value: GIGABYTE_MODE1_FLASHING,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: dev_name,
            vendor: "Gigabyte".into(),
            description: "Gigabyte SuperIO RGB Device".into(),
            version: String::new(),
            serial: String::new(),
            location: format!("SIO: 0x{:X}", sioaddr),
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Gigabyte Zone".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![Led {
                name: "LED_C1".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK],
        };
        state.setup_colors();

        Self { sio, sioaddr, state }
    }

    fn chip_entry(&mut self) -> Result<()> {
        gigabyte_superio_enter(&mut *self.sio, self.sioaddr)?;
        superio_outb(&mut *self.sio, self.sioaddr, 0x07, 0x00)
    }

    fn chip_exit(&mut self) -> Result<()> {
        superio_outb(&mut *self.sio, self.sioaddr, 0x02, 0x01)
    }

    pub fn set_color(&mut self, red: u8, green: u8, blue: u8) -> Result<()> {
        self.chip_entry()?;
        superio_outb(&mut *self.sio, self.sioaddr, 0xB3, red)?;
        superio_outb(&mut *self.sio, self.sioaddr, 0xB4, green)?;
        superio_outb(&mut *self.sio, self.sioaddr, 0xB5, blue)?;
        superio_outb(&mut *self.sio, self.sioaddr, 0xC3, red)?;
        superio_outb(&mut *self.sio, self.sioaddr, 0xC4, green)?;
        superio_outb(&mut *self.sio, self.sioaddr, 0xC5, blue)?;
        self.chip_exit()
    }

    pub fn set_mode(&mut self, new_mode: i32) -> Result<()> {
        if !(GIGABYTE_MODE1_STATIC..=GIGABYTE_MODE1_FLASHING).contains(&new_mode) {
            return Ok(());
        }
        self.chip_entry()?;
        match new_mode {
            GIGABYTE_MODE1_STATIC => {
                superio_outb(&mut *self.sio, self.sioaddr, 0xB0, 0x0F)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xB1, 0x00)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xB2, 0x20)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC0, 0x0F)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC1, 0x00)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC2, 0x10)?;
            }
            GIGABYTE_MODE1_RAINBOW => {
                superio_outb(&mut *self.sio, self.sioaddr, 0xB0, 0x00)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xB1, 0x00)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xB2, 0xA0)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xB0, 0x7F)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC0, 0x00)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC1, 0x00)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC2, 0x90)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC0, 0x7F)?;
            }
            GIGABYTE_MODE1_BREATHING => {
                superio_outb(&mut *self.sio, self.sioaddr, 0xB0, 0x8F)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xB1, 0x00)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xB2, 0x20)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC0, 0x8F)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC1, 0x00)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC2, 0x10)?;
            }
            GIGABYTE_MODE1_FLASHING => {
                superio_outb(&mut *self.sio, self.sioaddr, 0xB0, 0x0F)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xB1, 0x08)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xB2, 0x20)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC0, 0x0F)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC1, 0x08)?;
                superio_outb(&mut *self.sio, self.sioaddr, 0xC2, 0x10)?;
            }
            _ => {}
        }
        self.chip_exit()
    }
}

impl RgbController for GigabyteSuperIoRgbController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        self.set_color(c.r(), c.g(), c.b())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode_val = self.state.modes[self.state.active_mode].value;
        self.set_mode(mode_val)
    }
}

pub fn is_compatible_gigabyte_superio_board(manufacturer: &str, board_dmi: &str) -> bool {
    manufacturer == "Gigabyte Technology Co., Ltd."
        && GIGABYTE_COMPATIBLE_BOARDS
            .iter()
            .any(|b| board_dmi.contains(b))
}

pub fn detect_gigabyte_superio_with(
    manufacturer: &str,
    board_dmi: &str,
    mut open_sio: impl FnMut() -> Result<Box<dyn SuperIoTransport>>,
) -> Vec<Box<dyn RgbController>> {
    // Check DMI vendor & board BEFORE opening/probing /dev/port so arbitrary SuperIO ports aren't poked blindly.
    if !is_compatible_gigabyte_superio_board(manufacturer, board_dmi) {
        return Vec::new();
    }

    let Ok(mut sio) = open_sio() else {
        debug!("GigabyteSuperIORGB: SuperIO transport unavailable (missing root/CAP_SYS_RAWIO?)");
        return Vec::new();
    };

    for sioaddr in GIGABYTE_SUPERIO_ADDRS {
        if gigabyte_superio_enter(&mut *sio, sioaddr).is_err() {
            continue;
        }
        let Ok(hi) = superio_inb(&mut *sio, sioaddr, SIO_REG_DEVID) else {
            continue;
        };
        let Ok(lo) = superio_inb(&mut *sio, sioaddr, SIO_REG_DEVID + 1) else {
            continue;
        };
        let chip_id = ((hi as u16) << 8) | (lo as u16);
        if matches!(
            chip_id & SIO_ID_MASK,
            SIO_ITE8620_ID | SIO_ITE8628_ID | SIO_ITE8688_ID | SIO_ITE8728_ID | SIO_ITE8792_ID_MASKED
        ) || chip_id == SIO_ITE8686_ID
        {
            return vec![Box::new(GigabyteSuperIoRgbController::new(
                sio,
                sioaddr,
                format!("Gigabyte {board_dmi}"),
            ))];
        }
    }

    Vec::new()
}

pub fn detect_gigabyte_superio() -> Vec<Box<dyn RgbController>> {
    let manufacturer = read_dmi_board_vendor();
    let board_dmi = read_dmi_board_name();
    #[cfg(target_os = "linux")]
    {
        detect_gigabyte_superio_with(&manufacturer, &board_dmi, || {
            Ok(Box::new(LinuxDevPortSuperIo::open()?))
        })
    }
    #[cfg(target_os = "windows")]
    {
        detect_gigabyte_superio_with(&manufacturer, &board_dmi, || {
            Ok(Box::new(WindowsPawnIoSuperIo::open()?))
        })
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (manufacturer, board_dmi);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::bail;
    use rustedcolor_core::mock_transport::MockSuperIoTransport;

    #[test]
    fn gigabyte_superio_dmi_guard_and_permission_safety() {
        // Non-Gigabyte DMI must never even attempt to open SuperIO.
        let mut opened = false;
        let res = detect_gigabyte_superio_with("ASUS", "ROG CROSSHAIR", || {
            opened = true;
            bail!("should not open");
        });
        assert!(!opened);
        assert!(res.is_empty());

        // Matching DMI when /dev/port lacks permission returns empty cleanly without panic.
        let res = detect_gigabyte_superio_with(
            "Gigabyte Technology Co., Ltd.",
            "X570 UD",
            || bail!("Permission denied"),
        );
        assert!(res.is_empty());
    }

    #[test]
    fn gigabyte_superio_probe_and_registers() {
        // Wrap MockSuperIoTransport to return chip ID 0x8688 on reg 0x20/0x21 reads.
        struct ScriptedSio {
            inner: MockSuperIoTransport,
            last_reg: u8,
        }
        impl SuperIoTransport for ScriptedSio {
            fn inb(&mut self, port: u16) -> Result<u8> {
                let _ = self.inner.inb(port)?;
                Ok(match (port, self.last_reg) {
                    (0x2F, 0x20) => 0x86,
                    (0x2F, 0x21) => 0x88,
                    _ => 0x00,
                })
            }
            fn outb(&mut self, port: u16, val: u8) -> Result<()> {
                if port == 0x2E || port == 0x4E {
                    self.last_reg = val;
                }
                self.inner.outb(port, val)
            }
        }

        let mock = MockSuperIoTransport::new();
        let mock_clone = mock.clone();
        let mut ctrls = detect_gigabyte_superio_with(
            "Gigabyte Technology Co., Ltd.",
            "X570 UD",
            move || {
                Ok(Box::new(ScriptedSio {
                    inner: mock_clone.clone(),
                    last_reg: 0,
                }))
            },
        );
        assert_eq!(ctrls.len(), 1);
        let ctrl = &mut ctrls[0];
        assert_eq!(ctrl.state().name, "Gigabyte X570 UD");
        assert_eq!(ctrl.state().location, "SIO: 0x2E");

        ctrl.state_mut().set_led(0, RgbColor::from_rgb(0x11, 0x22, 0x33)).unwrap();
        ctrl.device_update_leds().unwrap();
        ctrl.state_mut().active_mode = 2; // Rainbow
        ctrl.device_update_mode().unwrap();

        let writes = mock.writes();
        assert!(writes.windows(4).any(|w| w == [(0x2E, 0xB3), (0x2F, 0x11), (0x2E, 0xB4), (0x2F, 0x22)]));
        assert!(writes.windows(4).any(|w| w == [(0x2E, 0xC3), (0x2F, 0x11), (0x2E, 0xC4), (0x2F, 0x22)]));
        assert!(writes.windows(2).any(|w| w == [(0x2E, 0xB2), (0x2F, 0xA0)]));
    }
}
