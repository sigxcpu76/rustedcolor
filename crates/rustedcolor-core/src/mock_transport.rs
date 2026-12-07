use anyhow::{Result, bail};
use parking_lot::Mutex;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::network::{HttpResponse, HttpTransport, TcpTransport, UdpTransport};
use crate::platform::{ScsiTransport, SuperIoTransport, SysfsTransport};
use crate::serial_linux::SerialTransport;
use crate::transport::{HidTransport, I2cTransport};
use crate::usb_linux::UsbTransport;

#[derive(Default)]
struct MockHidState {
    writes: Vec<Vec<u8>>,
    feature_reports_sent: Vec<Vec<u8>>,
    read_responses: VecDeque<Vec<u8>>,
    feature_responses: VecDeque<Vec<u8>>,
}

/// Thread-safe mock implementation of `HidTransport`.
#[derive(Clone, Default)]
pub struct MockHidTransport {
    inner: Arc<Mutex<MockHidState>>,
}

impl MockHidTransport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_read_response(&self, data: impl Into<Vec<u8>>) {
        self.inner.lock().read_responses.push_back(data.into());
    }

    pub fn push_feature_response(&self, data: impl Into<Vec<u8>>) {
        self.inner.lock().feature_responses.push_back(data.into());
    }

    pub fn writes(&self) -> Vec<Vec<u8>> {
        self.inner.lock().writes.clone()
    }

    pub fn feature_reports_sent(&self) -> Vec<Vec<u8>> {
        self.inner.lock().feature_reports_sent.clone()
    }

    pub fn clear(&self) {
        let mut st = self.inner.lock();
        st.writes.clear();
        st.feature_reports_sent.clear();
        st.read_responses.clear();
        st.feature_responses.clear();
    }
}

impl HidTransport for MockHidTransport {
    fn write(&self, data: &[u8]) -> Result<usize> {
        self.inner.lock().writes.push(data.to_vec());
        Ok(data.len())
    }

    fn read_timeout(&self, buf: &mut [u8], _timeout_ms: i32) -> Result<usize> {
        let Some(resp) = self.inner.lock().read_responses.pop_front() else {
            return Ok(0);
        };
        let n = buf.len().min(resp.len());
        buf[..n].copy_from_slice(&resp[..n]);
        Ok(n)
    }

    fn send_feature_report(&self, data: &[u8]) -> Result<()> {
        self.inner.lock().feature_reports_sent.push(data.to_vec());
        Ok(())
    }

    fn get_feature_report(&self, buf: &mut [u8]) -> Result<usize> {
        let Some(resp) = self.inner.lock().feature_responses.pop_front() else {
            bail!("MockHidTransport: no feature report queued");
        };
        let n = buf.len().min(resp.len());
        buf[..n].copy_from_slice(&resp[..n]);
        Ok(n)
    }
}

#[derive(Default)]
struct MockI2cState {
    present_addrs: Option<HashSet<u8>>,
    byte_only_regs: HashMap<u8, u8>,
    byte_regs: HashMap<(u8, u8), u8>,
    word_regs: HashMap<(u8, u8), u16>,
    block_regs: HashMap<(u8, u8), Vec<u8>>,
    raw_responses: VecDeque<Vec<u8>>,
    quick_writes: Vec<(u8, u8)>,
    byte_only_writes: Vec<(u8, u8)>,
    byte_writes: Vec<(u8, u8, u8)>,
    word_writes: Vec<(u8, u8, u16)>,
    block_writes: Vec<(u8, u8, Vec<u8>)>,
    smbus_block_writes: Vec<(u8, u8, Vec<u8>)>,
    raw_writes: Vec<(u8, Vec<u8>)>,
}

/// Thread-safe mock implementation of `I2cTransport`.
#[derive(Clone)]
pub struct MockI2cTransport {
    bus_name: String,
    dev_path: String,
    inner: Arc<Mutex<MockI2cState>>,
}

