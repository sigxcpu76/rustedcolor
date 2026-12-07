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

pub const SIO_NCT6795_ID: u16 = 0xD350;
pub const SIO_NCT6797_ID: u16 = 0xD450;
pub const SIO_REG_LOGDEV: u8 = 0x07;
pub const SIO_REG_DEVID: u8 = 0x20;
pub const SIO_ID_MASK: u16 = 0xFFF8;

pub const MSI_SIO_LOGDEV_RGB: u8 = 0x12;
pub const MSI_SIO_RGB_REG_ENABLE: u8 = 0xE0;
pub const MSI_SIO_RGB_REG_CFG_1: u8 = 0xE4;
pub const MSI_SIO_RGB_REG_RED_1_0: u8 = 0xF0;
pub const MSI_SIO_RGB_REG_RED_3_2: u8 = 0xF1;
pub const MSI_SIO_RGB_REG_RED_5_4: u8 = 0xF2;
pub const MSI_SIO_RGB_REG_RED_7_6: u8 = 0xF3;
pub const MSI_SIO_RGB_REG_GREEN_1_0: u8 = 0xF4;
pub const MSI_SIO_RGB_REG_GREEN_3_2: u8 = 0xF5;
pub const MSI_SIO_RGB_REG_GREEN_5_4: u8 = 0xF6;
pub const MSI_SIO_RGB_REG_GREEN_7_6: u8 = 0xF7;
pub const MSI_SIO_RGB_REG_BLUE_1_0: u8 = 0xF8;
pub const MSI_SIO_RGB_REG_BLUE_3_2: u8 = 0xF9;
pub const MSI_SIO_RGB_REG_BLUE_5_4: u8 = 0xFA;
pub const MSI_SIO_RGB_REG_BLUE_7_6: u8 = 0xFB;
pub const MSI_SIO_RGB_REG_CFG_3: u8 = 0xFF;
pub const MSI_SIO_RGB_ENABLE_MASK: u8 = 0xE0;

const MSI_SUPERIO_ADDRS: [u16; 2] = [0x2E, 0x4E];

pub const MSI_COMPATIBLE_DEVICES: [(&str, bool); 50] = [
    ("7A40", false),
    ("7A34", false),
    ("7A39", false),
    ("7A38", false),
    ("7B79", false),
    ("7B73", false),
    ("7B61", false),
    ("7B54", false),
    ("7B49", false),
    ("7B48", false),
    ("7B45", false),
    ("7B44", false),
    ("7A59", false),
    ("7A57", false),
    ("7A68", false),
    ("7B40", false),
    ("7A94", false),
    ("7B06", false),
    ("7B08", false),
    ("7B09", false),
    ("7A58", false),
    ("7A62", false),
    ("7A69", false),
    ("7A70", false),
    ("7A72", false),
    ("7A78", false),
    ("7A79", false),
    ("7A37", false),
    ("7B89", true),
    ("7B90", true),
    ("7B19", true),
    ("7C02", true),
    ("7B75", true),
    ("7B22", true),
    ("7B23", true),
    ("7B24", true),
    ("7B27", true),
    ("7B30", true),
    ("7B31", true),
    ("7B51", true),
    ("7C04", true),
    ("7C00", true),
    ("7B98", true),
    ("7C22", true),
    ("7C24", true),
    ("7C01", true),
    ("7C39", true),
    ("7B86", true),
    ("7B87", true),
    ("7D95", false),
];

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

pub struct MsiRgbController {
    sio: Box<dyn SuperIoTransport>,
    sioaddr: u16,
    state: ControllerState,
}

