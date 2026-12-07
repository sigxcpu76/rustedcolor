use anyhow::{Context, Result, bail};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::Duration;

/// OS-abstracted UDP socket transport.
pub trait UdpTransport: Send {
    fn send(&self, data: &[u8]) -> Result<usize>;
    fn send_to(&self, addr: &str, data: &[u8]) -> Result<usize>;
    fn recv_timeout(&self, buf: &mut [u8], timeout_ms: u32) -> Result<(usize, String)>;
    fn set_broadcast(&self, enable: bool) -> Result<()>;
    fn join_multicast_v4(&self, multiaddr: &str, interface: &str) -> Result<()>;
}

/// Native `std::net::UdpSocket` implementation of `UdpTransport`.
pub struct NativeUdpTransport {
    socket: UdpSocket,
}

impl NativeUdpTransport {
    pub fn bind(addr: &str) -> Result<Self> {
        let socket = UdpSocket::bind(addr)
            .with_context(|| format!("failed to bind UDP socket at {addr}"))?;
        Ok(Self { socket })
    }

    pub fn connect(bind_addr: &str, remote_addr: &str) -> Result<Self> {
        let socket = UdpSocket::bind(bind_addr)
            .with_context(|| format!("failed to bind UDP socket at {bind_addr}"))?;
        socket
            .connect(remote_addr)
            .with_context(|| format!("failed to connect UDP socket to {remote_addr}"))?;
        Ok(Self { socket })
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        Ok(self.socket.local_addr()?)
    }
}

impl UdpTransport for NativeUdpTransport {
    fn send(&self, data: &[u8]) -> Result<usize> {
        Ok(self.socket.send(data)?)
    }

    fn send_to(&self, addr: &str, data: &[u8]) -> Result<usize> {
        Ok(self.socket.send_to(data, addr)?)
    }

    fn recv_timeout(&self, buf: &mut [u8], timeout_ms: u32) -> Result<(usize, String)> {
        let timeout = if timeout_ms == 0 {
            None
        } else {
            Some(Duration::from_millis(timeout_ms as u64))
        };
        self.socket.set_read_timeout(timeout)?;
        let (n, src) = self.socket.recv_from(buf)?;
        Ok((n, src.to_string()))
    }

    fn set_broadcast(&self, enable: bool) -> Result<()> {
        Ok(self.socket.set_broadcast(enable)?)
    }

    fn join_multicast_v4(&self, multiaddr: &str, interface: &str) -> Result<()> {
        let maddr: Ipv4Addr = multiaddr
            .parse()
            .with_context(|| format!("invalid IPv4 multicast address '{multiaddr}'"))?;
        let iface: Ipv4Addr = interface
            .parse()
            .with_context(|| format!("invalid IPv4 interface address '{interface}'"))?;
        Ok(self.socket.join_multicast_v4(&maddr, &iface)?)
    }
}

/// OS-abstracted TCP stream transport supporting reconnect-per-command.
pub trait TcpTransport: Send {
    fn connect(&mut self) -> Result<()>;
    fn write(&mut self, data: &[u8]) -> Result<usize>;
    fn read_timeout(&mut self, buf: &mut [u8], timeout_ms: u32) -> Result<usize>;
    fn close(&mut self) -> Result<()>;
}

/// Native `std::net::TcpStream` implementation of `TcpTransport`.
pub struct NativeTcpTransport {
    addr: String,
    stream: Option<TcpStream>,
    connect_timeout: Duration,
}

impl NativeTcpTransport {
    pub fn new(addr: impl Into<String>) -> Self {
        Self {
            addr: addr.into(),
            stream: None,
            connect_timeout: Duration::from_secs(3),
        }
    }

    pub fn with_connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    pub fn addr(&self) -> &str {
        &self.addr
    }
}

