use anyhow::{Result, bail};
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HttpTransport, I2cBusInfo, Led, Mode,
    ModeColorMode, ModeFlags, NativeHttpClient, NativeUdpTransport, RgbController, SettingsManager,
    UdpTransport, Zone, ZoneType,
};
use tracing::warn;

use super::util::{JsonVal, json_escape, rgb_to_hue_xy_bri};

// ============================================================================
// 9. NanoleafController (HTTP REST 16021 + UDP 60222)
// ============================================================================

pub const NANOLEAF_DEFAULT_PORT: u16 = 16021;
pub const NANOLEAF_EXT_V2_PORT: u16 = 60222;
pub const NANOLEAF_DIRECT_EFFECT: &str = "*Dynamic*";
pub const NANOLEAF_LIGHT_PANELS: &str = "NL22";

pub struct NanoleafController {
    address: String,
    port: u16,
    auth_token: String,
    model: String,
    panel_ids: Vec<i32>,
    ext_udp_addr: String,
    http: Box<dyn HttpTransport>,
    udp: Box<dyn UdpTransport>,
    state: ControllerState,
}

impl NanoleafController {
    pub fn with_transports(
        address: &str,
        port: u16,
        auth_token: &str,
        http: Box<dyn HttpTransport>,
        udp: Box<dyn UdpTransport>,
    ) -> Result<Self> {
        let path = format!("/api/v1/{auth_token}");
        let resp = http.request("GET", address, port, &path, &[], None)?;
        if resp.status / 100 != 2 {
            bail!("Nanoleaf HTTP {} on {address}:{port}", resp.status);
        }
        let parsed = JsonVal::parse(&resp.body)
            .ok_or_else(|| anyhow::anyhow!("Nanoleaf: invalid info JSON"))?;

        let name = parsed
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Nanoleaf")
            .to_string();
        let serial = parsed
            .get("serialNo")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let manufacturer = parsed
            .get("manufacturer")
            .and_then(|v| v.as_str())
            .unwrap_or("Nanoleaf")
            .to_string();
        let firmware = parsed
            .get("firmwareVersion")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let model = parsed
            .get("model")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let selected_effect = parsed
            .get("effects")
            .and_then(|e| e.get("select"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let mut effects = Vec::new();
        if let Some(list) = parsed
            .get("effects")
            .and_then(|e| e.get("effectsList"))
            .and_then(|v| v.as_arr())
        {
            for item in list {
                if let Some(s) = item.as_str() {
                    effects.push(s.to_string());
                }
            }
        }

        let mut panel_ids = Vec::new();
        if let Some(pos_list) = parsed
            .get("panelLayout")
            .and_then(|p| p.get("layout"))
            .and_then(|l| l.get("positionData"))
            .and_then(|v| v.as_arr())
        {
            for p in pos_list {
                if let Some(pid) = p.get("panelId").and_then(|v| v.as_i64()) {
                    panel_ids.push(pid as i32);
                }
            }
        }

        let mut modes = vec![Mode {
            name: "Direct".into(),
            value: 0,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];
        let mut active_mode = 0usize;
        for eff_name in effects {
            let idx = modes.len();
            if eff_name == selected_effect {
                active_mode = idx;
            }
            modes.push(Mode {
                name: eff_name,
                value: idx as i32,
                flags: ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                color_mode: ModeColorMode::None,
                ..Default::default()
            });
        }

        let panel_count = panel_ids.len() as u32;
        let leds: Vec<Led> = panel_ids
            .iter()
            .map(|pid| Led {
                name: pid.to_string(),
                value: *pid as u32,
            })
            .collect();

        let mut state = ControllerState {
            name,
            vendor: manufacturer,
            description: model.clone(),
            version: firmware,
            serial,
            location: format!("{address}:{port}"),
            device_type: DeviceType::Light,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones: vec![Zone {
                name: "Nanoleaf Layout".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: panel_count,
                leds_min: panel_count,
                leds_max: panel_count,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        let mut ctrl = Self {
            address: address.to_string(),
            port,
            auth_token: auth_token.to_string(),
            model,
            panel_ids,
            ext_udp_addr: format!("{address}:{NANOLEAF_EXT_V2_PORT}"),
            http,
            udp,
            state,
        };

        if selected_effect == NANOLEAF_DIRECT_EFFECT {
            let _ = ctrl.start_external_control();
            ctrl.state.active_mode = 0;
        }

        Ok(ctrl)
    }

    pub fn start_external_control(&mut self) -> Result<()> {
        let is_v1 = self.model == NANOLEAF_LIGHT_PANELS;
        let ver = if is_v1 { "v1" } else { "v2" };
        let body = format!(
            r#"{{"write":{{"command":"display","animType":"extControl","extControlVersion":"{ver}"}}}}"#
        );
        let path = format!("/api/v1/{}/effects", self.auth_token);
        let resp = self.http.request(
            "PUT",
            &self.address,
            self.port,
            &path,
            &[("Content-Type", "application/json")],
            Some(body.as_bytes()),
        )?;
        if resp.status / 100 != 2 {
            bail!("Nanoleaf extControl failed with HTTP {}", resp.status);
        }
        if is_v1
            && let Some(parsed) = JsonVal::parse(&resp.body)
            && let (Some(ip), Some(p)) = (
                parsed.get("streamControlIpAddr").and_then(|v| v.as_str()),
                parsed.get("streamControlPort").and_then(|v| v.as_u64()),
            )
        {
            self.ext_udp_addr = format!("{ip}:{p}");
        } else {
            self.ext_udp_addr = format!("{}:{NANOLEAF_EXT_V2_PORT}", self.address);
        }
        Ok(())
    }

    pub fn build_ext_packet(&self) -> Vec<u8> {
        let size = self.panel_ids.len();
        if self.model == NANOLEAF_LIGHT_PANELS {
            let mut msg = Vec::with_capacity(1 + size * 7);
            msg.push(size as u8);
            for (i, &pid) in self.panel_ids.iter().enumerate() {
                let c = self.state.colors.get(i).copied().unwrap_or_default();
                msg.push(pid as u8);
                msg.push(1); // nFrames
                msg.push(c.r());
                msg.push(c.g());
                msg.push(c.b());
                msg.push(0); // W
                msg.push(0); // transitionTime
            }
            msg
        } else {
            let mut msg = Vec::with_capacity(2 + size * 8);
            msg.push(((size >> 8) & 0xFF) as u8);
            msg.push((size & 0xFF) as u8);
            for (i, &pid) in self.panel_ids.iter().enumerate() {
                let c = self.state.colors.get(i).copied().unwrap_or_default();
                msg.push(((pid >> 8) & 0xFF) as u8);
                msg.push((pid & 0xFF) as u8);
                msg.push(c.r());
                msg.push(c.g());
                msg.push(c.b());
                msg.push(0); // W
                msg.push(0); // transitionTime H
                msg.push(0); // transitionTime L
            }
            msg
        }
    }
}

impl RgbController for NanoleafController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let pkt = self.build_ext_packet();
        self.udp.send_to(&self.ext_udp_addr, &pkt)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        if self.state.active_mode == 0 {
            self.start_external_control()?;
        } else {
            let (name, brightness) = {
                let m = &self.state.modes[self.state.active_mode];
                (m.name.clone(), m.brightness)
            };
            let eff_body = format!(r#"{{"select":{}}}"#, json_escape(&name));
            let eff_path = format!("/api/v1/{}/effects", self.auth_token);
            self.http.request(
                "PUT",
                &self.address,
                self.port,
                &eff_path,
                &[("Content-Type", "application/json")],
                Some(eff_body.as_bytes()),
            )?;

            let bri_body = format!(r#"{{"brightness":{{"value":{brightness}}}}}"#);
            let bri_path = format!("/api/v1/{}/state", self.auth_token);
            self.http.request(
                "PUT",
                &self.address,
                self.port,
                &bri_path,
                &[("Content-Type", "application/json")],
                Some(bri_body.as_bytes()),
            )?;
        }
        Ok(())
    }
}

pub fn detect_nanoleaf(
    settings: &SettingsManager,
    _i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("NanoleafDevices") else {
        return out;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };
    for entry in devices {
        let Some(ip) = entry.get("ip").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(port) = entry.get("port").and_then(|v| v.as_u64()) else {
            continue;
        };
        let Some(token) = entry.get("auth_token").and_then(|v| v.as_str()) else {
            continue;
        };
        if ip.is_empty() || port == 0 || token.is_empty() {
            continue;
        }
        let Ok(udp) = NativeUdpTransport::bind("0.0.0.0:0") else {
            continue;
        };
        match NanoleafController::with_transports(
            ip,
            port as u16,
            token,
            Box::new(NativeHttpClient::new()),
            Box::new(udp),
        ) {
            Ok(ctrl) => out.push(Box::new(ctrl)),
            Err(e) => warn!("Nanoleaf failed for {ip}:{port}: {e}"),
        }
    }
    out
}

// ============================================================================
// 10. PhilipsHueController & PhilipsHueEntertainmentController
// ============================================================================

pub const HUE_ENTERTAINMENT_PORT: u16 = 2100;

pub struct PhilipsHueController {
    bridge_ip: String,
    username: String,
    light_id: String,
    dark: bool,
    http: Box<dyn HttpTransport>,
    state: ControllerState,
}

impl PhilipsHueController {
    #[allow(clippy::too_many_arguments)]
    pub fn with_transport(
        bridge_ip: &str,
        username: &str,
        light_id: &str,
        model_id: &str,
        manufacturer: &str,
        sw_version: &str,
        unique_id: &str,
        http: Box<dyn HttpTransport>,
    ) -> Self {
        let mut state = ControllerState {
            name: format!("{manufacturer} {model_id}"),
            vendor: manufacturer.to_string(),
            description: "Philips Hue Device".into(),
            version: sw_version.to_string(),
            serial: unique_id.to_string(),
            location: format!("IP: {bridge_ip}"),
            device_type: DeviceType::Light,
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
                name: "RGB Light".into(),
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
                name: "RGB Light".into(),
                value: 0,
            }],
            colors: Vec::new(),
        };
        state.setup_colors();

        Self {
            bridge_ip: bridge_ip.to_string(),
            username: username.to_string(),
            light_id: light_id.to_string(),
            dark: false,
            http,
            state,
        }
    }
}

impl RgbController for PhilipsHueController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or_default();
        let is_black = c.r() == 0 && c.g() == 0 && c.b() == 0;
        let path = format!("/api/{}/lights/{}/state", self.username, self.light_id);
        if is_black {
            if !self.dark {
                let body = r#"{"on":false,"transitiontime":0}"#;
                self.http.request(
                    "PUT",
                    &self.bridge_ip,
                    80,
                    &path,
                    &[("Content-Type", "application/json")],
                    Some(body.as_bytes()),
                )?;
            }
            self.dark = true;
        } else {
            self.dark = false;
            let (x, y, bri) = rgb_to_hue_xy_bri(c.r(), c.g(), c.b());
            let body = format!(
                r#"{{"on":true,"xy":[{x:.4},{y:.4}],"bri":{bri},"transitiontime":0}}"#
            );
            self.http.request(
                "PUT",
                &self.bridge_ip,
                80,
                &path,
                &[("Content-Type", "application/json")],
                Some(body.as_bytes()),
            )?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub struct PhilipsHueEntertainmentController {
    bridge_ip: String,
    username: String,
    group_id: String,
    light_ids: Vec<u16>,
    connected: bool,
    seq: u8,
    http: Box<dyn HttpTransport>,
    udp: Box<dyn UdpTransport>,
    state: ControllerState,
}

impl PhilipsHueEntertainmentController {
    pub fn with_transports(
        bridge_ip: &str,
        username: &str,
        group_id: &str,
        group_name: &str,
        light_ids: Vec<u16>,
        http: Box<dyn HttpTransport>,
        udp: Box<dyn UdpTransport>,
    ) -> Self {
        let num_leds = light_ids.len() as u32;
        let leds = (0..num_leds)
            .map(|i| Led {
                name: "RGB Light".into(),
                value: i,
            })
            .collect();
        let mut state = ControllerState {
            name: group_name.to_string(),
            vendor: String::new(),
            description: "Philips Hue Entertainment Mode Device".into(),
            version: String::new(),
            serial: String::new(),
            location: format!("IP: {bridge_ip}"),
            device_type: DeviceType::Light,
            flags: ControllerFlags::LOCAL,
            modes: vec![
                Mode {
                    name: "Direct".into(),
                    value: 0,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Disconnected".into(),
                    value: 1,
                    flags: ModeFlags::empty(),
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
            ],
            active_mode: 1,
            zones: vec![Zone {
                name: "RGB Light".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: num_leds,
                leds_min: num_leds,
                leds_max: num_leds,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self {
            bridge_ip: bridge_ip.to_string(),
            username: username.to_string(),
            group_id: group_id.to_string(),
            light_ids,
            connected: false,
            seq: 0,
            http,
            udp,
            state,
        }
    }

    pub fn build_huestream_packet(&self) -> Vec<u8> {
        let mut pkt = Vec::with_capacity(16 + self.light_ids.len() * 9);
        pkt.extend_from_slice(b"HueStream");
        pkt.extend_from_slice(&[0x01, 0x00]); // version 1.0
        pkt.push(self.seq);
        pkt.extend_from_slice(&[0x00, 0x00]); // reserved
        pkt.push(0x00); // color space RGB
        pkt.push(0x00); // reserved
        for (idx, &lid) in self.light_ids.iter().enumerate() {
            let c = self.state.colors.get(idx).copied().unwrap_or_default();
            pkt.push(0x00); // light type
            pkt.push((lid >> 8) as u8);
            pkt.push((lid & 0xFF) as u8);
            pkt.push(c.r());
            pkt.push(c.r());
            pkt.push(c.g());
            pkt.push(c.g());
            pkt.push(c.b());
            pkt.push(c.b());
        }
        pkt
    }
}

impl RgbController for PhilipsHueEntertainmentController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.active_mode == 0 && self.connected {
            let pkt = self.build_huestream_packet();
            self.seq = self.seq.wrapping_add(1);
            self.udp
                .send_to(&format!("{}:{HUE_ENTERTAINMENT_PORT}", self.bridge_ip), &pkt)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let path = format!("/api/{}/groups/{}", self.username, self.group_id);
        if self.state.active_mode == 0 {
            if !self.connected {
                let _ = self.http.request(
                    "PUT",
                    &self.bridge_ip,
                    80,
                    &path,
                    &[("Content-Type", "application/json")],
                    Some(br#"{"stream":{"active":true}}"#),
                )?;
                self.connected = true;
            }
        } else if self.connected {
            let _ = self.http.request(
                "PUT",
                &self.bridge_ip,
                80,
                &path,
                &[("Content-Type", "application/json")],
                Some(br#"{"stream":{"active":false}}"#),
            )?;
            self.connected = false;
        }
        Ok(())
    }
}

pub fn detect_philips_hue_with_http(
    settings: &SettingsManager,
    http_factory: &dyn Fn() -> Box<dyn HttpTransport>,
    udp_factory: &dyn Fn() -> Option<Box<dyn UdpTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("PhilipsHueDevices") else {
        return out;
    };
    let Some(bridges) = section.get("bridges").and_then(|v| v.as_array()) else {
        return out;
    };
    for bridge in bridges {
        let ip = bridge.get("ip").and_then(|v| v.as_str()).unwrap_or("");
        let username = bridge
            .get("username")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if ip.is_empty() || username.is_empty() {
            continue;
        }
        let http = http_factory();
        let use_entertainment = bridge
            .get("entertainment")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        if use_entertainment {
            let path = format!("/api/{username}/groups");
            if let Ok(resp) = http.request("GET", ip, 80, &path, &[], None)
                && resp.status / 100 == 2
                && let Some(JsonVal::Obj(groups)) = JsonVal::parse(&resp.body)
            {
                for (gid, gval) in groups {
                    if gval.get("type").and_then(|v| v.as_str()) == Some("Entertainment") {
                        let gname = gval
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("Entertainment");
                        let light_ids: Vec<u16> = gval
                            .get("lights")
                            .and_then(|v| v.as_arr())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|x| x.as_str().and_then(|s| s.parse::<u16>().ok()))
                                    .collect()
                            })
                            .unwrap_or_default();
                        if let Some(udp) = udp_factory() {
                            out.push(Box::new(PhilipsHueEntertainmentController::with_transports(
                                ip,
                                username,
                                &gid,
                                gname,
                                light_ids,
                                http_factory(),
                                udp,
                            )));
                        }
                    }
                }
            }
        } else {
            let path = format!("/api/{username}/lights");
            if let Ok(resp) = http.request("GET", ip, 80, &path, &[], None)
                && resp.status / 100 == 2
                && let Some(JsonVal::Obj(lights)) = JsonVal::parse(&resp.body)
            {
                for (lid, lval) in lights {
                    let has_color = lval
                        .get("state")
                        .and_then(|s| s.get("xy").or_else(|| s.get("colormode")))
                        .is_some();
                    if !has_color {
                        continue;
                    }
                    let model = lval.get("modelid").and_then(|v| v.as_str()).unwrap_or("");
                    let mfg = lval
                        .get("manufacturername")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Philips");
                    let sw = lval.get("swversion").and_then(|v| v.as_str()).unwrap_or("");
                    let uid = lval.get("uniqueid").and_then(|v| v.as_str()).unwrap_or("");
                    out.push(Box::new(PhilipsHueController::with_transport(
                        ip,
                        username,
                        &lid,
                        model,
                        mfg,
                        sw,
                        uid,
                        http_factory(),
                    )));
                }
            }
        }
    }
    out
}

pub fn detect_philips_hue(
    settings: &SettingsManager,
    _i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    detect_philips_hue_with_http(
        settings,
        &|| Box::new(NativeHttpClient::new()),
        &|| NativeUdpTransport::bind("0.0.0.0:0").ok().map(|u| Box::new(u) as Box<dyn UdpTransport>),
    )
}