impl Default for MockI2cTransport {
    fn default() -> Self {
        Self::new("Mock I2C Bus", "/dev/i2c-0")
    }
}

impl MockI2cTransport {
    pub fn new(bus_name: impl Into<String>, dev_path: impl Into<String>) -> Self {
        Self {
            bus_name: bus_name.into(),
            dev_path: dev_path.into(),
            inner: Arc::new(Mutex::new(MockI2cState::default())),
        }
    }

    pub fn set_present_addrs(&self, addrs: &[u8]) {
        self.inner.lock().present_addrs = Some(addrs.iter().copied().collect());
    }

    pub fn set_byte_only(&self, addr: u8, val: u8) {
        self.inner.lock().byte_only_regs.insert(addr, val);
    }

    pub fn set_byte(&self, addr: u8, reg: u8, val: u8) {
        self.inner.lock().byte_regs.insert((addr, reg), val);
    }

    pub fn set_word(&self, addr: u8, reg: u8, val: u16) {
        self.inner.lock().word_regs.insert((addr, reg), val);
    }

    pub fn set_block(&self, addr: u8, reg: u8, data: impl Into<Vec<u8>>) {
        self.inner
            .lock()
            .block_regs
            .insert((addr, reg), data.into());
    }

    pub fn push_raw_response(&self, data: impl Into<Vec<u8>>) {
        self.inner.lock().raw_responses.push_back(data.into());
    }

    pub fn quick_writes(&self) -> Vec<(u8, u8)> {
        self.inner.lock().quick_writes.clone()
    }

    pub fn byte_only_writes(&self) -> Vec<(u8, u8)> {
        self.inner.lock().byte_only_writes.clone()
    }

    pub fn byte_writes(&self) -> Vec<(u8, u8, u8)> {
        self.inner.lock().byte_writes.clone()
    }

    pub fn word_writes(&self) -> Vec<(u8, u8, u16)> {
        self.inner.lock().word_writes.clone()
    }

    pub fn block_writes(&self) -> Vec<(u8, u8, Vec<u8>)> {
        self.inner.lock().block_writes.clone()
    }

    pub fn smbus_block_writes(&self) -> Vec<(u8, u8, Vec<u8>)> {
        self.inner.lock().smbus_block_writes.clone()
    }

    pub fn raw_writes(&self) -> Vec<(u8, Vec<u8>)> {
        self.inner.lock().raw_writes.clone()
    }

    fn check_present(st: &MockI2cState, addr: u8) -> Result<()> {
        if let Some(ref set) = st.present_addrs
            && !set.contains(&addr)
        {
            bail!("MockI2cTransport: NACK for address 0x{:02X}", addr);
        }
        Ok(())
    }
}

impl I2cTransport for MockI2cTransport {
    fn bus_name(&self) -> &str {
        &self.bus_name
    }

    fn dev_path(&self) -> &str {
        &self.dev_path
    }

    fn write_quick(&mut self, addr: u8, val: u8) -> Result<()> {
        let mut st = self.inner.lock();
        Self::check_present(&st, addr)?;
        st.quick_writes.push((addr, val));
        Ok(())
    }

    fn read_byte(&mut self, addr: u8) -> Result<u8> {
        let st = self.inner.lock();
        Self::check_present(&st, addr)?;
        let Some(&val) = st.byte_only_regs.get(&addr) else {
            bail!("MockI2cTransport: no byte_only value at 0x{:02X}", addr);
        };
        Ok(val)
    }

    fn write_byte(&mut self, addr: u8, val: u8) -> Result<()> {
        let mut st = self.inner.lock();
        Self::check_present(&st, addr)?;
        st.byte_only_regs.insert(addr, val);
        st.byte_only_writes.push((addr, val));
        Ok(())
    }

