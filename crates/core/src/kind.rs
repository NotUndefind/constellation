//! Devine le type d'appareil à partir des indices disponibles
//! (services Bonjour, modèle, fabricant, nom). Version simple de « NDI » de LanScan.

use crate::model::{Device, DeviceKind};

/// Libellé lisible d'un type de service Bonjour.
pub fn service_label(kind: &str) -> String {
    let base = kind.trim_end_matches('.').trim_end_matches(".local").trim_end_matches('.');
    let l = match base {
        "_airplay._tcp" => "AirPlay",
        "_raop._tcp" => "AirPlay audio",
        "_googlecast._tcp" => "Chromecast",
        "_spotify-connect._tcp" => "Spotify Connect",
        "_sonos._tcp" => "Sonos",
        "_hap._tcp" | "_hap._udp" => "HomeKit",
        "_homekit._tcp" => "HomeKit",
        "_matter._tcp" | "_matterc._udp" => "Matter",
        "_printer._tcp" => "Imprimante (LPD)",
        "_ipp._tcp" => "Imprimante (IPP)",
        "_ipps._tcp" => "Imprimante (IPPS)",
        "_pdl-datastream._tcp" => "Imprimante (RAW)",
        "_scanner._tcp" | "_uscan._tcp" => "Scanner",
        "_smb._tcp" => "Partage de fichiers (SMB)",
        "_afpovertcp._tcp" => "Partage de fichiers (AFP)",
        "_ssh._tcp" | "_sftp-ssh._tcp" => "SSH",
        "_rfb._tcp" => "Partage d'écran",
        "_http._tcp" => "Page web",
        "_https._tcp" => "Page web (HTTPS)",
        "_companion-link._tcp" => "Appareil Apple",
        "_device-info._tcp" => "Infos appareil",
        "_workstation._tcp" => "Poste de travail",
        "_amzn-wplay._tcp" => "Amazon Fire TV",
        "_axis-video._tcp" => "Caméra Axis",
        "_tidalconnect._tcp" => "Tidal Connect",
        "_ndi._tcp" => "NDI (vidéo)",
        "_airport._tcp" => "Borne AirPort",
        "_adisk._tcp" => "Time Machine",
        "_daap._tcp" => "Partage iTunes",
        "_nvstream._tcp" => "NVIDIA GameStream",
        "_mqtt._tcp" => "MQTT",
        "_esphomelib._tcp" => "ESPHome",
        "_home-assistant._tcp" => "Home Assistant",
        "_philipshue._tcp" | "_hue._tcp" => "Philips Hue",
        "_qdiscover._tcp" => "QNAP",
        "_netaudio-chan._udp" => "Dante audio",
        "_beocore._tcp" => "Bang & Olufsen",
        "_xbox._tcp" => "Xbox",
        _ => "",
    };
    if !l.is_empty() {
        return l.to_string();
    }
    // `_foo-bar._tcp` → « foo-bar »
    base.trim_start_matches('_').split("._").next().unwrap_or(base).to_string()
}

fn has(d: &Device, kinds: &[&str]) -> bool {
    d.services.iter().any(|s| kinds.iter().any(|k| s.kind.starts_with(k)))
}