impl MsiRgbController {
    pub fn open(
        mut sio: Box<dyn SuperIoTransport>,
        sioaddr: u16,
        invert: bool,
        dev_name: impl Into<String>,
    ) -> Result<Self> {
        // Initialize NCT6795/6797 RGB logical device (matching MSIRGBController.cpp:27-70)
        superio_outb(&mut *sio, sioaddr, SIO_REG_LOGDEV, 0x09)?;
        let mut val_at_2c = superio_inb(&mut *sio, sioaddr, 0x2C)?;
        val_at_2c &= 0b1111_0111;
        val_at_2c |= 0b0001_0000;
        superio_outb(&mut *sio, sioaddr, 0x2C, val_at_2c)?;

        superio_outb(&mut *sio, sioaddr, SIO_REG_LOGDEV, MSI_SIO_LOGDEV_RGB)?;
        let enable = superio_inb(&mut *sio, sioaddr, MSI_SIO_RGB_REG_ENABLE)?;
        if (enable & MSI_SIO_RGB_ENABLE_MASK) != MSI_SIO_RGB_ENABLE_MASK {
            superio_outb(&mut *sio, sioaddr, MSI_SIO_RGB_REG_ENABLE, 0xE0)?;
        }
        superio_outb(&mut *sio, sioaddr, MSI_SIO_RGB_REG_CFG_1, 0x00)?;

        let mut ff_val = 0b1110_0010u8;
        if invert {
            ff_val |= 0b0001_1100;
        }
        superio_outb(&mut *sio, sioaddr, MSI_SIO_RGB_REG_CFG_3, ff_val)?;
        superio_outb(&mut *sio, sioaddr, 0xFD, 0x00)?;

        let mut state = ControllerState {
            name: dev_name.into(),
            vendor: "MSI".into(),
            description: "MSI-RGB Device".into(),
            version: String::new(),
            serial: String::new(),
            location: format!("SIO: 0x{:X}", sioaddr),
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "MSI Zone".into(),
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
                name: "MSI LED".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK],
        };
        state.setup_colors();

        Ok(Self { sio, sioaddr, state })
    }

    pub fn set_color(&mut self, red: u8, green: u8, blue: u8) -> Result<()> {
        let r = red >> 4;
        let g = green >> 4;
        let b = blue >> 4;
        let r_packed = r | (r << 4);
        let g_packed = g | (g << 4);
        let b_packed = b | (b << 4);

        superio_outb(&mut *self.sio, self.sioaddr, SIO_REG_LOGDEV, MSI_SIO_LOGDEV_RGB)?;

        for reg in [
            MSI_SIO_RGB_REG_RED_1_0,
            MSI_SIO_RGB_REG_RED_3_2,
            MSI_SIO_RGB_REG_RED_5_4,
            MSI_SIO_RGB_REG_RED_7_6,
        ] {
            superio_outb(&mut *self.sio, self.sioaddr, reg, r_packed)?;
        }
        for reg in [
            MSI_SIO_RGB_REG_GREEN_1_0,
            MSI_SIO_RGB_REG_GREEN_3_2,
            MSI_SIO_RGB_REG_GREEN_5_4,
            MSI_SIO_RGB_REG_GREEN_7_6,
        ] {
            superio_outb(&mut *self.sio, self.sioaddr, reg, g_packed)?;
        }
        for reg in [
            MSI_SIO_RGB_REG_BLUE_1_0,
            MSI_SIO_RGB_REG_BLUE_3_2,
            MSI_SIO_RGB_REG_BLUE_5_4,
            MSI_SIO_RGB_REG_BLUE_7_6,
        ] {
            superio_outb(&mut *self.sio, self.sioaddr, reg, b_packed)?;
        }
        Ok(())
    }
}

impl RgbController for MsiRgbController {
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
        Ok(())
    }
}

pub fn match_msi_superio_board(manufacturer: &str, board_dmi: &str) -> Option<bool> {
    let valid_vendor = matches!(
        manufacturer,
        "Micro-Star International Co., Ltd." | "Micro-Star International Co., Ltd" | "MSI"
    );
    if !valid_vendor {
        return None;
    }
    MSI_COMPATIBLE_DEVICES
        .iter()
        .find(|(code, _)| board_dmi.contains(code))
        .map(|(_, invert)| *invert)
}