    fn read_byte_data(&mut self, addr: u8, reg: u8) -> Result<u8> {
        let st = self.inner.lock();
        Self::check_present(&st, addr)?;
        let Some(&val) = st.byte_regs.get(&(addr, reg)) else {
            bail!(
                "MockI2cTransport: missing byte reg (0x{:02X}, 0x{:02X})",
                addr,
                reg
            );
        };
        Ok(val)
    }

    fn write_byte_data(&mut self, addr: u8, reg: u8, val: u8) -> Result<()> {
        let mut st = self.inner.lock();
        Self::check_present(&st, addr)?;
        st.byte_regs.insert((addr, reg), val);
        st.byte_writes.push((addr, reg, val));
        Ok(())
    }

    fn read_word_data(&mut self, addr: u8, reg: u8) -> Result<u16> {
        let st = self.inner.lock();
        Self::check_present(&st, addr)?;
        let Some(&val) = st.word_regs.get(&(addr, reg)) else {
            bail!(
                "MockI2cTransport: missing word reg (0x{:02X}, 0x{:02X})",
                addr,
                reg
            );
        };
        Ok(val)
    }

    fn write_word_data(&mut self, addr: u8, reg: u8, val: u16) -> Result<()> {
        let mut st = self.inner.lock();
        Self::check_present(&st, addr)?;
        st.word_regs.insert((addr, reg), val);
        st.word_writes.push((addr, reg, val));
        Ok(())
    }

    fn read_block_data(&mut self, addr: u8, reg: u8) -> Result<Vec<u8>> {
        let st = self.inner.lock();
        Self::check_present(&st, addr)?;
        let Some(data) = st.block_regs.get(&(addr, reg)) else {
            bail!(
                "MockI2cTransport: missing block reg (0x{:02X}, 0x{:02X})",
                addr,
                reg
            );
        };
        Ok(data.clone())
    }

    fn write_block_data(&mut self, addr: u8, reg: u8, data: &[u8]) -> Result<()> {
        let mut st = self.inner.lock();
        Self::check_present(&st, addr)?;
        let clamped = data[..data.len().min(32)].to_vec();
        st.block_regs.insert((addr, reg), clamped.clone());
        st.block_writes.push((addr, reg, clamped));
        Ok(())
    }

    fn write_smbus_block_data(&mut self, addr: u8, reg: u8, data: &[u8]) -> Result<()> {
        let mut st = self.inner.lock();
        Self::check_present(&st, addr)?;
        let clamped = data[..data.len().min(32)].to_vec();
        st.block_regs.insert((addr, reg), clamped.clone());
        st.smbus_block_writes.push((addr, reg, clamped));
        Ok(())
    }

    fn read_i2c_block_data(&mut self, addr: u8, reg: u8, len: u8) -> Result<Vec<u8>> {
        let st = self.inner.lock();
        Self::check_present(&st, addr)?;
        let Some(data) = st.block_regs.get(&(addr, reg)) else {
            bail!(
                "MockI2cTransport: missing i2c block reg (0x{:02X}, 0x{:02X})",
                addr,
                reg
            );
        };
        let n = (len as usize).min(32).min(data.len());
        Ok(data[..n].to_vec())
    }

    fn i2c_write_raw(&mut self, addr: u8, data: &[u8]) -> Result<()> {
        let mut st = self.inner.lock();
        Self::check_present(&st, addr)?;
        st.raw_writes.push((addr, data.to_vec()));
        Ok(())
    }

    fn i2c_read_raw(&mut self, addr: u8, buf: &mut [u8]) -> Result<usize> {
        let mut st = self.inner.lock();
        Self::check_present(&st, addr)?;
        let Some(resp) = st.raw_responses.pop_front() else {
            bail!(
                "MockI2cTransport: no raw response queued for 0x{:02X}",
                addr
            );
        };
        let n = buf.len().min(resp.len());
        buf[..n].copy_from_slice(&resp[..n]);
        Ok(n)
    }
}

