//! Plages d'adresses IPv4 à scanner.
//!
//! Formats acceptés (comme LanScan) :
//! - `192.168.1.0/24` (CIDR, sans l'adresse réseau ni le broadcast)
//! - `192.168.1.10-192.168.1.50` ou `192.168.1.10 - 192.168.1.50`
//! - `192.168.1.10-50` (dernier octet seulement)
//! - `192.168.1.42` (une seule adresse)

use serde::Serialize;
use std::fmt;
use std::net::Ipv4Addr;
use std::str::FromStr;

/// Au-delà, le scan devient long et bruyant : on refuse.
pub const MAX_HOSTS: u32 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpRange {
    pub start: Ipv4Addr,
    pub end: Ipv4Addr,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RangeError {
    #[error("adresse IP invalide : {0}")]
    BadIp(String),
    #[error("masque invalide : /{0}")]
    BadPrefix(String),
    #[error("le début de la plage est après la fin")]
    Reversed,
    #[error("plage trop grande ({0} adresses, maximum {MAX_HOSTS})")]
    TooLarge(u32),
    #[error("plage vide")]
    Empty,
}

impl IpRange {
    pub fn new(start: Ipv4Addr, end: Ipv4Addr) -> Result<Self, RangeError> {
        if u32::from(start) > u32::from(end) {
            return Err(RangeError::Reversed);
        }
        let r = Self { start, end };
        if r.len() > MAX_HOSTS {
            return Err(RangeError::TooLarge(r.len()));
        }
        Ok(r)
    }

    /// Plage utilisable d'un sous-réseau (sans réseau ni broadcast).
    /// Les sous-réseaux plus grands que MAX_HOSTS sont réduits au /24 de `ip`.
    pub fn from_interface(ip: Ipv4Addr, mask: Ipv4Addr) -> Self {
        let prefix = u32::from(mask).leading_ones();
        let prefix = if (1u64 << (32 - prefix)) > MAX_HOSTS as u64 + 2 { 24 } else { prefix };
        Self::from_cidr(ip, prefix).expect("préfixe borné")
    }

    fn from_cidr(ip: Ipv4Addr, prefix: u32) -> Result<Self, RangeError> {
        if prefix > 32 {
            return Err(RangeError::BadPrefix(prefix.to_string()));
        }
        if prefix >= 31 {
            // /31 et /32 : toutes les adresses sont des hôtes.
            let mask = if prefix == 32 { u32::MAX } else { u32::MAX << 1 };
            let net = u32::from(ip) & mask;
            return Self::new(Ipv4Addr::from(net), Ipv4Addr::from(net | !mask));
        }
        let mask = u32::MAX << (32 - prefix);
        let net = u32::from(ip) & mask;
        let bcast = net | !mask;
        Self::new(Ipv4Addr::from(net + 1), Ipv4Addr::from(bcast - 1))
    }

    pub fn len(&self) -> u32 {
        u32::from(self.end) - u32::from(self.start) + 1
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    pub fn contains(&self, ip: Ipv4Addr) -> bool {
        (u32::from(self.start)..=u32::from(self.end)).contains(&u32::from(ip))
    }

    pub fn iter(&self) -> impl Iterator<Item = Ipv4Addr> {
        (u32::from(self.start)..=u32::from(self.end)).map(Ipv4Addr::from)
    }
}

fn ip(s: &str) -> Result<Ipv4Addr, RangeError> {
    s.trim().parse().map_err(|_| RangeError::BadIp(s.trim().to_string()))
}

impl FromStr for IpRange {
    type Err = RangeError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim().replace(['–', '—'], "-");
        if s.is_empty() {
            return Err(RangeError::Empty);
        }
        if let Some((addr, prefix)) = s.split_once('/') {
            let p: u32 = prefix.trim().parse().map_err(|_| RangeError::BadPrefix(prefix.trim().into()))?;
            if p < 20 {
                // Refuse les très gros réseaux avant de calculer.
                return Err(RangeError::TooLarge(1u32 << (32 - p).min(31)));
            }
            return Self::from_cidr(ip(addr)?, p);
        }
        if let Some((a, b)) = s.split_once('-') {
            let start = ip(a)?;
            let b = b.trim();
            let end = if b.contains('.') {
                ip(b)?
            } else {
                // `192.168.1.10-50` : seul le dernier octet change.
                let last: u8 = b.parse().map_err(|_| RangeError::BadIp(b.to_string()))?;
                let [x, y, z, _] = start.octets();
                Ipv4Addr::new(x, y, z, last)
            };
            return Self::new(start, end);
        }
        let one = ip(&s)?;
        Self::new(one, one)
    }
}

impl fmt::Display for IpRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.start == self.end {
            write!(f, "{}", self.start)
        } else {
            write!(f, "{} - {}", self.start, self.end)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(s: &str) -> IpRange {
        s.parse().unwrap()
    }

    #[test]
    fn cidr_24_skips_network_and_broadcast() {
        let x = r("192.168.1.0/24");
        assert_eq!(x.start, Ipv4Addr::new(192, 168, 1, 1));
        assert_eq!(x.end, Ipv4Addr::new(192, 168, 1, 254));
        assert_eq!(x.len(), 254);
    }

    #[test]
    fn cidr_uses_network_of_any_host() {
        assert_eq!(r("10.0.0.77/30").to_string(), "10.0.0.77 - 10.0.0.78");
        assert_eq!(r("10.0.0.77/30").len(), 2);
    }

    #[test]
    fn full_range_with_spaces_and_dash_variants() {
        assert_eq!(r("192.168.0.1 – 192.168.0.99").len(), 99);
        assert_eq!(r("192.168.0.1-192.168.0.99").len(), 99);
    }

    #[test]
    fn short_range_last_octet() {
        let x = r("192.168.1.10-50");
        assert_eq!(x.end, Ipv4Addr::new(192, 168, 1, 50));
        assert_eq!(x.len(), 41);
    }

    #[test]
    fn single_address() {
        assert_eq!(r("192.168.1.42").len(), 1);
        assert_eq!(r("192.168.1.42").to_string(), "192.168.1.42");
    }

    #[test]
    fn errors() {
        assert_eq!("".parse::<IpRange>(), Err(RangeError::Empty));
        assert!(matches!("300.1.1.1".parse::<IpRange>(), Err(RangeError::BadIp(_))));
        assert_eq!("10.0.0.9-10.0.0.1".parse::<IpRange>(), Err(RangeError::Reversed));
        assert!(matches!("10.0.0.0/8".parse::<IpRange>(), Err(RangeError::TooLarge(_))));
        assert!(matches!("10.0.0.0-10.0.255.255".parse::<IpRange>(), Err(RangeError::TooLarge(_))));
    }

    #[test]
    fn from_interface_mask() {
        let x = IpRange::from_interface(Ipv4Addr::new(192, 168, 1, 23), Ipv4Addr::new(255, 255, 255, 0));
        assert_eq!(x.to_string(), "192.168.1.1 - 192.168.1.254");
        // Un /16 est trop grand : on se limite au /24 de l'interface.
        let y = IpRange::from_interface(Ipv4Addr::new(172, 16, 4, 9), Ipv4Addr::new(255, 255, 0, 0));
        assert_eq!(y.to_string(), "172.16.4.1 - 172.16.4.254");
        // Un /22 tient dans la limite.
        let z = IpRange::from_interface(Ipv4Addr::new(10, 1, 6, 9), Ipv4Addr::new(255, 255, 252, 0));
        assert_eq!(z.len(), 1022);
    }

    #[test]
    fn contains_and_iter() {
        let x = r("192.168.1.250-192.168.2.3");
        assert!(x.contains(Ipv4Addr::new(192, 168, 2, 0)));
        assert!(!x.contains(Ipv4Addr::new(192, 168, 2, 4)));
        assert_eq!(x.iter().count(), 10);
    }
}