impl TcpTransport for NativeTcpTransport {
    fn connect(&mut self) -> Result<()> {
        self.stream = None;
        let addrs: Vec<SocketAddr> = self
            .addr
            .to_socket_addrs()
            .with_context(|| format!("failed to resolve TCP address '{}'", self.addr))?
            .collect();
        if addrs.is_empty() {
            bail!("no socket addresses resolved for '{}'", self.addr);
        }
        let mut last_err = None;
        for sock_addr in addrs {
            match TcpStream::connect_timeout(&sock_addr, self.connect_timeout) {
                Ok(stream) => {
                    let _ = stream.set_nodelay(true);
                    self.stream = Some(stream);
                    return Ok(());
                }
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap()).with_context(|| format!("failed to connect to '{}'", self.addr))
    }

    fn write(&mut self, data: &[u8]) -> Result<usize> {
        let Some(stream) = self.stream.as_mut() else {
            bail!("TCP transport '{}' is not connected", self.addr);
        };
        stream.set_write_timeout(Some(self.connect_timeout))?;
        Ok(stream.write(data)?)
    }

    fn read_timeout(&mut self, buf: &mut [u8], timeout_ms: u32) -> Result<usize> {
        let Some(stream) = self.stream.as_mut() else {
            bail!("TCP transport '{}' is not connected", self.addr);
        };
        let timeout = if timeout_ms == 0 {
            None
        } else {
            Some(Duration::from_millis(timeout_ms as u64))
        };
        stream.set_read_timeout(timeout)?;
        Ok(stream.read(buf)?)
    }

    fn close(&mut self) -> Result<()> {
        if let Some(stream) = self.stream.take() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
        Ok(())
    }
}

/// HTTP response returned by `HttpTransport`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// OS-abstracted HTTP/1.1 client trait.
pub trait HttpTransport: Send {
    fn request(
        &self,
        method: &str,
        host: &str,
        port: u16,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<HttpResponse>;
}

/// Pure `std::net::TcpStream` HTTP/1.1 client with `Content-Length`,
/// `Transfer-Encoding: chunked`, `Connection: close`, and a 3s timeout.
pub struct NativeHttpClient {
    timeout: Duration,
}

impl Default for NativeHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeHttpClient {
    pub fn new() -> Self {
        Self {
            timeout: Duration::from_secs(3),
        }
    }

    pub fn with_timeout(timeout: Duration) -> Self {
        Self { timeout }
    }
}

impl HttpTransport for NativeHttpClient {
    fn request(
        &self,
        method: &str,
        host: &str,
        port: u16,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<HttpResponse> {
        let addr_str = format!("{}:{}", host, port);
        let addrs: Vec<SocketAddr> = addr_str
            .to_socket_addrs()
            .with_context(|| format!("failed to resolve HTTP host '{addr_str}'"))?
            .collect();
        if addrs.is_empty() {
            bail!("no addresses resolved for '{addr_str}'");
        }
        let mut stream = None;
        let mut last_err = None;
        for sock_addr in addrs {
            match TcpStream::connect_timeout(&sock_addr, self.timeout) {
                Ok(s) => {
                    stream = Some(s);
                    break;
                }
                Err(e) => last_err = Some(e),
            }
        }
        let mut stream = match stream {
            Some(s) => s,
            None => return Err(last_err.unwrap()).with_context(|| format!("HTTP connect to '{addr_str}' failed")),
        };
        stream.set_read_timeout(Some(self.timeout))?;
        stream.set_write_timeout(Some(self.timeout))?;

        let norm_path = if path.starts_with('/') {
            path.to_string()
        } else {
            format!("/{path}")
        };

        let mut req = Vec::new();
        use std::io::Write as _;
        write!(req, "{} {} HTTP/1.1\r\n", method, norm_path)?;

        let has_header = |target: &str| {
            headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case(target))
        };
        if !has_header("Host") {
            if port == 80 {
                write!(req, "Host: {}\r\n", host)?;
            } else {
                write!(req, "Host: {}:{}\r\n", host, port)?;
            }
        }
        if !has_header("Connection") {
            write!(req, "Connection: close\r\n")?;
        }
        for (k, v) in headers {
            write!(req, "{}: {}\r\n", k, v)?;
        }
        if let Some(payload) = body {
            if !has_header("Content-Length") {
                write!(req, "Content-Length: {}\r\n", payload.len())?;
            }
            req.extend_from_slice(b"\r\n");
            req.extend_from_slice(payload);
        } else {
            req.extend_from_slice(b"\r\n");
        }

        stream.write_all(&req)?;
        stream.flush()?;

        // Read response header + initial body bytes
        let mut raw = Vec::new();
        let mut tmp = [0u8; 4096];
        let mut header_end = None;
        let mut delim_len = 4usize;

        while header_end.is_none() {
            let n = stream.read(&mut tmp)?;
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&tmp[..n]);
            if let Some(pos) = find_subslice(&raw, b"\r\n\r\n") {
                header_end = Some(pos);
                delim_len = 4;
            } else if let Some(pos) = find_subslice(&raw, b"\n\n") {
                header_end = Some(pos);
                delim_len = 2;
            }
            if raw.len() > 1024 * 1024 {
                bail!("HTTP response headers exceeded 1 MiB");
            }
        }