#[derive(Default)]
struct MockUsbState {
    control_writes: Vec<(u8, u8, u16, u16, Vec<u8>)>,
    bulk_writes: Vec<(u8, Vec<u8>)>,
    interrupt_writes: Vec<(u8, Vec<u8>)>,
    claimed_interfaces: Vec<u8>,
    released_interfaces: Vec<u8>,
    auto_detach: Option<bool>,
    reset_count: usize,
    control_responses: VecDeque<Vec<u8>>,
    bulk_responses: VecDeque<Vec<u8>>,
    interrupt_responses: VecDeque<Vec<u8>>,
}

/// Thread-safe mock implementation of `UsbTransport`.
#[derive(Clone, Default)]
pub struct MockUsbTransport {
    inner: Arc<Mutex<MockUsbState>>,
}

impl MockUsbTransport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_control_response(&self, data: impl Into<Vec<u8>>) {
        self.inner.lock().control_responses.push_back(data.into());
    }

    pub fn push_bulk_response(&self, data: impl Into<Vec<u8>>) {
        self.inner.lock().bulk_responses.push_back(data.into());
    }

    pub fn push_interrupt_response(&self, data: impl Into<Vec<u8>>) {
        self.inner.lock().interrupt_responses.push_back(data.into());
    }

    pub fn control_writes(&self) -> Vec<(u8, u8, u16, u16, Vec<u8>)> {
        self.inner.lock().control_writes.clone()
    }

    pub fn bulk_writes(&self) -> Vec<(u8, Vec<u8>)> {
        self.inner.lock().bulk_writes.clone()
    }

    pub fn interrupt_writes(&self) -> Vec<(u8, Vec<u8>)> {
        self.inner.lock().interrupt_writes.clone()
    }

    pub fn claimed_interfaces(&self) -> Vec<u8> {
        self.inner.lock().claimed_interfaces.clone()
    }

    pub fn released_interfaces(&self) -> Vec<u8> {
        self.inner.lock().released_interfaces.clone()
    }

    pub fn auto_detach(&self) -> Option<bool> {
        self.inner.lock().auto_detach
    }

    pub fn reset_count(&self) -> usize {
        self.inner.lock().reset_count
    }
}

impl UsbTransport for MockUsbTransport {
    fn control_write(
        &self,
        request_type: u8,
        request: u8,
        value: u16,
        index: u16,
        data: &[u8],
        _timeout_ms: u64,
    ) -> Result<usize> {
        self.inner
            .lock()
            .control_writes
            .push((request_type, request, value, index, data.to_vec()));
        Ok(data.len())
    }

    fn control_read(
        &self,
        _request_type: u8,
        _request: u8,
        _value: u16,
        _index: u16,
        buf: &mut [u8],
        _timeout_ms: u64,
    ) -> Result<usize> {
        let Some(resp) = self.inner.lock().control_responses.pop_front() else {
            return Ok(0);
        };
        let n = buf.len().min(resp.len());
        buf[..n].copy_from_slice(&resp[..n]);
        Ok(n)
    }

    fn bulk_write(&self, endpoint: u8, data: &[u8], _timeout_ms: u64) -> Result<usize> {
        self.inner.lock().bulk_writes.push((endpoint, data.to_vec()));
        Ok(data.len())
    }

    fn bulk_read(&self, _endpoint: u8, buf: &mut [u8], _timeout_ms: u64) -> Result<usize> {
        let Some(resp) = self.inner.lock().bulk_responses.pop_front() else {
            return Ok(0);
        };
        let n = buf.len().min(resp.len());
        buf[..n].copy_from_slice(&resp[..n]);
        Ok(n)
    }

    fn interrupt_write(&self, endpoint: u8, data: &[u8], _timeout_ms: u64) -> Result<usize> {
        self.inner
            .lock()
            .interrupt_writes
            .push((endpoint, data.to_vec()));
        Ok(data.len())
    }

