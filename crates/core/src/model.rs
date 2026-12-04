//! Appareil vu sur le réseau, tel qu'envoyé à l'interface.
//! Champs repris de `ScannedDevice` de LanScan, en plus simple.

use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum DeviceKind {
    Router,
    Computer,
    Phone,
    Tablet,
    Tv,
    Speaker,
    Printer,
    Nas,
    Camera,
    Console,
    SmartHome,
    Server,
    VirtualMachine,
    ThisMac,
    #[default]
    Unknown,
}

impl DeviceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Router => "Box / routeur",
            Self::Computer => "Ordinateur",
            Self::Phone => "Téléphone",
            Self::Tablet => "Tablette",
            Self::Tv => "TV / streaming",
            Self::Speaker => "Enceinte",
            Self::Printer => "Imprimante",
            Self::Nas => "Stockage réseau",
            Self::Camera => "Caméra",
            Self::Console => "Console",
            Self::SmartHome => "Maison connectée",
            Self::Server => "Serveur",
            Self::VirtualMachine => "Machine virtuelle",
            Self::ThisMac => "Ce Mac",
            Self::Unknown => "Appareil",
        }
    }
}

/// Service annoncé en Bonjour (mDNS).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    /// ex. `_airplay._tcp`
    pub kind: String,
    /// Libellé lisible, ex. « AirPlay »
    pub label: String,
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    /// Clé stable : MAC si connue, sinon `ip:<adresse>`.
    pub key: String,
    pub ip: Option<Ipv4Addr>,
    pub mac: Option<String>,
    pub random_mac: bool,
    pub vendor: Option<String>,
    pub dns_name: Option<String>,
    pub mdns_name: Option<String>,
    /// Nom d'instance Bonjour, ex. « Freebox Server » ou « Home ».
    #[serde(default)]
    pub mdns_instance: Option<String>,
    pub netbios_name: Option<String>,
    pub netbios_group: Option<String>,
    /// Modèle annoncé en Bonjour (`model=` du TXT), ex. « MacBookPro18,3 ».
    pub model: Option<String>,
    pub services: Vec<Service>,
    pub kind: DeviceKind,
    pub kind_label: String,
    pub online: bool,
    pub latency_ms: Option<f64>,
    pub is_gateway: bool,
    pub is_self: bool,
    // Données de l'utilisateur, conservées entre les scans.
    pub custom_name: Option<String>,
    pub note: Option<String>,
    pub first_seen: u64,
    pub last_seen: u64,
    /// Nom affiché, calculé (custom > mDNS > NetBIOS > DNS > fabricant).
    pub name: String,
    /// Une URL web si l'appareil expose une page (port 80/443 ou service _http).
    pub web_url: Option<String>,

    // ---------- Regroupement par machine physique (cf. group.rs) ----------
    /// Hyperviseur d'une VM, déduit de sa MAC (« Proxmox », « VMware »…).
    #[serde(default)]
    pub hypervisor: Option<String>,
    /// Hôte d'hyperviseur détecté par son port d'admin (« Proxmox »…).
    #[serde(default)]
    pub host_of: Option<String>,
    /// Machine à laquelle cet appareil est rattaché (calculé).
    #[serde(default)]
    pub parent_key: Option<String>,
    /// Rattachement choisi par l'utilisateur.
    #[serde(default)]
    pub manual_parent: Option<String>,
    /// L'utilisateur ne veut pas que cet appareil soit regroupé.
    #[serde(default)]
    pub detached: bool,
}

pub fn key_for(mac: Option<&str>, ip: Option<Ipv4Addr>) -> String {
    match (mac, ip) {
        (Some(m), _) => m.to_lowercase(),
        (None, Some(ip)) => format!("ip:{ip}"),
        (None, None) => String::new(),
    }
}

/// Vrai pour les noms générés : identifiants hexadécimaux, UUID (ex. Home Assistant).
pub fn looks_generated(name: &str) -> bool {
    let core: String = name.chars().filter(|c| *c != '-').collect();
    core.len() >= 12 && core.chars().all(|c| c.is_ascii_hexdigit())
}

/// Enlève les suffixes de domaine locaux : `nas.home` → `nas`, `iPhone.local.` → `iPhone`.
pub fn clean_hostname(name: &str) -> String {
    let n = name.trim().trim_end_matches('.');
    const LOCAL: &[&str] = &[".local", ".lan", ".home", ".box", ".localdomain", ".home.arpa", ".fritz.box", ".station", ".bbox.lan", ".freebox"];
    let mut s = n.to_string();
    for suf in LOCAL {
        if s.to_lowercase().ends_with(suf) && s.len() > suf.len() {
            s.truncate(s.len() - suf.len());
            break;
        }
    }
    s
}

