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
            Self::VirtualMachine => "Machine hébergée",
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
    /// Icône choisie par l'utilisateur (nom d'icône Lucide, ex. « gamepad-2 »).
    #[serde(default)]
    pub custom_icon: Option<String>,
    /// Couleur choisie par l'utilisateur (nom de la palette de l'interface, ex. « indigo »).
    #[serde(default)]
    pub custom_color: Option<String>,
    /// Groupe libre auquel l'appareil appartient (id de `DeviceStore::groups`).
    #[serde(default)]
    pub group_id: Option<String>,
    pub first_seen: u64,
    pub last_seen: u64,
    /// Nom affiché, calculé (custom > mDNS > NetBIOS > DNS > fabricant).
    pub name: String,
    /// Une URL web si l'appareil expose une page (port 80/443 ou service _http).
    pub web_url: Option<String>,
    /// Services web trouvés (port, titre de la page, serveur).
    #[serde(default)]
    pub websites: Vec<crate::web::WebSite>,
    /// Nom DNS ou Bonjour vérifié (il renvoie bien vers cette IP), utilisé dans les liens web.
    #[serde(default)]
    pub web_host: Option<String>,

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

/// Titres de page qui ne disent rien de l'appareil.
pub fn is_generic_title(t: &str) -> bool {
    const EXACT: &[&str] = &["login", "log in", "sign in", "connexion", "index", "home", "welcome", "untitled", "document",
        "redirect", "redirecting", "loading", "web server", "it works!", "error", "page not found", "opening"];
    const CONTAINS: &[&str] = &["404", "403 forbidden", "401 unauthorized", "400 ", "500 internal", "502 bad gateway", "503 service",
        "not found", "default page", "welcome to nginx", "it works", "plain http request"];
    let l = t.trim().trim_end_matches(['.', '…']).trim().to_lowercase();
    l.chars().count() < 3 || EXACT.contains(&l.as_str()) || CONTAINS.iter().any(|c| l.contains(c))
}

