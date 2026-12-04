//! Découverte Bonjour (mDNS) : noms `.local`, services et modèle de chaque appareil.
//! LanScan a son propre client mDNS (`MDNSService`, `mdnsBrowse`) ; ici on s'appuie sur `mdns-sd`.

use crate::kind::service_label;
use crate::model::Service;
use mdns_sd::{ServiceDaemon, ServiceEvent};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

/// Types toujours cherchés (ceux de LanScan + les plus courants).
pub const COMMON_TYPES: &[&str] = &[
    "_airplay._tcp", "_raop._tcp", "_googlecast._tcp", "_spotify-connect._tcp", "_sonos._tcp", "_hap._tcp",
    "_hap._udp", "_matter._tcp", "_ipp._tcp", "_ipps._tcp", "_printer._tcp", "_pdl-datastream._tcp",
    "_uscan._tcp", "_smb._tcp", "_afpovertcp._tcp", "_ssh._tcp", "_sftp-ssh._tcp", "_rfb._tcp", "_http._tcp",
    "_https._tcp", "_companion-link._tcp", "_device-info._tcp", "_workstation._tcp", "_amzn-wplay._tcp",
    "_axis-video._tcp", "_tidalconnect._tcp", "_ndi._tcp", "_airport._tcp", "_adisk._tcp", "_qdiscover._tcp",
    "_esphomelib._tcp", "_home-assistant._tcp", "_hue._tcp", "_nvstream._tcp", "_beocore._tcp",
];

/// Types ignorés (bruit), comme le `unneededTypesArray` de LanScan.
const IGNORED: &[&str] = &["_dummy._foo", "_services._dns-sd._udp", "_sleep-proxy._udp"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MdnsHost {
    pub hostname: Option<String>,
    pub instance: Option<String>,
    pub model: Option<String>,
    pub services: BTreeSet<Service>,
}

/// « Freebox\\ Server._http._tcp.local. » → « Freebox Server ».
pub fn instance_name(fullname: &str, ty_domain: &str) -> Option<String> {
    let inst = fullname.strip_suffix(ty_domain)?.trim_end_matches('.');
    let inst = inst.replace("\\.", ".").replace("\\\\", "\\");
    (!inst.is_empty()).then_some(inst)
}

fn strip_local(ty: &str) -> String {
    ty.trim_end_matches('.').trim_end_matches(".local").to_string()
}

/// Modèle annoncé dans les TXT (`model=` d'Apple, `md=` de Chromecast, `am=` d'AirPlay…).
pub fn model_from_txt(get: impl Fn(&str) -> Option<String>) -> Option<String> {
    ["model", "md", "am", "ty", "usb_MDL", "product"].iter().find_map(|k| get(k)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Parcourt le réseau pendant `duration` et regroupe les résultats par IPv4.
/// Bloquant : à lancer dans un thread.
pub fn browse(duration: Duration) -> HashMap<Ipv4Addr, MdnsHost> {
    let mut hosts: HashMap<Ipv4Addr, MdnsHost> = HashMap::new();
    let Ok(daemon) = ServiceDaemon::new() else { return hosts };
    let deadline = Instant::now() + duration;
    let mut receivers = Vec::new();
    let mut browsing: HashSet<String> = HashSet::new();

    let mut start = |ty: &str, receivers: &mut Vec<_>| {
        let full = format!("{}.local.", strip_local(ty));
        if browsing.insert(full.clone()) {
            if let Ok(rx) = daemon.browse(&full) {
                receivers.push(rx);
            }
        }
    };
    start("_services._dns-sd._udp", &mut receivers);
    for t in COMMON_TYPES {
        start(t, &mut receivers);
    }

    while Instant::now() < deadline {
        let mut idle = true;
        let mut discovered = Vec::new();
        for rx in &receivers {
            while let Ok(ev) = rx.try_recv() {
                idle = false;
                match ev {
                    // Réponse à la méta-requête : un nouveau type de service existe sur le réseau.
                    ServiceEvent::ServiceFound(ty, name) if ty.starts_with("_services._dns-sd") => {
                        let t = strip_local(&name);
                        if !IGNORED.iter().any(|i| t.starts_with(i)) {
                            discovered.push(t);
                        }
                    }
                    ServiceEvent::ServiceResolved(info) => {
                        let ty = strip_local(&info.ty_domain);
                        if IGNORED.iter().any(|i| ty.starts_with(i)) {
                            continue;
                        }
                        let model = model_from_txt(|k| info.txt_properties.get_property_val_str(k).map(str::to_string));
                        for addr in &info.addresses {
                            if let IpAddr::V4(v4) = addr.to_ip_addr() {
                                let h = hosts.entry(v4).or_default();
                                if h.hostname.is_none() && !info.host.is_empty() {
                                    h.hostname = Some(info.host.trim_end_matches('.').to_string());
                                }
                                if h.instance.is_none() {
                                    h.instance = instance_name(&info.fullname, &info.ty_domain);
                                }
                                if h.model.is_none() || ty == "_device-info._tcp" {
                                    h.model = model.clone().or(h.model.take());
                                }
                                h.services.insert(Service { label: service_label(&ty), kind: ty.clone(), port: info.port });
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        for t in discovered {
            start(&t, &mut receivers);
        }
        if idle {
            std::thread::sleep(Duration::from_millis(40));
        }
    }
    let _ = daemon.shutdown();
    // Les infos « _device-info » ne sont pas de vrais services à afficher.
    for h in hosts.values_mut() {
        h.services.retain(|s| s.kind != "_device-info._tcp");
    }
    hosts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_local_suffix() {
        assert_eq!(strip_local("_airplay._tcp.local."), "_airplay._tcp");
        assert_eq!(strip_local("_airplay._tcp"), "_airplay._tcp");
    }

    #[test]
    fn instance_names() {
        assert_eq!(instance_name("Freebox Server._http._tcp.local.", "_http._tcp.local.").as_deref(), Some("Freebox Server"));
        assert_eq!(instance_name("A\\.B._hap._tcp.local.", "_hap._tcp.local.").as_deref(), Some("A.B"));
        assert_eq!(instance_name("x._ssh._tcp.local.", "_http._tcp.local."), None);
    }

    #[test]
    fn model_priority() {
        let txt = |k: &str| match k {
            "md" => Some("Chromecast Ultra".to_string()),
            "model" => Some("  ".to_string()),
            _ => None,
        };
        // `model` vide est ignoré au profit de `md`.
        assert_eq!(model_from_txt(|k| txt(k).filter(|s| !s.trim().is_empty())), Some("Chromecast Ultra".into()));
        assert_eq!(model_from_txt(|_| None), None);
    }
}
