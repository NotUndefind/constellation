//! Sondes complémentaires au ping : connexion TCP, DNS inverse, NetBIOS.

use crate::netbios::{nbstat_query, parse_nbstat, NetbiosInfo};
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::Semaphore;

/// Ports testés pour les appareils qui ignorent le ping (iPhone : 62078).
pub const ALIVE_PORTS: &[u16] = &[80, 443, 22, 445, 62078, 8080, 7000, 5000, 554, 8008];

/// Vrai si l'hôte répond sur au moins un port (accepté OU refusé : dans les deux cas il est là).
pub async fn tcp_alive(ip: Ipv4Addr, timeout: Duration) -> bool {
    let mut set = tokio::task::JoinSet::new();
    for &port in ALIVE_PORTS {
        set.spawn(async move {
            match tokio::time::timeout(timeout, TcpStream::connect(SocketAddrV4::new(ip, port))).await {
                Ok(Ok(_)) => true,
                Ok(Err(e)) => e.kind() == std::io::ErrorKind::ConnectionRefused,
                Err(_) => false,
            }
        });
    }
    while let Some(r) = set.join_next().await {
        if r.unwrap_or(false) {
            set.abort_all();
            return true;
        }
    }
    false
}

/// Teste plusieurs hôtes en parallèle (limité pour rester sous la limite de fichiers ouverts).
pub async fn tcp_sweep(ips: Vec<Ipv4Addr>, timeout: Duration, parallel: usize) -> Vec<Ipv4Addr> {
    let sem = Arc::new(Semaphore::new(parallel.max(1)));
    let mut set = tokio::task::JoinSet::new();
    for ip in ips {
        let sem = sem.clone();
        set.spawn(async move {
            let _p = sem.acquire_owned().await.ok()?;
            tcp_alive(ip, timeout).await.then_some(ip)
        });
    }
    let mut out = Vec::new();
    while let Some(r) = set.join_next().await {
        if let Ok(Some(ip)) = r {
            out.push(ip);
        }
    }
    out
}

/// Ports réellement ouverts (connexion acceptée) parmi `ports`.
pub async fn open_ports(ip: Ipv4Addr, ports: &[u16], timeout: Duration) -> Vec<u16> {
    let mut set = tokio::task::JoinSet::new();
    for &port in ports {
        set.spawn(async move {
            matches!(tokio::time::timeout(timeout, TcpStream::connect(SocketAddrV4::new(ip, port))).await, Ok(Ok(_))).then_some(port)
        });
    }
    let mut out = Vec::new();
    while let Some(r) = set.join_next().await {
        if let Ok(Some(p)) = r {
            out.push(p);
        }
    }
    out.sort();
    out
}

/// Nom DNS inverse (PTR) via le résolveur du système, avec délai max.
pub async fn reverse_dns(ip: Ipv4Addr, timeout: Duration) -> Option<String> {
    let job = tokio::task::spawn_blocking(move || dns_lookup::lookup_addr(&std::net::IpAddr::V4(ip)).ok());
    let name = tokio::time::timeout(timeout, job).await.ok()?.ok()??;
    // Le résolveur renvoie l'IP elle-même quand il n'a pas de nom.
    (name != ip.to_string()).then_some(name)
}

/// Interroge NetBIOS (UDP 137) toutes les adresses d'un coup et collecte les réponses.
pub async fn netbios_sweep(ips: &[Ipv4Addr], wait: Duration) -> HashMap<Ipv4Addr, NetbiosInfo> {
    let mut out = HashMap::new();
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0").await else { return out };
    let txid = (std::process::id() as u16).wrapping_mul(31).wrapping_add(7);
    let q = nbstat_query(txid);
    for ip in ips {
        let _ = sock.send_to(&q, SocketAddrV4::new(*ip, 137)).await;
    }
    let deadline = Instant::now() + wait;
    let mut buf = [0u8; 1024];
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match tokio::time::timeout(left, sock.recv_from(&mut buf)).await {
            Ok(Ok((n, SocketAddr::V4(from)))) => {
                if let Some(info) = parse_nbstat(&buf[..n], txid) {
                    out.insert(*from.ip(), info);
                }
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn open_ports_only_counts_accepted_connections() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let open = l.local_addr().unwrap().port();
        let closed = { let t = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); t.local_addr().unwrap().port() };
        let r = open_ports(Ipv4Addr::LOCALHOST, &[open, closed], Duration::from_millis(500)).await;
        assert_eq!(r, vec![open]);
    }

    #[tokio::test]
    async fn refused_port_means_alive() {
        // 127.0.0.1 répond « connexion refusée » sur les ports fermés : l'hôte est vivant.
        assert!(tcp_alive(Ipv4Addr::LOCALHOST, Duration::from_millis(500)).await);
    }

    #[tokio::test]
    async fn sweep_returns_only_alive() {
        // 192.0.2.0/24 (TEST-NET-1) n'est jamais routé.
        let r = tcp_sweep(vec![Ipv4Addr::LOCALHOST, Ipv4Addr::new(192, 0, 2, 1)], Duration::from_millis(300), 8).await;
        assert_eq!(r, vec![Ipv4Addr::LOCALHOST]);
    }

    #[tokio::test]
    async fn reverse_dns_localhost() {
        let n = reverse_dns(Ipv4Addr::LOCALHOST, Duration::from_secs(2)).await;
        assert_eq!(n.as_deref(), Some("localhost"));
    }
}