        let Some(hdr_end) = header_end else {
            bail!("malformed HTTP response (missing header terminator)");
        };

        let header_bytes = &raw[..hdr_end];
        let header_text = String::from_utf8_lossy(header_bytes);
        let mut lines = header_text.lines();
        let status_line = lines.next().context("empty HTTP status line")?;
        let status = parse_status_code(status_line)?;

        let mut resp_headers = Vec::new();
        for line in lines {
            let line = line.trim_end_matches('\r');
            if let Some((k, v)) = line.split_once(':') {
                resp_headers.push((k.trim().to_string(), v.trim().to_string()));
            }
        }

        let mut body_buf = raw[hdr_end + delim_len..].to_vec();
        let is_chunked = resp_headers.iter().any(|(k, v)| {
            k.eq_ignore_ascii_case("transfer-encoding")
                && v.to_ascii_lowercase().contains("chunked")
        });
        let content_length = resp_headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
            .and_then(|(_, v)| v.trim().parse::<usize>().ok());

        let final_body_bytes = if is_chunked {
            // Read until chunked stream terminates, fails validation, or hits EOF
            while matches!(decode_chunked_inner(&body_buf), Ok(None)) {
                match stream.read(&mut tmp) {
                    Ok(0) => break,
                    Ok(n) => body_buf.extend_from_slice(&tmp[..n]),
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) =>
                    {
                        break;
                    }
                    Err(e) => return Err(e.into()),
                }
            }
            decode_chunked(&body_buf)?
        } else if let Some(len) = content_length {
            while body_buf.len() < len {
                let n = stream.read(&mut tmp)?;
                if n == 0 {
                    break;
                }
                body_buf.extend_from_slice(&tmp[..n]);
            }
            body_buf.truncate(len);
            body_buf
        } else {
            loop {
                match stream.read(&mut tmp) {
                    Ok(0) => break,
                    Ok(n) => body_buf.extend_from_slice(&tmp[..n]),
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) =>
                    {
                        break;
                    }
                    Err(e) => return Err(e.into()),
                }
            }
            body_buf
        };

        Ok(HttpResponse {
            status,
            headers: resp_headers,
            body: String::from_utf8_lossy(&final_body_bytes).into_owned(),
        })
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn parse_status_code(status_line: &str) -> Result<u16> {
    let mut parts = status_line.split_whitespace();
    let _proto = parts.next().context("missing HTTP version")?;
    let code_str = parts.next().context("missing HTTP status code")?;
    let code = code_str
        .parse::<u16>()
        .with_context(|| format!("invalid HTTP status code '{code_str}'"))?;
    Ok(code)
}

fn decode_chunked(buf: &[u8]) -> Result<Vec<u8>> {
    match decode_chunked_inner(buf)? {
        Some(v) => Ok(v),
        None => bail!("incomplete chunked HTTP response body"),
    }
}

fn decode_chunked_inner(buf: &[u8]) -> Result<Option<Vec<u8>>> {
    let mut pos = 0usize;
    let mut out = Vec::new();
    loop {
        let Some(rel_crlf) = find_subslice(&buf[pos..], b"\r\n") else {
            return Ok(None);
        };
        let line = std::str::from_utf8(&buf[pos..pos + rel_crlf])
            .context("invalid UTF-8 in chunk size line")?;
        let hex_part = line.split(';').next().unwrap_or("").trim();
        let chunk_len = usize::from_str_radix(hex_part, 16)
            .with_context(|| format!("invalid chunk size '{hex_part}'"))?;
        pos += rel_crlf + 2;
        if chunk_len == 0 {
            // Expect trailing CRLF (or trailers ending in \r\n\r\n)
            if pos.checked_add(2).is_some_and(|e| e <= buf.len())
                && &buf[pos..pos + 2] == b"\r\n"
            {
                return Ok(Some(out));
            }
            if find_subslice(&buf[pos..], b"\r\n\r\n").is_some() {
                return Ok(Some(out));
            }
            return Ok(None);
        }
        let chunk_end = pos
            .checked_add(chunk_len)
            .and_then(|v| v.checked_add(2))
            .context("HTTP chunk size overflow")?;
        if chunk_end > buf.len() {
            return Ok(None);
        }
        out.extend_from_slice(&buf[pos..pos + chunk_len]);
        if &buf[pos + chunk_len..chunk_end] != b"\r\n" {
            bail!("missing CRLF after HTTP chunk data");
        }
        pos = chunk_end;
    }
}