fn text(d: &Device) -> String {
    [&d.model, &d.mdns_name, &d.netbios_name, &d.dns_name, &d.vendor]
        .iter()
        .filter_map(|o| o.as_deref())
        .chain(d.websites.iter().filter_map(|w| w.title.as_deref()))
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn infer(d: &Device) -> DeviceKind {
    use DeviceKind::*;
    if d.is_self {
        return ThisMac;
    }
    if d.is_gateway {
        return Router;
    }
    if d.host_of.is_some() || d.websites.iter().any(|w| w.title.as_deref().is_some_and(|t| t.to_lowercase().contains("proxmox virtual environment"))) {
        return Server;
    }
    let k = infer_physical(d);
    // Une VM sans rôle plus précis (imprimante, NAS…) est affichée comme machine virtuelle.
    if d.hypervisor.is_some() && matches!(k, Unknown | Computer) {
        return VirtualMachine;
    }
    k
}

fn infer_physical(d: &Device) -> DeviceKind {
    use DeviceKind::*;
    let t = text(d);
    let tokens: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    // Mot entier (« nas » ne doit pas matcher « panasonic »), ou expression avec espace.
    let any = |words: &[&str]| words.iter().any(|w| if w.contains(' ') { t.contains(w) } else { tokens.contains(w) });

    // Modèles Apple annoncés en Bonjour : très fiables.
    if let Some(m) = d.model.as_deref() {
        let m = m.to_lowercase();
        if m.starts_with("iphone") { return Phone; }
        if m.starts_with("ipad") { return Tablet; }
        if m.starts_with("appletv") { return Tv; }
        if m.starts_with("audioaccessory") || m.starts_with("homepod") { return Speaker; }
        if m.starts_with("mac") || m.starts_with("imac") || m.starts_with("j") && m.contains("ap") { return Computer; }
    }
    if has(d, &["_ipp._tcp", "_ipps._tcp", "_printer._tcp", "_pdl-datastream._tcp", "_scanner._tcp", "_uscan._tcp"]) || any(&["printer", "imprimante", "laserjet", "officejet", "deskjet", "epson", "brother", "canon", "kyocera", "lexmark"]) {
        return Printer;
    }
    if has(d, &["_adisk._tcp", "_qdiscover._tcp"]) || any(&["synology", "qnap", "diskstation", "nas", "western digital", "buffalo"]) {
        return Nas;
    }
    if has(d, &["_axis-video._tcp"]) || any(&["camera", "caméra", "hikvision", "dahua", "reolink", "axis comm", "ezviz", "arlo", "wyze", "netatmo"]) {
        return Camera;
    }
    if has(d, &["_sonos._tcp", "_spotify-connect._tcp", "_raop._tcp", "_beocore._tcp", "_tidalconnect._tcp", "_netaudio-chan._udp"]) && !has(d, &["_airplay._tcp", "_googlecast._tcp"])
        || any(&["sonos", "homepod", "bose", "denon", "marantz", "yamaha", "harman", "bang & olufsen", "echo"])
    {
        return Speaker;
    }
    if has(d, &["_googlecast._tcp", "_airplay._tcp", "_amzn-wplay._tcp", "_nvstream._tcp"]) || any(&["tv", "androidtv", "smarttv", "chromecast", "roku", "apple tv", "appletv", "fire tv", "shield", "bravia", "lg electronics", "tcl", "hisense", "vizio"]) {
        return Tv;
    }
    if has(d, &["_xbox._tcp"]) || any(&["playstation", "xbox", "nintendo", "sony interactive"]) {
        return Console;
    }
    if has(d, &["_hap._tcp", "_hap._udp", "_homekit._tcp", "_matter", "_esphomelib._tcp", "_home-assistant._tcp", "_philipshue._tcp", "_hue._tcp", "_mqtt._tcp"])
        || any(&["home assistant", "espressif", "tuya", "shelly", "philips lighting", "signify", "nest", "ecobee", "xiaomi", "aqara", "ring", "tp-link smart", "meross", "somfy", "netatmo"])
    {
        return SmartHome;
    }
    if any(&["iphone", "android", "galaxy", "pixel", "oneplus", "huawei", "oppo", "redmi", "motorola"]) {
        return Phone;
    }
    if any(&["ipad", "tablet", "tab"]) {
        return Tablet;
    }
    if has(d, &["_rfb._tcp", "_smb._tcp", "_ssh._tcp", "_workstation._tcp", "_afpovertcp._tcp"]) || any(&["macbook", "imac", "mac-mini", "macmini", "desktop", "laptop", "pc", "thinkpad", "dell", "lenovo", "intel corporate", "asustek", "micro-star", "raspberry", "proxmox", "vmware", "qemu", "parallels", "virtualbox", "gigabyte", "giga"]) {
        return Computer;
    }
    if any(&["freebox", "livebox", "bbox", "sfr box", "box", "router", "routeur", "netgear", "ubiquiti", "tp-link", "asus", "linksys", "fritz", "mikrotik", "sagemcom"]) {
        return Router;
    }
    if has(d, &["_companion-link._tcp"]) {
        return Phone;
    }
    Unknown
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Service;

    fn svc(kind: &str) -> Service {
        Service { kind: kind.into(), label: service_label(kind), port: 0 }
    }

    fn with(f: impl FnOnce(&mut Device)) -> DeviceKind {
        let mut d = Device::default();
        f(&mut d);
        infer(&d)
    }

    #[test]
    fn labels() {
        assert_eq!(service_label("_airplay._tcp.local."), "AirPlay");
        assert_eq!(service_label("_googlecast._tcp"), "Chromecast");
        assert_eq!(service_label("_weird-thing._tcp.local."), "weird-thing");
    }

    #[test]
    fn virtual_machines_and_hosts() {
        assert_eq!(with(|d| d.hypervisor = Some("Proxmox".into())), DeviceKind::VirtualMachine);
        // VM, LXC ou conteneur : on ne peut pas savoir, donc un terme neutre.
        assert_eq!(DeviceKind::VirtualMachine.label(), "Machine hébergée");
        assert_eq!(with(|d| { d.host_of = Some("Proxmox".into()); d.vendor = Some("Dell".into()); }), DeviceKind::Server);
        // Une VM qui fait imprimante reste reconnue comme imprimante.
        assert_eq!(with(|d| { d.hypervisor = Some("Proxmox".into()); d.services.push(svc("_ipp._tcp")); }), DeviceKind::Printer);
    }

    #[test]
    fn gateway_and_self_win() {
        assert_eq!(with(|d| d.is_gateway = true), DeviceKind::Router);
        assert_eq!(with(|d| { d.is_self = true; d.is_gateway = true; }), DeviceKind::ThisMac);
    }

    #[test]
    fn apple_models() {
        assert_eq!(with(|d| d.model = Some("iPhone15,2".into())), DeviceKind::Phone);
        assert_eq!(with(|d| d.model = Some("MacBookPro18,3".into())), DeviceKind::Computer);
        assert_eq!(with(|d| d.model = Some("AppleTV11,1".into())), DeviceKind::Tv);
        assert_eq!(with(|d| d.model = Some("AudioAccessory5,1".into())), DeviceKind::Speaker);
    }

    #[test]
    fn services_and_vendors() {
        assert_eq!(with(|d| d.services.push(svc("_ipp._tcp"))), DeviceKind::Printer);
        assert_eq!(with(|d| d.services.push(svc("_googlecast._tcp"))), DeviceKind::Tv);
        assert_eq!(with(|d| d.services.push(svc("_sonos._tcp"))), DeviceKind::Speaker);
        assert_eq!(with(|d| d.services.push(svc("_hap._tcp"))), DeviceKind::SmartHome);
        assert_eq!(with(|d| d.vendor = Some("Synology".into())), DeviceKind::Nas);
        assert_eq!(with(|d| d.vendor = Some("Espressif".into())), DeviceKind::SmartHome);
        assert_eq!(with(|d| d.dns_name = Some("iphone.home".into())), DeviceKind::Phone);
        assert_eq!(with(|d| d.vendor = Some("Freebox".into())), DeviceKind::Router);
        assert_eq!(with(|_| {}), DeviceKind::Unknown);
        assert_eq!(with(|d| d.vendor = Some("Panasonic".into())), DeviceKind::Unknown, "pas de faux NAS");
        let site = |t: &str| crate::web::WebSite { url: "http://x".into(), port: 80, https: false, title: Some(t.into()), server: None, status: 200, link: String::new(), role: String::new() };
        assert_eq!(with(|d| d.websites.push(site("Synology DiskStation"))), DeviceKind::Nas);
        assert_eq!(with(|d| d.websites.push(site("Home Assistant"))), DeviceKind::SmartHome);
        assert_eq!(with(|d| d.websites.push(site("Proxmox Virtual Environment"))), DeviceKind::Server);
        assert_eq!(with(|d| d.mdns_name = Some("Xbox-Salon".into())), DeviceKind::Console);
        assert_eq!(with(|d| d.dns_name = Some("DESKTOP-4F2K".into())), DeviceKind::Computer);
    }
}