    fn interrupt_read(&self, _endpoint: u8, buf: &mut [u8], _timeout_ms: u64) -> Result<usize> {
        let Some(resp) = self.inner.lock().interrupt_responses.pop_front() else {
            return Ok(0);
        };
        let n = buf.len().min(resp.len());
        buf[..n].copy_from_slice(&resp[..n]);
        Ok(n)
    }

    fn claim_interface(&mut self, iface: u8) -> Result<()> {
        self.inner.lock().claimed_interfaces.push(iface);
        Ok(())
    }

    fn release_interface(&mut self, iface: u8) -> Result<()> {
        self.inner.lock().released_interfaces.push(iface);
        Ok(())
    }

    fn set_auto_detach_kernel_driver(&mut self, enable: bool) -> Result<()> {
        self.inner.lock().auto_detach = Some(enable);
        Ok(())
    }

    fn reset_device(&mut self) -> Result<()> {
        self.inner.lock().reset_count += 1;
        Ok(())
    }
}

#[derive(Default)]
struct MockSerialState {
    writes: Vec<Vec<u8>>,
    breaks: Vec<u32>,
    dtr: Vec<bool>,
    rts: Vec<bool>,
    flush_count: usize,
    read_chunks: VecDeque<Vec<u8>>,
}

/// Thread-safe mock implementation of `SerialTransport`.
#[derive(Clone)]
pub struct MockSerialTransport {
    port_name: String,
    inner: Arc<Mutex<MockSerialState>>,
}

impl Default for MockSerialTransport {
    fn default() -> Self {
        Self::new("/dev/ttyUSB0")
    }
}

impl MockSerialTransport {
    pub fn new(port_name: impl Into<String>) -> Self {
        Self {
            port_name: port_name.into(),
            inner: Arc::new(Mutex::new(MockSerialState::default())),
        }
    }

    pub fn push_read_chunk(&self, data: impl Into<Vec<u8>>) {
        self.inner.lock().read_chunks.push_back(data.into());
    }

    pub fn writes(&self) -> Vec<Vec<u8>> {
        self.inner.lock().writes.clone()
    }

    pub fn breaks(&self) -> Vec<u32> {
        self.inner.lock().breaks.clone()
    }

    pub fn dtr_history(&self) -> Vec<bool> {
        self.inner.lock().dtr.clone()
    }

    pub fn rts_history(&self) -> Vec<bool> {
        self.inner.lock().rts.clone()
    }

    pub fn flush_count(&self) -> usize {
        self.inner.lock().flush_count
    }
}

impl SerialTransport for MockSerialTransport {
    fn port_name(&self) -> &str {
        &self.port_name
    }

    fn write(&mut self, data: &[u8]) -> Result<usize> {
        self.inner.lock().writes.push(data.to_vec());
        Ok(data.len())
    }

    fn read(&mut self, buf: &mut [u8], _timeout_ms: u32) -> Result<usize> {
        let Some(chunk) = self.inner.lock().read_chunks.pop_front() else {
            return Ok(0);
        };
        let n = buf.len().min(chunk.len());
        buf[..n].copy_from_slice(&chunk[..n]);
        Ok(n)
    }

    fn flush_rx(&mut self) -> Result<()> {
        self.inner.lock().flush_count += 1;
        Ok(())
    }

    fn set_dtr(&mut self, level: bool) -> Result<()> {
        self.inner.lock().dtr.push(level);
        Ok(())
    }

    fn set_rts(&mut self, level: bool) -> Result<()> {
        self.inner.lock().rts.push(level);
        Ok(())
    }

    fn send_break(&mut self, duration_ms: u32) -> Result<()> {
        self.inner.lock().breaks.push(duration_ms);
        Ok(())
    }
}

#[derive(Default)]
struct MockUdpState {
    connected: bool,
    sent_payloads: Vec<(Option<String>, Vec<u8>)>,
    recv_queue: VecDeque<(Vec<u8>, String)>,
    broadcast: bool,
    multicast_joins: Vec<(String, String)>,
}

