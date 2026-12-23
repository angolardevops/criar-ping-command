//! Rust Ping implementation using socket2
//!
//! Sends ICMP echo requests over an unprivileged ICMP datagram socket
//! (`SOCK_DGRAM` + `IPPROTO_ICMP`): no root needed on macOS, and on Linux
//! when the user's group is inside `net.ipv4.ping_group_range`.

use socket2::{Domain, Protocol, Socket, Type};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

/// Bytes of data after the ICMP header (the same as the system `ping`).
const PAYLOAD_SIZE: usize = 56;

/// ICMP header size.
const ICMP_HEADER: usize = 8;

/// ICMP types.
const ECHO_REQUEST: u8 = 8;
const ECHO_REPLY: u8 = 0;

/// Default timeout per ping.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// Time between two pings.
const INTERVAL: Duration = Duration::from_secs(1);

/// One answer to an echo request.
#[derive(Debug, Clone, Copy)]
pub struct Reply {
    /// bytes of ICMP (header + data) that came back
    pub bytes: usize,
    /// the TTL of the answer, when the system gives the IP header
    pub ttl: Option<u8>,
    /// round-trip time
    pub rtt: Duration,
}

/// What a run of pings measured.
#[derive(Debug, Clone, Default)]
pub struct Stats {
    /// requests sent
    pub transmitted: u32,
    /// requests that got an answer
    pub received: u32,
    /// round-trip time of each answer, in order
    pub rtts: Vec<Duration>,
}

impl Stats {
    /// Percentage of requests that got no answer (0.0 when nothing was sent).
    ///
    /// ```
    /// let stats = ping::Stats { transmitted: 4, received: 3, rtts: vec![] };
    /// assert_eq!(stats.loss_percent(), 25.0);
    /// ```
    pub fn loss_percent(&self) -> f64 {
        if self.transmitted == 0 {
            return 0.0;
        }
        (self.transmitted - self.received) as f64 / self.transmitted as f64 * 100.0
    }

    /// (min, avg, max) round-trip time in milliseconds, when something came back.
    pub fn min_avg_max_ms(&self) -> Option<(f64, f64, f64)> {
        if self.rtts.is_empty() {
            return None;
        }
        let ms: Vec<f64> = self.rtts.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
        let min = ms.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = ms.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let avg = ms.iter().sum::<f64>() / ms.len() as f64;
        Some((min, avg, max))
    }
}

/// The Internet checksum (RFC 1071): ones' complement of the ones' complement sum of 16-bit words.
pub fn checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    for chunk in data.chunks(2) {
        let word = if chunk.len() == 2 {
            u16::from_be_bytes([chunk[0], chunk[1]])
        } else {
            u16::from_be_bytes([chunk[0], 0])
        };
        sum += word as u32;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// An ICMP echo request with this identifier and sequence number.
pub fn echo_request(id: u16, seq: u16) -> Vec<u8> {
    let mut packet = vec![0u8; ICMP_HEADER + PAYLOAD_SIZE];
    packet[0] = ECHO_REQUEST;
    packet[1] = 0; // code
    packet[4..6].copy_from_slice(&id.to_be_bytes());
    packet[6..8].copy_from_slice(&seq.to_be_bytes());
    for (i, b) in packet[ICMP_HEADER..].iter_mut().enumerate() {
        *b = i as u8;
    }
    let sum = checksum(&packet);
    packet[2..4].copy_from_slice(&sum.to_be_bytes());
    packet
}

/// Reads an answer: the ICMP part (macOS puts the IP header in front, Linux does not) and the TTL when
/// the IP header is there. `None` when it is not the echo reply to `seq`.
pub fn parse_reply(buf: &[u8], seq: u16) -> Option<(usize, Option<u8>)> {
    let (icmp, ttl) = if !buf.is_empty() && buf[0] >> 4 == 4 {
        let ihl = ((buf[0] & 0x0f) as usize) * 4;
        if buf.len() < ihl + ICMP_HEADER {
            return None;
        }
        (&buf[ihl..], Some(buf[8]))
    } else {
        (buf, None)
    };
    if icmp.len() < ICMP_HEADER || icmp[0] != ECHO_REPLY {
        return None;
    }
    // the kernel may rewrite the identifier (Linux does), so only the sequence is matched
    if u16::from_be_bytes([icmp[6], icmp[7]]) != seq {
        return None;
    }
    Some((icmp.len(), ttl))
}

/// The first IPv4 address of `host` (an IP or a name).
///
/// # Errors
/// When the name does not resolve, or has no IPv4 address.
///
/// ```
/// assert_eq!(ping::resolve("127.0.0.1").unwrap().to_string(), "127.0.0.1");
/// ```
pub fn resolve(host: &str) -> Result<Ipv4Addr, io::Error> {
    if let Ok(IpAddr::V4(ip)) = host.parse::<IpAddr>() {
        return Ok(ip);
    }
    (host, 0)
        .to_socket_addrs()?
        .find_map(|a| match a {
            SocketAddr::V4(v4) => Some(*v4.ip()),
            SocketAddr::V6(_) => None,
        })
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("cannot resolve {host}")))
}

/// Ping utility for testing network connectivity.
pub struct Pinger {
    socket: UdpSocket,
    id: u16,
}

