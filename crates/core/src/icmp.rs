//! Ping ICMP sans droits root (socket SOCK_DGRAM/IPPROTO_ICMP de macOS).
//! Un seul socket pour toute la plage : on envoie tout, puis on écoute les réponses.

use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use std::collections::HashMap;
use std::mem::MaybeUninit;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::{Duration, Instant};

pub fn checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    for chunk in data.chunks(2) {
        let word = if chunk.len() == 2 { u16::from_be_bytes([chunk[0], chunk[1]]) } else { u16::from(chunk[0]) << 8 };
        sum += u32::from(word);
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

pub fn echo_request(id: u16, seq: u16) -> [u8; 16] {
    let mut p = [0u8; 16];
    p[0] = 8; // echo request
    p[4..6].copy_from_slice(&id.to_be_bytes());
    p[6..8].copy_from_slice(&seq.to_be_bytes());
    p[8..16].copy_from_slice(b"constell");
    let c = checksum(&p);
    p[2..4].copy_from_slice(&c.to_be_bytes());
    p
}

/// Extrait (id, seq) d'une réponse « echo reply ». Le noyau macOS peut inclure l'en-tête IP.
pub fn parse_echo_reply(buf: &[u8]) -> Option<(u16, u16)> {
    let icmp = if buf.first().is_some_and(|b| b >> 4 == 4) {
        let ihl = ((buf[0] & 0x0f) as usize) * 4;
        buf.get(ihl..)?
    } else {
        buf
    };
    if icmp.len() < 8 || icmp[0] != 0 {
        return None;
    }
    Some((u16::from_be_bytes([icmp[4], icmp[5]]), u16::from_be_bytes([icmp[6], icmp[7]])))
}

#[derive(Debug, Default)]
pub struct Sweep {
    /// IP → latence de la 1re réponse.
    pub replies: HashMap<Ipv4Addr, Duration>,
    /// Envois refusés par macOS (EHOSTUNREACH) : signe que l'accès « Réseau local » est refusé.
    pub refused: usize,
    pub sent: usize,
}

impl Sweep {
    /// Vrai si macOS a bloqué la plupart des envois.
    pub fn looks_blocked(&self) -> bool {
        self.sent >= 4 && self.refused * 2 > self.sent
    }
}

/// Pinge toutes les adresses (bloquant).
/// `rounds` envois espacés de `gap`, puis écoute jusqu'à `timeout` après le dernier envoi.
pub fn sweep(targets: &[Ipv4Addr], rounds: u16, gap: Duration, timeout: Duration) -> std::io::Result<Sweep> {
    let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::ICMPV4))?;
    sock.set_read_timeout(Some(Duration::from_millis(50)))?;
    let id = (std::process::id() as u16) ^ 0x5ca7;
    let mut sent: HashMap<Ipv4Addr, Instant> = HashMap::with_capacity(targets.len());
    let mut got: HashMap<Ipv4Addr, Duration> = HashMap::new();
    let (mut refused, mut sent_count) = (0usize, 0usize);
    let mut buf = [MaybeUninit::<u8>::uninit(); 1500];

    let mut drain = |sent: &HashMap<Ipv4Addr, Instant>, got: &mut HashMap<Ipv4Addr, Duration>, until: Instant| {
        while Instant::now() < until {
            match sock.recv_from(&mut buf) {
                Ok((n, from)) => {
                    // SAFETY: recv_from a initialisé les n premiers octets.
                    let data: &[u8] = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast(), n) };
                    let Some(addr) = from.as_socket_ipv4() else { continue };
                    let ip = *addr.ip();
                    if let Some((rid, _)) = parse_echo_reply(data) {
                        // macOS réécrit parfois l'id des sockets DGRAM : on accepte toute IP visée.
                        if rid == id || sent.contains_key(&ip) {
                            if let Some(t0) = sent.get(&ip) {
                                got.entry(ip).or_insert_with(|| t0.elapsed());
                            }
                        }
                    }
                }
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(_) => {}
            }
        }
    };

    for round in 0..rounds {
        for (i, ip) in targets.iter().enumerate() {
            if got.contains_key(ip) {
                continue;
            }
            let pkt = echo_request(id, round * 4096 + i as u16 % 4096);
            sent.entry(*ip).or_insert_with(Instant::now);
            sent_count += 1;
            if let Err(e) = sock.send_to(&pkt, &SockAddr::from(SocketAddrV4::new(*ip, 0))) {
                if e.raw_os_error() == Some(libc::EHOSTUNREACH) {
                    refused += 1;
                }
            }
            // Petite pause toutes les 64 adresses pour ne pas saturer le Wi-Fi.
            if i % 64 == 63 {
                drain(&sent, &mut got, Instant::now() + Duration::from_millis(2));
            }
        }
        drain(&sent, &mut got, Instant::now() + gap);
    }
    drain(&sent, &mut got, Instant::now() + timeout);
    Ok(Sweep { replies: got, refused, sent: sent_count })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_of_request_validates_to_zero() {
        let p = echo_request(0x1234, 7);
        assert_eq!(checksum(&p), 0);
        assert_eq!(p[0], 8);
    }

    #[test]
    fn parses_reply_with_and_without_ip_header() {
        let mut icmp = echo_request(0xabcd, 42);
        icmp[0] = 0;
        assert_eq!(parse_echo_reply(&icmp), Some((0xabcd, 42)));
        let mut with_ip = vec![0x45u8; 1];
        with_ip.extend_from_slice(&[0; 19]);
        with_ip.extend_from_slice(&icmp);
        assert_eq!(parse_echo_reply(&with_ip), Some((0xabcd, 42)));
    }

    #[test]
    fn ignores_non_reply() {
        let req = echo_request(1, 1);
        assert_eq!(parse_echo_reply(&req), None);
        assert_eq!(parse_echo_reply(&[0, 0]), None);
    }

    #[test]
    fn blocked_heuristic() {
        assert!(Sweep { refused: 200, sent: 254, ..Default::default() }.looks_blocked());
        assert!(!Sweep { refused: 3, sent: 254, ..Default::default() }.looks_blocked());
        assert!(!Sweep::default().looks_blocked());
    }

    #[test]
    fn pings_localhost() {
        let r = sweep(&[Ipv4Addr::LOCALHOST], 1, Duration::from_millis(10), Duration::from_millis(300)).unwrap();
        assert!(r.replies.contains_key(&Ipv4Addr::LOCALHOST), "127.0.0.1 doit répondre");
        assert!(!r.looks_blocked());
    }
}
