use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::color::RgbColor;
use crate::types::{ControllerFlags, DeviceType, Led, Mode, Zone};

/// Shared mutable state embedded by every hardware or virtual `RgbController`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ControllerState {
    pub name: String,
    pub vendor: String,
    pub description: String,
    pub version: String,
    pub serial: String,
    pub location: String,
    pub device_type: DeviceType,
    pub flags: ControllerFlags,
    pub modes: Vec<Mode>,
    pub active_mode: usize,
    pub zones: Vec<Zone>,
    pub leds: Vec<Led>,
    pub colors: Vec<RgbColor>,
}

impl Default for ControllerState {
    fn default() -> Self {
        Self {
            name: String::new(),
            vendor: String::new(),
            description: String::new(),
            version: String::new(),
            serial: String::new(),
            location: String::new(),
            device_type: DeviceType::Unknown,
            flags: ControllerFlags::LOCAL,
            modes: Vec::new(),
            active_mode: 0,
            zones: Vec::new(),
            leds: Vec::new(),
            colors: Vec::new(),
        }
    }
}

impl ControllerState {
    /// Rebuild `start_idx`, `leds`, and `colors` buffers to stay synchronized with `zones`.
    pub fn setup_colors(&mut self) {
        let mut idx = 0usize;
        for zone in &mut self.zones {
            zone.start_idx = idx;
            idx += zone.leds_count as usize;
        }
        if self.leds.len() < idx {
            for i in self.leds.len()..idx {
                self.leds.push(Led {
                    name: format!("LED {}", i),
                    value: i as u32,
                });
            }
        } else {
            self.leds.truncate(idx);
        }
        self.colors.resize(idx, RgbColor::BLACK);
    }

    pub fn set_all_leds(&mut self, color: RgbColor) {
        self.colors.fill(color);
    }

    pub fn set_zone_leds(&mut self, zone_idx: usize, color: RgbColor) -> Result<()> {
        let Some(zone) = self.zones.get(zone_idx) else {
            bail!("zone index {} out of range", zone_idx);
        };
        let end = (zone.start_idx + zone.leds_count as usize).min(self.colors.len());
        for c in &mut self.colors[zone.start_idx..end] {
            *c = color;
        }
        Ok(())
    }

    pub fn set_zone_colors(&mut self, zone_idx: usize, colors: &[RgbColor]) -> Result<()> {
        let Some(zone) = self.zones.get(zone_idx) else {
            bail!("zone index {} out of range", zone_idx);
        };
        let count = (zone.leds_count as usize).min(colors.len());
        let end = (zone.start_idx + count).min(self.colors.len());
        let copy_len = end.saturating_sub(zone.start_idx);
        self.colors[zone.start_idx..zone.start_idx + copy_len]
            .copy_from_slice(&colors[..copy_len]);
        Ok(())
    }

    pub fn set_led(&mut self, led_idx: usize, color: RgbColor) -> Result<()> {
        let Some(slot) = self.colors.get_mut(led_idx) else {
            bail!("LED index {} out of range", led_idx);
        };
        *slot = color;
        Ok(())
    }

    pub fn zone_colors(&self, zone_idx: usize) -> Option<&[RgbColor]> {
        let zone = self.zones.get(zone_idx)?;
        let end = (zone.start_idx + zone.leds_count as usize).min(self.colors.len());
        Some(&self.colors[zone.start_idx..end])
    }

    pub fn find_mode_index(&self, name: &str) -> Option<usize> {
        self.modes
            .iter()
            .position(|m| m.name.eq_ignore_ascii_case(name))
    }

    pub fn has_direct_mode(&self) -> Option<usize> {
        self.find_mode_index("Direct")
    }
}

/// Core hardware abstraction implemented by every RGB device controller.
pub trait RgbController: Send {
    fn state(&self) -> &ControllerState;
    fn state_mut(&mut self) -> &mut ControllerState;

    /// Push all LED colors to the physical device.
    fn device_update_leds(&mut self) -> Result<()>;

    /// Push LED colors for a single zone to the physical device.
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    /// Push a single LED color to the physical device.
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    /// Apply the currently active mode (`state().active_mode`) to the physical device.
    fn device_update_mode(&mut self) -> Result<()>;

    /// Switch the device into its Direct / Custom per-LED mode.
    fn set_custom_mode(&mut self) -> Result<()> {
        if let Some(idx) = self.state().has_direct_mode() {
            self.state_mut().active_mode = idx;
            self.device_update_mode()?;
        }
        Ok(())
    }

    /// Resize a resizable zone (e.g. ARGB strip header).
    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        let state = self.state_mut();
        let Some(zone) = state.zones.get_mut(zone_idx) else {
            bail!("zone index {} out of range", zone_idx);
        };
        if new_size < zone.leds_min || new_size > zone.leds_max {
            bail!(
                "zone '{}' size {} outside [{}..={}]",
                zone.name,
                new_size,
                zone.leds_min,
                zone.leds_max
            );
        }
        zone.leds_count = new_size;
        state.setup_colors();
        Ok(())
    }

    /// Persist the active mode to onboard flash if supported.
    fn device_save_mode(&mut self) -> Result<()> {
        Ok(())
    }
}