/// Noms d'hôte par défaut des systèmes et conteneurs : ils ne décrivent pas ce qui tourne dessus.
pub fn is_generic_hostname(name: &str) -> bool {
    const GENERIC: &[&str] = &["proxmox", "pve", "debian", "ubuntu", "localhost", "docker", "raspberrypi", "lxc", "server",
        "alpine", "nixos", "fedora", "centos", "rocky", "almalinux", "archlinux", "arch", "host", "vm", "container", "node",
        "linux", "machine", "default", "unraid", "truenas", "openmediavault", "dietpi", "homeserver"];
    let n = name.trim().to_lowercase();
    let n = n.split('.').next().unwrap_or(&n);
    let numbered = |prefix: &str| n.strip_prefix(prefix).is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit() || c == '-'));
    GENERIC.contains(&n) || ["ct", "vm", "lxc", "pve", "node", "host"].iter().any(|p| numbered(p))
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
        if let Some(ip) = self.ip {
            for w in &mut self.websites {
                w.link = crate::web::with_host(&w.url, ip, self.web_host.as_deref());
            }
        }
        // Un seul lien principal ; les autres services utiles à part ; doublons et erreurs masqués.
        let primary = crate::web::best(&self.websites).map(|w| w.port);
        let others: Vec<u16> = crate::web::secondary(&self.websites).iter().map(|w| w.port).collect();
        for w in &mut self.websites {
            w.role = if Some(w.port) == primary { "primary" } else if others.contains(&w.port) { "other" } else { "hidden" }.into();
        }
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
        // Noms réseau lisibles. Un nom d'hôte générique (« proxmox », « debian », « ct100 »…) ne dit rien :
        // le titre du site web, s'il est parlant, passe alors devant.
        let names: Vec<String> = [&self.mdns_name, &self.netbios_name, &self.mdns_instance, &self.dns_name]
            .iter()
            .filter_map(|o| pick(o))
            .map(|n| clean_hostname(&n))
            .filter(|n| !n.is_empty() && !looks_generated(n) && n.parse::<Ipv4Addr>().is_err())
            .collect();
        if let Some(n) = names.iter().find(|n| !is_generic_hostname(n)) {
            return n.clone();
        }
        if let Some(t) = self.web_title() {
            return t;
        }
        if let Some(n) = names.first() {
            return n.clone();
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

    /// Titre parlant du site principal (pas une page d'erreur ni « Login »).
    fn web_title(&self) -> Option<String> {
        crate::web::best(&self.websites)
            .filter(|w| w.status < 400)
            .and_then(|w| w.title.as_deref())
            .filter(|t| !is_generic_title(t))
            .map(str::to_string)
    }

    fn guess_web_url(&self) -> Option<String> {
        if let Some(w) = crate::web::best(&self.websites) {
            return Some(if w.link.is_empty() { w.url.clone() } else { w.link.clone() });
        }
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

    fn web(port: u16, https: bool, title: Option<&str>) -> crate::web::WebSite {
        crate::web::WebSite { url: crate::web::base_url(Ipv4Addr::new(192, 168, 1, 30), port, https), port, https, title: title.map(str::to_string), server: None, status: 200, link: String::new(), role: String::new() }
    }

    #[test]
    fn website_gives_url_and_last_resort_name() {
        let mut d = dev();
        d.websites = vec![web(80, false, None), web(5001, true, Some("Synology DiskStation - NAS"))];
        d.finalize();
        assert_eq!(d.web_url.as_deref(), Some("https://192.168.1.30:5001"));
        assert_eq!(d.name, "Synology DiskStation - NAS", "pas d'autre nom : on prend le titre du site");
        d.dns_name = Some("nas.home".into());
        d.finalize();
        assert_eq!(d.name, "nas", "un vrai nom réseau passe avant le titre");
        // Titres génériques ignorés comme nom.
        let mut g = dev();
        g.vendor = Some("Dell".into());
        g.websites = vec![web(80, false, Some("Login"))];
        g.finalize();
        assert_eq!(g.name, "Ordinateur Dell", "« Login » n'est pas un nom");
    }

    #[test]
    fn links_use_the_verified_hostname() {
        let mut d = dev();
        d.websites = vec![web(80, false, Some("Pi-hole")), web(8006, true, Some("Proxmox"))];
        d.web_host = Some("pi.hole".into());
        d.finalize();
        assert_eq!(d.web_url.as_deref(), Some("http://pi.hole"));
        assert_eq!(d.websites[1].link, "https://pi.hole:8006");
        d.web_host = None;
        d.finalize();
        assert_eq!(d.websites[0].link, "http://192.168.1.30");
    }

    /// Cas réel : 192.168.1.180, conteneur LXC nommé « proxmox » dans le DNS, qui fait tourner Nginx Proxy Manager.
    #[test]
    fn generic_hostname_gives_way_to_the_web_app() {
        let mut d = dev();
        d.ip = Some(Ipv4Addr::new(192, 168, 1, 180));
        d.dns_name = Some("proxmox.lan".into());
        d.hypervisor = Some("Proxmox".into());
        let mut e404 = web(80, false, Some("404 Not Found"));
        e404.status = 404;
        d.websites = vec![e404, web(81, false, Some("Nginx Proxy Manager")), web(3000, false, None)];
        d.finalize();
        assert_eq!(d.name, "Nginx Proxy Manager");
        assert_eq!(d.web_url.as_deref(), Some("http://192.168.1.30:81"));
        // Sans site parlant, le nom DNS reste (mieux que rien).
        d.websites.retain(|w| w.port != 81);
        d.finalize();
        assert_eq!(d.name, "proxmox");
        // Un vrai nom DNS n'est jamais remplacé par le titre du site.
        let mut p = dev();
        p.dns_name = Some("pi.hole".into());
        p.websites = vec![web(80, false, Some("Pi-hole Admin"))];
        p.finalize();
        assert_eq!(p.name, "pi.hole");
    }

    #[test]
    fn site_roles_one_primary_link() {
        let mut d = dev();
        let mut e404 = web(80, false, Some("404 Not Found"));
        e404.status = 404;
        d.websites = vec![e404, web(81, false, Some("Nginx Proxy Manager")), web(443, true, None), web(3000, false, None)];
        d.finalize();
        let role = |p: u16| d.websites.iter().find(|w| w.port == p).unwrap().role.clone();
        assert_eq!(role(81), "primary");
        assert_eq!(role(80), "hidden", "page d'erreur du proxy");
        assert_eq!(role(443), "other");
        assert_eq!(role(3000), "other");
        assert_eq!(d.websites.iter().filter(|w| w.role == "primary").count(), 1);
    }

    #[test]
    fn generic_hostnames() {
        for n in ["proxmox", "pve", "debian", "ubuntu", "localhost", "docker", "raspberrypi", "ct100", "vm101", "lxc", "server", "alpine", "nixos", "fedora"] {
            assert!(is_generic_hostname(n), "{n}");
        }
        for n in ["pi", "nas-salon", "homeassistant", "jellyfin", "proxmox-backup"] {
            assert!(!is_generic_hostname(n), "{n}");
        }
    }

    #[test]
    fn generic_titles_from_a_real_network() {
        for t in ["Error 404 - Page Not Found", "404 Not Found", "Opening...", "Apache2 Debian Default Page: It works",
            "400 The plain HTTP request was sent to HTTPS port", "403 Forbidden", "Welcome to nginx!", "Loading…", "Redirecting"] {
            assert!(is_generic_title(t), "{t} devrait être ignoré");
        }
        for t in ["Pi-hole pihole", "Home Assistant", "Freebox OS :: Identification", "Dokploy", "Nginx Proxy Manager", "Brother MFC-J491DW"] {
            assert!(!is_generic_title(t), "{t} est utile");
        }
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
