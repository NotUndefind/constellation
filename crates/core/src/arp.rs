//! Table ARP du système (IP → MAC), lue via `sysctl(PF_ROUTE, NET_RT_FLAGS, RTF_LLINFO)`.
//! C'est la méthode de LanScan (`arpTableFromSysctlDict`) : pas besoin de droits root.

use std::collections::HashMap;
use std::net::Ipv4Addr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpEntry {
    pub ip: Ipv4Addr,
    pub mac: String,
    /// Date d'expiration (secondes, horloge du noyau). Change quand l'appareil répond à nouveau.
    pub expire: i32,
}

const AF_INET: u8 = 2;
const AF_LINK: u8 = 18;
/// Taille de `struct rt_msghdr` sur macOS (vérifiée par test contre libc).
pub const RT_MSGHDR_LEN: usize = 92;
/// Position de `rmx_expire` dans rt_msghdr (36 o d'en-tête + locks, mtu, hopcount).
const EXPIRE_OFFSET: usize = 36 + 12;

fn round_up(len: usize) -> usize {
    if len == 0 { 4 } else { (len + 3) & !3 }
}

pub fn format_mac(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(":")
}

/// Décode le dump brut renvoyé par sysctl.
pub fn parse_route_dump(buf: &[u8]) -> Vec<ArpEntry> {
    let mut out = Vec::new();
    let mut p = 0;
    while p + RT_MSGHDR_LEN <= buf.len() {
        let msglen = u16::from_ne_bytes([buf[p], buf[p + 1]]) as usize;
        if msglen < RT_MSGHDR_LEN || p + msglen > buf.len() {
            break;
        }
        let msg = &buf[p..p + msglen];
        let expire = i32::from_ne_bytes(msg[EXPIRE_OFFSET..EXPIRE_OFFSET + 4].try_into().unwrap());
        let mut q = RT_MSGHDR_LEN;
        // 1re adresse : destination (sockaddr_in) ; 2e : passerelle (sockaddr_dl avec la MAC).
        let mut ip = None;
        let mut mac = None;
        for _ in 0..2 {
            let Some(&sa_len) = msg.get(q) else { break };
            let family = msg.get(q + 1).copied().unwrap_or(0);
            let sa = &msg[q..(q + sa_len as usize).min(msg.len())];
            if family == AF_INET && sa.len() >= 8 {
                ip = Some(Ipv4Addr::new(sa[4], sa[5], sa[6], sa[7]));
            } else if family == AF_LINK && sa.len() >= 8 {
                let nlen = sa[5] as usize;
                let alen = sa[6] as usize;
                if alen == 6 && sa.len() >= 8 + nlen + 6 {
                    mac = Some(format_mac(&sa[8 + nlen..8 + nlen + 6]));
                }
            }
            q += round_up(sa_len as usize);
        }
        if let (Some(ip), Some(mac)) = (ip, mac) {
            out.push(ArpEntry { ip, mac, expire });
        }
        p += msglen;
    }
    out
}

#[cfg(target_os = "macos")]
pub fn read_table() -> std::io::Result<Vec<ArpEntry>> {
    let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, libc::AF_INET, libc::NET_RT_FLAGS, libc::RTF_LLINFO];
    let mut len: libc::size_t = 0;
    // SAFETY: appels sysctl standards ; le tampon est dimensionné par le premier appel.
    unsafe {
        if libc::sysctl(mib.as_mut_ptr(), 6, std::ptr::null_mut(), &mut len, std::ptr::null_mut(), 0) < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut buf = vec![0u8; len + 512];
        len = buf.len();
        if libc::sysctl(mib.as_mut_ptr(), 6, buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) < 0 {
            return Err(std::io::Error::last_os_error());
        }
        buf.truncate(len);
        Ok(parse_route_dump(&buf))
    }
}

#[cfg(not(target_os = "macos"))]
pub fn read_table() -> std::io::Result<Vec<ArpEntry>> {
    Ok(Vec::new())
}

/// Table indexée par IP, en ignorant les entrées incomplètes et le broadcast.
pub fn table_by_ip() -> HashMap<Ipv4Addr, ArpEntry> {
    read_table()
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.mac != "ff:ff:ff:ff:ff:ff" && e.mac != "00:00:00:00:00:00")
        .map(|e| (e.ip, e))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn header_size_matches_libc() {
        assert_eq!(std::mem::size_of::<libc::rt_msghdr>(), RT_MSGHDR_LEN);
        let h: libc::rt_msghdr = unsafe { std::mem::zeroed() };
        let base = &h as *const _ as usize;
        assert_eq!(&h.rtm_rmx.rmx_expire as *const _ as usize - base, EXPIRE_OFFSET);
    }

    fn message(ip: [u8; 4], mac: [u8; 6], expire: i32, ifname: &[u8]) -> Vec<u8> {
        let mut m = vec![0u8; RT_MSGHDR_LEN];
        m[EXPIRE_OFFSET..EXPIRE_OFFSET + 4].copy_from_slice(&expire.to_ne_bytes());
        // sockaddr_inarp (16 o)
        let mut sin = vec![16, AF_INET, 0, 0];
        sin.extend_from_slice(&ip);
        sin.extend_from_slice(&[0; 8]);
        m.extend_from_slice(&sin);
        // sockaddr_dl : len, family, index(2), type, nlen, alen, slen, data
        let mut sdl = vec![0, AF_LINK, 4, 0, 6, ifname.len() as u8, 6, 0];
        sdl.extend_from_slice(ifname);
        sdl.extend_from_slice(&mac);
        sdl[0] = sdl.len() as u8;
        while sdl.len() % 4 != 0 {
            sdl.push(0);
        }
        m.extend_from_slice(&sdl);
        let len = m.len() as u16;
        m[0..2].copy_from_slice(&len.to_ne_bytes());
        m
    }

    #[test]
    fn parses_entries() {
        let mut buf = message([192, 168, 1, 1], [0x3c, 0x07, 0x54, 1, 2, 3], 1234, b"en0");
        buf.extend(message([192, 168, 1, 20], [0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff], 99, b"en0"));
        let e = parse_route_dump(&buf);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].ip, Ipv4Addr::new(192, 168, 1, 1));
        assert_eq!(e[0].mac, "3c:07:54:01:02:03");
        assert_eq!(e[0].expire, 1234);
        assert_eq!(e[1].mac, "aa:bb:cc:dd:ee:ff");
    }

    #[test]
    fn skips_incomplete_entries() {
        let mut m = message([192, 168, 1, 5], [0; 6], 0, b"en0");
        // alen = 0 : entrée en attente de réponse ARP.
        m[RT_MSGHDR_LEN + 16 + 6] = 0;
        assert!(parse_route_dump(&m).is_empty());
        assert!(parse_route_dump(&[1, 2, 3]).is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn reads_real_table_without_error() {
        assert!(read_table().is_ok());
    }
}