/// Thread-safe mock implementation of `UdpTransport`.
#[derive(Clone, Default)]
pub struct MockUdpTransport {
    inner: Arc<Mutex<MockUdpState>>,
}

impl MockUdpTransport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn new_connected() -> Self {
        let udp = Self::default();
        udp.set_connected(true);
        udp
    }

    pub fn set_connected(&self, connected: bool) {
        self.inner.lock().connected = connected;
    }

    pub fn push_recv(&self, data: impl Into<Vec<u8>>, src: impl Into<String>) {
        self.inner.lock().recv_queue.push_back((data.into(), src.into()));
    }

    pub fn sent_payloads(&self) -> Vec<(Option<String>, Vec<u8>)> {
        self.inner.lock().sent_payloads.clone()
    }

    pub fn is_broadcast(&self) -> bool {
        self.inner.lock().broadcast
    }

    pub fn multicast_joins(&self) -> Vec<(String, String)> {
        self.inner.lock().multicast_joins.clone()
    }
}

impl UdpTransport for MockUdpTransport {
    fn send(&self, data: &[u8]) -> Result<usize> {
        self.inner
            .lock()
            .sent_payloads
            .push((None, data.to_vec()));
        Ok(data.len())
    }

    fn send_to(&self, addr: &str, data: &[u8]) -> Result<usize> {
        let mut st = self.inner.lock();
        if st.connected {
            bail!("EISCONN: send_to called on connected UDP socket");
        }
        st.sent_payloads
            .push((Some(addr.to_string()), data.to_vec()));
        Ok(data.len())
    }

    fn recv_timeout(&self, buf: &mut [u8], _timeout_ms: u32) -> Result<(usize, String)> {
        let Some((data, src)) = self.inner.lock().recv_queue.pop_front() else {
            bail!("MockUdpTransport: recv_timeout (no datagram queued)");
        };
        let n = buf.len().min(data.len());
        buf[..n].copy_from_slice(&data[..n]);
        Ok((n, src))
    }

    fn set_broadcast(&self, enable: bool) -> Result<()> {
        self.inner.lock().broadcast = enable;
        Ok(())
    }

    fn join_multicast_v4(&self, multiaddr: &str, interface: &str) -> Result<()> {
        self.inner
            .lock()
            .multicast_joins
            .push((multiaddr.to_string(), interface.to_string()));
        Ok(())
    }
}

#[derive(Default)]
struct MockTcpState {
    connected: bool,
    connect_count: usize,
    close_count: usize,
    writes: Vec<Vec<u8>>,
    read_chunks: VecDeque<Vec<u8>>,
}

/// Thread-safe mock implementation of `TcpTransport`.
#[derive(Clone, Default)]
pub struct MockTcpTransport {
    inner: Arc<Mutex<MockTcpState>>,
}

impl MockTcpTransport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_read_chunk(&self, data: impl Into<Vec<u8>>) {
        self.inner.lock().read_chunks.push_back(data.into());
    }

    pub fn writes(&self) -> Vec<Vec<u8>> {
        self.inner.lock().writes.clone()
    }

    pub fn is_connected(&self) -> bool {
        self.inner.lock().connected
    }

    pub fn connect_count(&self) -> usize {
        self.inner.lock().connect_count
    }

    pub fn close_count(&self) -> usize {
        self.inner.lock().close_count
    }
}

impl TcpTransport for MockTcpTransport {
    fn connect(&mut self) -> Result<()> {
        let mut st = self.inner.lock();
        st.connected = true;
        st.connect_count += 1;
        Ok(())
    }

    fn write(&mut self, data: &[u8]) -> Result<usize> {
        let mut st = self.inner.lock();
        if !st.connected {
            bail!("MockTcpTransport: not connected");
        }
        st.writes.push(data.to_vec());
        Ok(data.len())
    }