pub fn detect_msi_rgb_with(
    manufacturer: &str,
    board_dmi: &str,
    mut open_sio: impl FnMut() -> Result<Box<dyn SuperIoTransport>>,
) -> Vec<Box<dyn RgbController>> {
    // Check DMI vendor & board BEFORE opening/probing /dev/port so arbitrary SuperIO ports aren't poked blindly.
    let Some(invert) = match_msi_superio_board(manufacturer, board_dmi) else {
        return Vec::new();
    };

    let Ok(mut sio) = open_sio() else {
        debug!("MSIRGB: SuperIO transport unavailable (missing root/CAP_SYS_RAWIO?)");
        return Vec::new();
    };

    for sioaddr in MSI_SUPERIO_ADDRS {
        if superio_enter(&mut *sio, sioaddr).is_err() {
            continue;
        }
        let Ok(hi) = superio_inb(&mut *sio, sioaddr, SIO_REG_DEVID) else {
            continue;
        };
        let Ok(lo) = superio_inb(&mut *sio, sioaddr, SIO_REG_DEVID + 1) else {
            continue;
        };
        let chip_id = ((hi as u16) << 8) | (lo as u16);
        if matches!(chip_id & SIO_ID_MASK, SIO_NCT6795_ID | SIO_NCT6797_ID) {
            if let Ok(ctrl) =
                MsiRgbController::open(sio, sioaddr, invert, format!("MSI {board_dmi}"))
            {
                return vec![Box::new(ctrl)];
            }
            break;
        }
    }

    Vec::new()
}

pub fn detect_msi_rgb() -> Vec<Box<dyn RgbController>> {
    let manufacturer = read_dmi_board_vendor();
    let board_dmi = read_dmi_board_name();
    #[cfg(target_os = "linux")]
    {
        detect_msi_rgb_with(&manufacturer, &board_dmi, || {
            Ok(Box::new(LinuxDevPortSuperIo::open()?))
        })
    }
    #[cfg(target_os = "windows")]
    {
        detect_msi_rgb_with(&manufacturer, &board_dmi, || {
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
    fn msi_rgb_dmi_guard_and_permission_safety() {
        let mut opened = false;
        let res = detect_msi_rgb_with("Gigabyte", "X570 UD", || {
            opened = true;
            bail!("should not open");
        });
        assert!(!opened);
        assert!(res.is_empty());

        let res = detect_msi_rgb_with(
            "Micro-Star International Co., Ltd.",
            "B450 TOMAHAWK (MS-7C02)",
            || bail!("Permission denied"),
        );
        assert!(res.is_empty());
    }

    #[test]
    fn msi_rgb_probe_init_invert_and_4bit_color() {
        struct ScriptedSio {
            inner: MockSuperIoTransport,
            last_reg: u8,
        }
        impl SuperIoTransport for ScriptedSio {
            fn inb(&mut self, port: u16) -> Result<u8> {
                let _ = self.inner.inb(port)?;
                Ok(match (port, self.last_reg) {
                    (0x4F, 0x20) => 0xD4,
                    (0x4F, 0x21) => 0x50, // NCT6797
                    (0x4F, 0x2C) => 0x08,
                    (0x4F, 0xE0) => 0x00,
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
        let mut ctrls = detect_msi_rgb_with(
            "MSI",
            "B450 TOMAHAWK (MS-7C02)",
            move || {
                Ok(Box::new(ScriptedSio {
                    inner: mock_clone.clone(),
                    last_reg: 0,
                }))
            },
        );
        assert_eq!(ctrls.len(), 1);
        let ctrl = &mut ctrls[0];
        assert_eq!(ctrl.state().location, "SIO: 0x4E");

        ctrl.state_mut().set_led(0, RgbColor::from_rgb(0xAB, 0xCD, 0xEF)).unwrap();
        ctrl.device_update_leds().unwrap();

        let writes = mock.writes();
        // Inverted board (7C02) writes 0b1111_1110 = 0xFE to 0xFF
        assert!(writes.windows(2).any(|w| w == [(0x4E, 0xFF), (0x4F, 0xFE)]));
        // 4-bit color packing: 0xAB -> 0xAA, 0xCD -> 0xCC, 0xEF -> 0xEE
        assert!(writes.windows(2).any(|w| w == [(0x4E, 0xF0), (0x4F, 0xAA)]));
        assert!(writes.windows(2).any(|w| w == [(0x4E, 0xF4), (0x4F, 0xCC)]));
        assert!(writes.windows(2).any(|w| w == [(0x4E, 0xF8), (0x4F, 0xEE)]));
    }
}