impl Device {
    /// Recalcule les champs dérivés (nom affiché, type, URL web).
    pub fn finalize(&mut self) {
        self.kind = crate::kind::infer(self);
        self.kind_label = self.kind.label().to_string();
        self.name = self.display_name();
        self.web_url = self.guess_web_url();
    }

    fn display_name(&self) -> String {
        let pick = |o: &Option<String>| o.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        if let Some(n) = pick(&self.custom_name) {
            return n;
        }
        let readable = |o: &Option<String>| pick(o).map(|n| clean_hostname(&n)).filter(|n| !looks_generated(n));
        if let Some(n) = readable(&self.mdns_name).or_else(|| readable(&self.netbios_name)).or_else(|| readable(&self.mdns_instance)) {
            return n;
        }
        if let Some(n) = pick(&self.dns_name) {
            let c = clean_hostname(&n);
            // Les box renvoient parfois l'IP elle-même ou un nom générique.
            if c.parse::<Ipv4Addr>().is_err() && !c.is_empty() {
                return c;
            }
        }
        if self.is_self {
            return "Ce Mac".into();
        }
        match (&self.vendor, self.kind) {
            (Some(v), DeviceKind::Unknown) => format!("Appareil {v}"),
            (Some(v), k) => format!("{} {v}", k.label()),
            (None, DeviceKind::Unknown) => self.ip.map(|i| i.to_string()).unwrap_or_else(|| "Appareil".into()),
            (None, k) => k.label().to_string(),
        }
    }

    fn guess_web_url(&self) -> Option<String> {
        let ip = self.ip?;
        let http = self.services.iter().find(|s| s.kind.starts_with("_http._tcp") || s.kind.starts_with("_https._tcp"));
        if let Some(s) = http {
            let scheme = if s.kind.starts_with("_https") || s.port == 443 { "https" } else { "http" };
            let port = if matches!(s.port, 80 | 443 | 0) { String::new() } else { format!(":{}", s.port) };
            return Some(format!("{scheme}://{ip}{port}"));
        }
        if self.is_gateway {
            return Some(format!("http://{ip}"));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev() -> Device {
        Device { ip: Some(Ipv4Addr::new(192, 168, 1, 30)), ..Default::default() }
    }

    #[test]
    fn name_priority() {
        let mut d = dev();
        d.vendor = Some("Apple".into());
        d.finalize();
        assert_eq!(d.name, "Appareil Apple");
        d.dns_name = Some("macbook.home".into());
        d.finalize();
        assert_eq!(d.name, "macbook");
        d.netbios_name = Some("MACBOOK-PRO".into());
        d.finalize();
        assert_eq!(d.name, "MACBOOK-PRO");
        d.mdns_name = Some("MacBook-Air.local.".into());
        d.finalize();
        assert_eq!(d.name, "MacBook-Air");
        d.custom_name = Some("  Mon Mac  ".into());
        d.finalize();
        assert_eq!(d.name, "Mon Mac");
    }

    #[test]
    fn skips_generated_names() {
        let mut d = dev();
        d.mdns_name = Some("180322e0c9b143759a4e268d.local.".into());
        d.mdns_instance = Some("Maison".into());
        d.finalize();
        assert_eq!(d.name, "Maison");
        assert!(looks_generated("3f2a9c10-4b7e-11ee-be56-0242ac120002"));
        assert!(!looks_generated("deadbeef"));
        assert!(!looks_generated("Freebox-Server"));
    }

    #[test]
    fn falls_back_to_ip() {
        let mut d = dev();
        d.dns_name = Some("192.168.1.30".into());
        d.finalize();
        assert_eq!(d.name, "192.168.1.30");
    }

    #[test]
    fn keys() {
        assert_eq!(key_for(Some("AA:BB:cc:00:11:22"), None), "aa:bb:cc:00:11:22");
        assert_eq!(key_for(None, Some(Ipv4Addr::new(10, 0, 0, 1))), "ip:10.0.0.1");
    }

    #[test]
    fn web_url() {
        let mut d = dev();
        d.services.push(Service { kind: "_http._tcp".into(), label: "Web".into(), port: 5000 });
        d.finalize();
        assert_eq!(d.web_url.as_deref(), Some("http://192.168.1.30:5000"));
        let mut g = dev();
        g.is_gateway = true;
        g.finalize();
        assert_eq!(g.web_url.as_deref(), Some("http://192.168.1.30"));
        assert_eq!(g.kind, DeviceKind::Router);
    }

    #[test]
    fn clean_names() {
        assert_eq!(clean_hostname("nas.home"), "nas");
        assert_eq!(clean_hostname("Freebox-Server.local."), "Freebox-Server");
        assert_eq!(clean_hostname("pc.example.com"), "pc.example.com");
    }
}