    fn read_timeout(&mut self, buf: &mut [u8], _timeout_ms: u32) -> Result<usize> {
        let mut st = self.inner.lock();
        if !st.connected {
            bail!("MockTcpTransport: not connected");
        }
        let Some(chunk) = st.read_chunks.pop_front() else {
            return Ok(0);
        };
        let n = buf.len().min(chunk.len());
        buf[..n].copy_from_slice(&chunk[..n]);
        Ok(n)
    }

    fn close(&mut self) -> Result<()> {
        let mut st = self.inner.lock();
        st.connected = false;
        st.close_count += 1;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedHttpRequest {
    pub method: String,
    pub host: String,
    pub port: u16,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

#[derive(Default)]
struct MockHttpState {
    requests: Vec<RecordedHttpRequest>,
    responses: VecDeque<HttpResponse>,
}

/// Thread-safe mock implementation of `HttpTransport`.
#[derive(Clone, Default)]
pub struct MockHttpTransport {
    inner: Arc<Mutex<MockHttpState>>,
}

impl MockHttpTransport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_response(&self, resp: HttpResponse) {
        self.inner.lock().responses.push_back(resp);
    }

    pub fn requests(&self) -> Vec<RecordedHttpRequest> {
        self.inner.lock().requests.clone()
    }
}

impl HttpTransport for MockHttpTransport {
    fn request(
        &self,
        method: &str,
        host: &str,
        port: u16,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<HttpResponse> {
        let mut st = self.inner.lock();
        st.requests.push(RecordedHttpRequest {
            method: method.to_string(),
            host: host.to_string(),
            port,
            path: path.to_string(),
            headers: headers
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            body: body.map(|b| b.to_vec()),
        });
        if let Some(resp) = st.responses.pop_front() {
            Ok(resp)
        } else {
            Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: String::new(),
            })
        }
    }
}

#[derive(Default)]
struct MockSuperIoState {
    ports: HashMap<u16, u8>,
    reads: Vec<u16>,
    writes: Vec<(u16, u8)>,
}

/// Thread-safe mock implementation of `SuperIoTransport`.
#[derive(Clone, Default)]
pub struct MockSuperIoTransport {
    inner: Arc<Mutex<MockSuperIoState>>,
}

impl MockSuperIoTransport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_port(&self, port: u16, val: u8) {
        self.inner.lock().ports.insert(port, val);
    }

    pub fn reads(&self) -> Vec<u16> {
        self.inner.lock().reads.clone()
    }

    pub fn writes(&self) -> Vec<(u16, u8)> {
        self.inner.lock().writes.clone()
    }
}

impl SuperIoTransport for MockSuperIoTransport {
    fn inb(&mut self, port: u16) -> Result<u8> {
        let mut st = self.inner.lock();
        st.reads.push(port);
        Ok(*st.ports.get(&port).unwrap_or(&0))
    }

    fn outb(&mut self, port: u16, val: u8) -> Result<()> {
        let mut st = self.inner.lock();
        st.ports.insert(port, val);
        st.writes.push((port, val));
        Ok(())
    }
}

struct MockScsiState {
    vendor: String,
    product: String,
    cdbs: Vec<(Vec<u8>, Option<Vec<u8>>)>,
    responses: VecDeque<Vec<u8>>,
}

/// Thread-safe mock implementation of `ScsiTransport`.
#[derive(Clone)]
pub struct MockScsiTransport {
    path: String,
    inner: Arc<Mutex<MockScsiState>>,
}

impl Default for MockScsiTransport {
    fn default() -> Self {
        Self::new("/dev/sg0", "Seagate", "FireCuda HDD")
    }
}

impl MockScsiTransport {
    pub fn new(
        path: impl Into<String>,
        vendor: impl Into<String>,
        product: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into(),
            inner: Arc::new(Mutex::new(MockScsiState {
                vendor: vendor.into(),
                product: product.into(),
                cdbs: Vec::new(),
                responses: VecDeque::new(),
            })),
        }
    }

    pub fn push_response(&self, data: impl Into<Vec<u8>>) {
        self.inner.lock().responses.push_back(data.into());
    }

    pub fn cdbs(&self) -> Vec<(Vec<u8>, Option<Vec<u8>>)> {
        self.inner.lock().cdbs.clone()
    }
}

