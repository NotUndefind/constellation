//! Interfaces réseau de la machine et plage par défaut.

use crate::range::IpRange;
use serde::Serialize;
use std::net::Ipv4Addr;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Interface {
    pub name: String,
    pub ip: Ipv4Addr,
    pub mask: Ipv4Addr,
    pub prefix: u32,
    /// Plage scannée par défaut sur cette interface.
    pub range: String,
    pub hosts: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInfo {
    pub interfaces: Vec<Interface>,
    /// Interface de la route par défaut (sinon la première utilisable).
    pub default_interface: Option<String>,
    pub gateway: Option<Ipv4Addr>,
}

fn is_usable(name: &str, ip: Ipv4Addr) -> bool {
    !ip.is_loopback() && !ip.is_link_local() && !name.starts_with("utun") && !name.starts_with("bridge")
        && !name.starts_with("awdl") && !name.starts_with("llw")
}

pub fn interfaces() -> Vec<Interface> {
    let mut out: Vec<Interface> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(v4) if is_usable(&i.name, v4.ip) => {
                let r = IpRange::from_interface(v4.ip, v4.netmask);
                Some(Interface {
                    prefix: u32::from(v4.netmask).leading_ones(),
                    range: r.to_string(),
                    hosts: r.len(),
                    name: i.name,
                    ip: v4.ip,
                    mask: v4.netmask,
                })
            }
            _ => None,
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out.dedup_by(|a, b| a.name == b.name && a.ip == b.ip);
    out
}

/// Lit `route -n get default` : (passerelle, interface).
pub fn parse_route_get(output: &str) -> (Option<Ipv4Addr>, Option<String>) {
    let mut gw = None;
    let mut iface = None;
    for line in output.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("gateway:") {
            gw = v.trim().parse().ok();
        } else if let Some(v) = line.strip_prefix("interface:") {
            iface = Some(v.trim().to_string());
        }
    }
    (gw, iface)
}

pub fn default_route() -> (Option<Ipv4Addr>, Option<String>) {
    std::process::Command::new("/sbin/route")
        .args(["-n", "get", "default"])
        .output()
        .map(|o| parse_route_get(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or((None, None))
}

pub fn network_info() -> NetworkInfo {
    let interfaces = interfaces();
    let (gateway, route_iface) = default_route();
    let default_interface = route_iface
        .filter(|n| interfaces.iter().any(|i| &i.name == n))
        .or_else(|| interfaces.iter().find(|i| i.ip.is_private()).map(|i| i.name.clone()))
        .or_else(|| interfaces.first().map(|i| i.name.clone()));
    NetworkInfo { interfaces, default_interface, gateway }
}

impl NetworkInfo {
    pub fn default_range(&self) -> Option<IpRange> {
        let name = self.default_interface.as_ref()?;
        let i = self.interfaces.iter().find(|i| &i.name == name)?;
        Some(IpRange::from_interface(i.ip, i.mask))
    }

    /// Interface dont le sous-réseau contient l'adresse (pour savoir si une IP est « locale »).
    pub fn interface_for(&self, ip: Ipv4Addr) -> Option<&Interface> {
        self.interfaces.iter().find(|i| u32::from(i.ip) & u32::from(i.mask) == u32::from(ip) & u32::from(i.mask))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_route_output() {
        let out = "   route to: default\ndestination: default\n       mask: default\n    gateway: 192.168.1.254\n  interface: en0\n      flags: <UP,GATEWAY,DONE,STATIC,PRCLONING,GLOBAL>\n";
        let (gw, i) = parse_route_get(out);
        assert_eq!(gw, Some(Ipv4Addr::new(192, 168, 1, 254)));
        assert_eq!(i.as_deref(), Some("en0"));
        assert_eq!(parse_route_get("route: writing to routing socket: not in table"), (None, None));
    }

    #[test]
    fn filters_virtual_interfaces() {
        assert!(!is_usable("lo0", Ipv4Addr::LOCALHOST));
        assert!(!is_usable("utun3", Ipv4Addr::new(10, 8, 0, 2)));
        assert!(!is_usable("en0", Ipv4Addr::new(169, 254, 3, 4)));
        assert!(is_usable("en0", Ipv4Addr::new(192, 168, 1, 20)));
    }

    #[test]
    fn interface_for_matches_subnet() {
        let info = NetworkInfo {
            interfaces: vec![Interface {
                name: "en0".into(),
                ip: Ipv4Addr::new(192, 168, 1, 20),
                mask: Ipv4Addr::new(255, 255, 255, 0),
                prefix: 24,
                range: String::new(),
                hosts: 254,
            }],
            default_interface: Some("en0".into()),
            gateway: None,
        };
        assert!(info.interface_for(Ipv4Addr::new(192, 168, 1, 99)).is_some());
        assert!(info.interface_for(Ipv4Addr::new(192, 168, 2, 99)).is_none());
        assert_eq!(info.default_range().unwrap().to_string(), "192.168.1.1 - 192.168.1.254");
    }
}
