use anyhow::Result;
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use rustedcolor_core::ResourceManager;
use parking_lot::Mutex;
use std::io::{Cursor, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tracing::{debug, info, warn};

use crate::protocol::{
    OPENRGB_SDK_PORT, OPENRGB_SDK_PROTOCOL_VERSION, PacketHeader, PacketId, read_color, read_mode,
    serialize_controller_data,
};

#[derive(Clone, Debug)]
pub struct ConnectedClient {
    pub addr: SocketAddr,
    pub name: String,
    pub protocol_version: u32,
}

pub struct SdkServer {
    rm: Arc<ResourceManager>,
    host: String,
    port: u16,
    running: Arc<AtomicBool>,
    clients: Arc<Mutex<Vec<ConnectedClient>>>,
    thread: Option<JoinHandle<()>>,
}

impl SdkServer {
    pub fn new(rm: Arc<ResourceManager>, host: impl Into<String>, port: u16) -> Self {
        Self {
            rm,
            host: host.into(),
            port,
            running: Arc::new(AtomicBool::new(false)),
            clients: Arc::new(Mutex::new(Vec::new())),
            thread: None,
        }
    }

    pub fn default_localhost(rm: Arc<ResourceManager>) -> Self {
        Self::new(rm, "127.0.0.1", OPENRGB_SDK_PORT)
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn clients(&self) -> Vec<ConnectedClient> {
        self.clients.lock().clone()
    }

    pub fn start(&mut self) -> Result<()> {
        if self.is_running() {
            return Ok(());
        }
        let bind_addr = format!("{}:{}", self.host, self.port);
        let listener = TcpListener::bind(&bind_addr)?;
        listener.set_nonblocking(true)?;
        self.running.store(true, Ordering::SeqCst);

        let running = self.running.clone();
        let rm = self.rm.clone();
        let clients = self.clients.clone();
        info!("OpenRGB SDK server listening on {}", bind_addr);

        let handle = thread::Builder::new()
            .name("rustedcolor-sdk-server".into())
            .spawn(move || {
                while running.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((stream, addr)) => {
                            let rm_c = rm.clone();
                            let clients_c = clients.clone();
                            let running_c = running.clone();
                            let _ = thread::Builder::new()
                                .name(format!("sdk-client-{}", addr))
                                .spawn(move || {
                                    handle_client(stream, addr, rm_c, clients_c, running_c);
                                });
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(50));
                        }
                        Err(e) => {
                            warn!("SDK accept error: {e}");
                            thread::sleep(Duration::from_millis(100));
                        }
                    }
                }
                info!("OpenRGB SDK server stopped");
            })?;

        self.thread = Some(handle);
        Ok(())
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        self.clients.lock().clear();
    }
}

impl Drop for SdkServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn send_packet(stream: &mut TcpStream, dev_id: u32, pkt_id: PacketId, payload: &[u8]) -> Result<()> {
    let hdr = PacketHeader {
        dev_id,
        pkt_id: pkt_id as u32,
        pkt_size: payload.len() as u32,
    };
    hdr.write_to(stream)?;
    if !payload.is_empty() {
        stream.write_all(payload)?;
    }
    Ok(())
}