impl ScsiTransport for MockScsiTransport {
    fn device_path(&self) -> &str {
        &self.path
    }

    fn inquiry(&self) -> Result<(String, String)> {
        let st = self.inner.lock();
        Ok((st.vendor.clone(), st.product.clone()))
    }

    fn send_cdb(
        &mut self,
        cdb: &[u8],
        data_out: Option<&[u8]>,
        data_in: Option<&mut [u8]>,
    ) -> Result<usize> {
        let mut st = self.inner.lock();
        st.cdbs.push((cdb.to_vec(), data_out.map(|d| d.to_vec())));
        if let Some(in_buf) = data_in {
            if let Some(resp) = st.responses.pop_front() {
                let n = in_buf.len().min(resp.len());
                in_buf[..n].copy_from_slice(&resp[..n]);
                return Ok(n);
            }
            return Ok(0);
        }
        Ok(data_out.map_or(0, |d| d.len()))
    }
}

#[derive(Default)]
struct MockSysfsState {
    files: HashMap<PathBuf, String>,
    dirs: HashSet<PathBuf>,
    writes: Vec<(PathBuf, String)>,
}

/// Thread-safe mock implementation of `SysfsTransport`.
#[derive(Clone, Default)]
pub struct MockSysfsTransport {
    inner: Arc<Mutex<MockSysfsState>>,
}

impl MockSysfsTransport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_file(&self, path: impl Into<PathBuf>, content: impl Into<String>) {
        let p = path.into();
        let mut st = self.inner.lock();
        let mut cur = p.parent();
        while let Some(dir) = cur {
            if dir.as_os_str().is_empty() {
                break;
            }
            st.dirs.insert(dir.to_path_buf());
            cur = dir.parent();
        }
        st.files.insert(p, content.into());
    }

    pub fn add_dir(&self, path: impl Into<PathBuf>) {
        self.inner.lock().dirs.insert(path.into());
    }

    pub fn writes(&self) -> Vec<(PathBuf, String)> {
        self.inner.lock().writes.clone()
    }
}

impl SysfsTransport for MockSysfsTransport {
    fn read_to_string(&self, path: &Path) -> Result<String> {
        let st = self.inner.lock();
        let Some(content) = st.files.get(path) else {
            bail!("MockSysfsTransport: file not found '{}'", path.display());
        };
        Ok(content.clone())
    }

    fn write_str(&self, path: &Path, val: &str) -> Result<()> {
        let mut st = self.inner.lock();
        st.files.insert(path.to_path_buf(), val.to_string());
        st.writes.push((path.to_path_buf(), val.to_string()));
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        let st = self.inner.lock();
        st.files.contains_key(path) || st.dirs.contains(path)
    }

    fn list_dir(&self, path: &Path) -> Result<Vec<PathBuf>> {
        let st = self.inner.lock();
        if !st.dirs.contains(path)
            && !st
                .files
                .keys()
                .any(|f| f.parent().is_some_and(|p| p.starts_with(path)))
        {
            bail!(
                "MockSysfsTransport: directory not found '{}'",
                path.display()
            );
        }
        let mut children = BTreeSet::new();
        for f in st.files.keys() {
            if let Ok(rel) = f.strip_prefix(path)
                && let Some(first) = rel.components().next()
            {
                children.insert(path.join(first.as_os_str()));
            }
        }
        for d in &st.dirs {
            if let Ok(rel) = d.strip_prefix(path)
                && let Some(first) = rel.components().next()
            {
                children.insert(path.join(first.as_os_str()));
            }
        }
        Ok(children.into_iter().collect())
    }
}