impl Pinger {
    /// Opens an unprivileged ICMP socket.
    ///
    /// # Errors
    /// When the system refuses the socket; on Linux, see `net.ipv4.ping_group_range`.
    pub fn new() -> Result<Self, io::Error> {
        let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::ICMPV4)).map_err(|e| {
            io::Error::new(
                e.kind(),
                format!("cannot open an ICMP socket ({e}); on Linux check net.ipv4.ping_group_range"),
            )
        })?;
        Ok(Pinger {
            socket: socket.into(),
            id: (std::process::id() & 0xffff) as u16,
        })
    }

    /// Sends one echo request to `addr` and waits up to `timeout` for its reply.
    ///
    /// # Returns
    /// * `Ok(Reply)` - the answer and its round-trip time
    /// * `Err(io::Error)` - `TimedOut` when nothing came back in time, or the socket error
    pub fn send_ping(
        &self,
        addr: Ipv4Addr,
        seq: u16,
        timeout: Duration,
    ) -> Result<Reply, io::Error> {
        let packet = echo_request(self.id, seq);
        let target = SocketAddr::new(IpAddr::V4(addr), 0);

        let sent = Instant::now();
        self.socket.send_to(&packet, target)?;

        let mut buf = [0u8; 1500];
        loop {
            let left = timeout.saturating_sub(sent.elapsed());
            if left.is_zero() {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "request timeout"));
            }
            self.socket.set_read_timeout(Some(left))?;
            let (n, from) = match self.socket.recv_from(&mut buf) {
                Ok(r) => r,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "request timeout"));
                }
                Err(e) => return Err(e),
            };
            // other answers (an earlier ping, another host) are skipped, not counted
            if from.ip() != IpAddr::V4(addr) {
                continue;
            }
            if let Some((bytes, ttl)) = parse_reply(&buf[..n], seq) {
                return Ok(Reply {
                    bytes,
                    ttl,
                    rtt: sent.elapsed(),
                });
            }
        }
    }
}

/// Pings `host` and prints each answer and the summary to stdout, like the system `ping`.
///
/// Waits one second between requests. A request with no answer in time is printed and counted as lost;
/// it is not an error.
///
/// # Arguments
/// * `host` - Target host address (IPv4 or hostname)
/// * `count` - Number of ping packets to send, at least 1
/// * `timeout` - Timeout per ping
///
/// # Errors
/// When `count` is zero, `host` does not resolve, or the socket fails.
///
/// # Examples
/// ```
/// let stats = ping::ping("127.0.0.1", 1, ping::DEFAULT_TIMEOUT)?;
/// assert_eq!(stats.received, 1);
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn ping(host: &str, count: u32, timeout: Duration) -> Result<Stats, io::Error> {
    if count == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "count must be greater than zero",
        ));
    }

    let addr = resolve(host)?;
    let pinger = Pinger::new()?;
    let mut stats = Stats::default();

    println!("PING {} ({}): {} data bytes", host, addr, PAYLOAD_SIZE);
    for i in 0..count {
        let seq = (i & 0xffff) as u16;
        stats.transmitted += 1;
        match pinger.send_ping(addr, seq, timeout) {
            Ok(r) => {
                stats.received += 1;
                stats.rtts.push(r.rtt);
                let ttl = r.ttl.map(|t| format!(" ttl={t}")).unwrap_or_default();
                println!(
                    "{} bytes from {}: icmp_seq={}{} time={:.3} ms",
                    r.bytes,
                    addr,
                    seq,
                    ttl,
                    r.rtt.as_secs_f64() * 1000.0
                );
            }
            Err(e) if e.kind() == io::ErrorKind::TimedOut => {
                println!("Request timeout for icmp_seq {}", seq);
            }
            Err(e) => return Err(e),
        }
        if i + 1 < count {
            thread::sleep(INTERVAL);
        }
    }

    println!();
    println!("--- {} ping statistics ---", host);
    println!(
        "{} packets transmitted, {} packets received, {:.1}% packet loss",
        stats.transmitted,
        stats.received,
        stats.loss_percent()
    );
    if let Some((min, avg, max)) = stats.min_avg_max_ms() {
        println!(
            "round-trip min/avg/max = {:.3}/{:.3}/{:.3} ms",
            min, avg, max
        );
    }

    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ping_localhost() {
        let stats = ping("127.0.0.1", 1, DEFAULT_TIMEOUT).expect("ping to localhost");
        assert_eq!(stats.transmitted, 1);
        assert_eq!(stats.received, 1);
        assert_eq!(stats.loss_percent(), 0.0);
        println!("Ping to localhost successful");
    }

    #[test]
    fn test_ping_invalid_address() {
        let result = ping("invalid-hostname-that-does-not-exist", 1, DEFAULT_TIMEOUT);
        assert!(result.is_err());
    }

    #[test]
    fn test_checksum_of_a_request_is_valid() {
        // a packet with its own checksum in place sums to zero
        assert_eq!(checksum(&echo_request(0x1234, 7)), 0);
    }

    #[test]
    fn test_parse_reply_with_and_without_ip_header() {
        let mut icmp = echo_request(1, 3);
        icmp[0] = ECHO_REPLY;
        assert_eq!(parse_reply(&icmp, 3), Some((64, None)));
        assert_eq!(parse_reply(&icmp, 4), None); // another sequence
        let mut ip = vec![
            0x45, 0, 0, 0, 0, 0, 0, 0, 57, 1, 0, 0, 127, 0, 0, 1, 127, 0, 0, 1,
        ];
        ip.extend_from_slice(&icmp);
        assert_eq!(parse_reply(&ip, 3), Some((64, Some(57))));
    }

    #[test]
    fn test_stats() {
        let s = Stats {
            transmitted: 4,
            received: 3,
            rtts: vec![
                Duration::from_millis(1),
                Duration::from_millis(2),
                Duration::from_millis(3),
            ],
        };
        assert_eq!(s.loss_percent(), 25.0);
        let (min, avg, max) = s.min_avg_max_ms().unwrap();
        assert!((min - 1.0).abs() < 1e-9 && (avg - 2.0).abs() < 1e-9 && (max - 3.0).abs() < 1e-9);
    }
}