fn handle_client(
    mut stream: TcpStream,
    addr: SocketAddr,
    rm: Arc<ResourceManager>,
    clients: Arc<Mutex<Vec<ConnectedClient>>>,
    running: Arc<AtomicBool>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    info!("SDK client connected: {}", addr);

    clients.lock().push(ConnectedClient {
        addr,
        name: "Unknown".into(),
        protocol_version: 0,
    });

    let mut protocol_version: u32 = 0;

    while running.load(Ordering::SeqCst) {
        let hdr = match PacketHeader::read_from(&mut stream) {
            Ok(h) => h,
            Err(e) => {
                if let Some(io_err) = e.downcast_ref::<std::io::Error>()
                    && matches!(
                        io_err.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    )
                {
                    continue;
                }
                debug!("SDK client {} disconnected: {}", addr, e);
                break;
            }
        };

        let mut payload = vec![0u8; hdr.pkt_size as usize];
        if !payload.is_empty() && stream.read_exact(&mut payload).is_err() {
            break;
        }

        let Some(pkt_id) = PacketId::from_u32(hdr.pkt_id) else {
            debug!("Unhandled SDK packet id {}", hdr.pkt_id);
            continue;
        };

        let res = match pkt_id {
            PacketId::RequestControllerCount => {
                let mut out = Vec::with_capacity(4);
                out.write_u32::<LittleEndian>(rm.controller_count() as u32)
                    .unwrap();
                send_packet(&mut stream, 0, PacketId::RequestControllerCount, &out)
            }
            PacketId::RequestControllerData => {
                let req_ver = if payload.len() >= 4 {
                    Cursor::new(&payload).read_u32::<LittleEndian>().unwrap_or(0)
                } else {
                    protocol_version
                };
                let ver = req_ver.min(OPENRGB_SDK_PROTOCOL_VERSION);
                if let Some(ctrl) = rm.get_controller(hdr.dev_id as usize) {
                    let data = serialize_controller_data(ctrl.lock().state(), ver);
                    send_packet(&mut stream, hdr.dev_id, PacketId::RequestControllerData, &data)
                } else {
                    Ok(())
                }
            }
            PacketId::RequestProtocolVersion => {
                let client_ver = if payload.len() >= 4 {
                    Cursor::new(&payload).read_u32::<LittleEndian>().unwrap_or(0)
                } else {
                    0
                };
                protocol_version = client_ver.min(OPENRGB_SDK_PROTOCOL_VERSION);
                if let Some(c) = clients.lock().iter_mut().find(|c| c.addr == addr) {
                    c.protocol_version = protocol_version;
                }
                let mut out = Vec::with_capacity(4);
                out.write_u32::<LittleEndian>(OPENRGB_SDK_PROTOCOL_VERSION)
                    .unwrap();
                send_packet(&mut stream, 0, PacketId::RequestProtocolVersion, &out)
            }
            PacketId::SetClientName => {
                let mut bytes = payload;
                if bytes.last() == Some(&0) {
                    bytes.pop();
                }
                let name = String::from_utf8_lossy(&bytes).into_owned();
                if let Some(c) = clients.lock().iter_mut().find(|c| c.addr == addr) {
                    c.name = name;
                }
                Ok(())
            }
            PacketId::ProfileList => {
                let profiles = rm.profiles.read().list_profiles();
                let mut body = Vec::new();
                body.write_u16::<LittleEndian>(profiles.len() as u16).unwrap();
                for p in &profiles {
                    let b = p.as_bytes();
                    body.write_u16::<LittleEndian>((b.len() + 1) as u16).unwrap();
                    body.extend_from_slice(b);
                    body.push(0);
                }
                let mut out = Vec::with_capacity(body.len() + 4);
                out.write_u32::<LittleEndian>((body.len() + 4) as u32).unwrap();
                out.extend_from_slice(&body);
                send_packet(&mut stream, 0, PacketId::ProfileList, &out)
            }
            PacketId::LoadProfile => {
                let name = String::from_utf8_lossy(&payload)
                    .trim_end_matches('\0')
                    .to_string();
                let ctrls = rm.controllers();
                let _ = rm.profiles.write().load_profile(&name, &ctrls);
                Ok(())
            }
            PacketId::SaveProfile => {
                let name = String::from_utf8_lossy(&payload)
                    .trim_end_matches('\0')
                    .to_string();
                let ctrls = rm.controllers();
                let _ = rm.profiles.write().save_profile(&name, &ctrls);
                Ok(())
            }
            PacketId::DeleteProfile => {
                let name = String::from_utf8_lossy(&payload)
                    .trim_end_matches('\0')
                    .to_string();
                let _ = rm.profiles.write().delete_profile(&name);
                Ok(())
            }
            PacketId::ResizeZone => {
                if let Some(ctrl) = rm.get_controller(hdr.dev_id as usize) {
                    let mut cur = Cursor::new(payload.as_slice());
                    if let (Ok(zone_idx), Ok(new_size)) = (
                        cur.read_i32::<LittleEndian>(),
                        cur.read_i32::<LittleEndian>(),
                    ) {
                        if ctrl.lock().resize_zone(zone_idx as usize, new_size as u32).is_ok() {
                            let _ = rm.save_zone_sizes();
                        }
                    }
                }
                Ok(())
            }
            PacketId::UpdateLeds => {
                if let Some(ctrl) = rm.get_controller(hdr.dev_id as usize) {
                    let mut cur = Cursor::new(payload.as_slice());
                    let _data_size = cur.read_u32::<LittleEndian>();
                    if let Ok(count) = cur.read_u16::<LittleEndian>() {
                        let mut colors = Vec::with_capacity(count as usize);
                        for _ in 0..count {
                            if let Ok(c) = read_color(&mut cur) {
                                colors.push(c);
                            }
                        }
                        let mut guard = ctrl.lock();
                        let len = colors.len().min(guard.state().colors.len());
                        guard.state_mut().colors[..len].copy_from_slice(&colors[..len]);
                        let _ = guard.device_update_leds();
                    }
                }
                Ok(())
            }
            PacketId::UpdateZoneLeds => {
                if let Some(ctrl) = rm.get_controller(hdr.dev_id as usize) {
                    let mut cur = Cursor::new(payload.as_slice());
                    let _data_size = cur.read_u32::<LittleEndian>();
                    if let (Ok(zone_idx), Ok(count)) = (
                        cur.read_u32::<LittleEndian>(),
                        cur.read_u16::<LittleEndian>(),
                    ) {
                        let mut colors = Vec::with_capacity(count as usize);
                        for _ in 0..count {
                            if let Ok(c) = read_color(&mut cur) {
                                colors.push(c);
                            }
                        }
                        let mut guard = ctrl.lock();
                        if guard
                            .state_mut()
                            .set_zone_colors(zone_idx as usize, &colors)
                            .is_ok()
                        {
                            let _ = guard.device_update_zone_leds(zone_idx as usize);
                        }
                    }
                }
                Ok(())
            }
            PacketId::UpdateSingleLed => {
                if let Some(ctrl) = rm.get_controller(hdr.dev_id as usize) {
                    let mut cur = Cursor::new(payload.as_slice());
                    if let (Ok(led_idx), Ok(color)) =
                        (cur.read_i32::<LittleEndian>(), read_color(&mut cur))
                    {
                        let mut guard = ctrl.lock();
                        if guard.state_mut().set_led(led_idx as usize, color).is_ok() {
                            let _ = guard.device_update_single_led(led_idx as usize);
                        }
                    }
                }
                Ok(())
            }
            PacketId::SetCustomMode => {
                if let Some(ctrl) = rm.get_controller(hdr.dev_id as usize) {
                    let _ = ctrl.lock().set_custom_mode();
                }
                Ok(())
            }
            PacketId::UpdateMode | PacketId::SaveMode => {
                if let Some(ctrl) = rm.get_controller(hdr.dev_id as usize) {
                    let mut cur = Cursor::new(payload.as_slice());
                    let _data_size = cur.read_u32::<LittleEndian>();
                    if let (Ok(mode_idx), Ok(mode)) = (
                        cur.read_i32::<LittleEndian>(),
                        read_mode(&mut cur, protocol_version),
                    ) {
                        let mut guard = ctrl.lock();
                        let idx = mode_idx as usize;
                        if idx < guard.state().modes.len() {
                            guard.state_mut().active_mode = idx;
                            guard.state_mut().modes[idx] = mode;
                            let _ = guard.device_update_mode();
                            if pkt_id == PacketId::SaveMode {
                                let _ = guard.device_save_mode();
                            }
                        }
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        };

        if let Err(e) = res {
            debug!("SDK send error to {}: {}", addr, e);
            break;
        }
    }

    clients.lock().retain(|c| c.addr != addr);
    info!("SDK client disconnected: {}", addr);
}
