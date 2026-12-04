//! Orchestrateur d'un scan. Même principe que LanScan, mais en parallèle :
//!
//! 1. ping de toute la plage depuis un seul socket ICMP (≈1 s) ;
//! 2. lecture de la table ARP : toute entrée neuve ou rafraîchie = appareil présent,
//!    même s'il ignore le ping ;
//! 3. sonde TCP rapide pour les entrées ARP anciennes (l'appareil est-il encore là ?) ;
//! 4. enrichissement en parallèle : DNS inverse, NetBIOS, Bonjour.
//!
//! Les appareils sont envoyés dès qu'ils sont trouvés, puis mis à jour quand on en sait plus.

use crate::arp::{self, ArpEntry};
use crate::iface::NetworkInfo;
use crate::mdns::{self, MdnsHost};
use crate::model::{key_for, Device};
use crate::oui::{is_random_mac, OuiDb};
use crate::probe;
use crate::range::IpRange;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ScanEvent {
    #[serde(rename_all = "camelCase")]
    Started { range: String, total: u32 },
    #[serde(rename_all = "camelCase")]
    Phase { label: String, progress: f32 },
    /// Appareil trouvé ou mis à jour (sans les champs utilisateur : la couche app les fusionne).
    Device { device: Box<Device> },
    #[serde(rename_all = "camelCase")]
    Finished { online: usize, duration_ms: u64, cancelled: bool },
    /// macOS refuse l'accès au réseau local à l'app (Réglages > Confidentialité > Réseau local).
    LocalNetworkDenied,
}

#[derive(Debug, Clone)]
pub struct ScanPlan {
    pub range: IpRange,
    pub gateway: Option<Ipv4Addr>,
    /// Adresses de ce Mac, avec la MAC de l'interface si connue.
    pub own: Vec<(Ipv4Addr, Option<String>)>,
    /// Les cibles sont-elles sur un sous-réseau local (ARP disponible) ?
    pub on_link: bool,
}

impl ScanPlan {
    pub fn new(range: IpRange, net: &NetworkInfo) -> Self {
        let own = net.interfaces.iter().map(|i| (i.ip, own_mac(&i.name))).collect();
        let on_link = net.interface_for(range.start).is_some() && net.interface_for(range.end).is_some();
        Self { range, gateway: net.gateway, own, on_link }
    }
}

/// MAC de l'interface (lue dans `ifconfig`, la seule source sans droits).
pub fn own_mac(iface: &str) -> Option<String> {
    let out = std::process::Command::new("/sbin/ifconfig").arg(iface).output().ok()?;
    parse_ifconfig_ether(&String::from_utf8_lossy(&out.stdout))
}

pub fn parse_ifconfig_ether(s: &str) -> Option<String> {
    s.lines().find_map(|l| l.trim().strip_prefix("ether ")).map(|m| m.trim().to_lowercase())
}

/// Monte la limite de fichiers ouverts (256 par défaut sur macOS) pour les sondes parallèles.
pub fn raise_fd_limit() {
    #[cfg(unix)]
    unsafe {
        let mut rl = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut rl) == 0 && rl.rlim_cur < 4096 {
            rl.rlim_cur = rl.rlim_max.min(4096);
            libc::setrlimit(libc::RLIMIT_NOFILE, &rl);
        }
    }
}

/// Entrées ARP de la plage apparues ou rafraîchies pendant le scan.
pub fn fresh_arp(before: &HashMap<Ipv4Addr, ArpEntry>, after: &HashMap<Ipv4Addr, ArpEntry>, range: &IpRange) -> HashSet<Ipv4Addr> {
    after
        .values()
        .filter(|e| range.contains(e.ip))
        .filter(|e| match before.get(&e.ip) {
            None => true,
            Some(b) => b.expire != e.expire || b.mac != e.mac,
        })
        .map(|e| e.ip)
        .collect()
}

/// MAC → toutes ses IP dans la table ARP (une machine peut en avoir plusieurs).
pub fn ips_by_mac(arp: &HashMap<Ipv4Addr, ArpEntry>) -> HashMap<String, Vec<Ipv4Addr>> {
    let mut m: HashMap<String, Vec<Ipv4Addr>> = HashMap::new();
    for e in arp.values() {
        m.entry(e.mac.clone()).or_default().push(e.ip);
    }
    for v in m.values_mut() {
        v.sort_by_key(|i| u32::from(*i));
    }
    m
}

pub fn base_device(ip: Ipv4Addr, mac: Option<&str>, plan: &ScanPlan, latency: Option<Duration>) -> Device {
    base_device_with(ip, mac, plan, latency, &[])
}

/// Comme `base_device`, en connaissant les autres IP de la même MAC.
pub fn base_device_with(ip: Ipv4Addr, mac: Option<&str>, plan: &ScanPlan, latency: Option<Duration>, ips_of_mac: &[Ipv4Addr]) -> Device {
    let own_mac = plan.own.iter().find(|(o, _)| *o == ip).map(|(_, m)| m.clone());
    let is_self = own_mac.is_some();
    let mac = mac.map(str::to_string).or(own_mac.flatten());
    let mut d = Device {
        key: key_for(mac.as_deref(), Some(ip)),
        ip: Some(ip),
        vendor: mac.as_deref().and_then(|m| OuiDb::global().vendor(m)),
        random_mac: mac.as_deref().is_some_and(is_random_mac),
        mac,
        online: true,
        latency_ms: latency.map(|l| (l.as_secs_f64() * 10_000.0).round() / 10.0).or(is_self.then_some(0.0)),
        is_gateway: plan.gateway == Some(ip),
        is_self,
        ..Default::default()
    };
    if let Some(m) = d.mac.as_deref() {
        d.key = crate::group::key_for_ip(m, ip, ips_of_mac);
        d.hypervisor = crate::virt::hypervisor_for_mac(m).map(|h| h.label().to_string());
    }
    d.finalize();
    d
}

/// Applique les infos d'enrichissement ; renvoie vrai si quelque chose a changé.
pub fn enrich(d: &mut Device, dns: Option<&String>, nb: Option<&crate::netbios::NetbiosInfo>, md: Option<&MdnsHost>) -> bool {
    let before = d.clone();
    if let Some(n) = dns {
        d.dns_name = Some(n.clone());
    }
    if let Some(nb) = nb {
        d.netbios_name = nb.name.clone().or(d.netbios_name.take());
        d.netbios_group = nb.group.clone().or(d.netbios_group.take());
    }
    if let Some(m) = md {
        d.mdns_name = m.hostname.clone().or(d.mdns_name.take());
        d.mdns_instance = m.instance.clone().or(d.mdns_instance.take());
        d.model = m.model.clone().or(d.model.take());
        d.services = m.services.iter().cloned().collect();
    }
    d.finalize();
    *d != before
}

pub async fn run<F>(plan: ScanPlan, cancel: Arc<AtomicBool>, emit: F) -> Vec<Device>
where
    F: Fn(ScanEvent) + Send + Sync + 'static,
{
    raise_fd_limit();
    let t0 = Instant::now();
    let total = plan.range.len();
    emit(ScanEvent::Started { range: plan.range.to_string(), total });
    let stop = || cancel.load(Ordering::Relaxed);

    // Bonjour écoute pendant tout le scan, dans son propre thread.
    let (md_tx, md_rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = md_tx.send(mdns::browse(Duration::from_millis(3500)));
    });

    // 1. Ping de toute la plage.
    emit(ScanEvent::Phase { label: "Ping de la plage".into(), progress: 0.05 });
    let arp_before = arp::table_by_ip();
    let targets: Vec<Ipv4Addr> = plan.range.iter().collect();
    let ping = {
        let t = targets.clone();
        tokio::task::spawn_blocking(move || crate::icmp::sweep(&t, 2, Duration::from_millis(300), Duration::from_millis(700)))
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default()
    };
    if ping.looks_blocked() {
        emit(ScanEvent::LocalNetworkDenied);
    }
    let ping = ping.replies;
    let arp_after = arp::table_by_ip();

    // 2. Présence : ping OK, ARP frais ou ce Mac.
    let mut alive: HashSet<Ipv4Addr> = ping.keys().copied().collect();
    alive.extend(fresh_arp(&arp_before, &arp_after, &plan.range));
    alive.extend(plan.own.iter().map(|(ip, _)| *ip).filter(|ip| plan.range.contains(*ip)));

    let mut devices: HashMap<Ipv4Addr, Device> = HashMap::new();
    let by_mac = ips_by_mac(&arp_after);
    let publish = |devices: &mut HashMap<Ipv4Addr, Device>, ips: &mut dyn Iterator<Item = Ipv4Addr>| {
        for ip in ips {
            let mac = arp_after.get(&ip).map(|e| e.mac.as_str());
            let same = mac.and_then(|m| by_mac.get(m)).map(Vec::as_slice).unwrap_or(&[]);
            let d = base_device_with(ip, mac, &plan, ping.get(&ip).copied(), same);
            emit(ScanEvent::Device { device: Box::new(d.clone()) });
            devices.insert(ip, d);
        }
    };
    publish(&mut devices, &mut alive.clone().into_iter());
    if stop() {
        return finish(devices, t0, true, &emit);
    }

    // 3. Sonde TCP : entrées ARP anciennes, ou toute la plage si elle n'est pas locale.
    emit(ScanEvent::Phase { label: "Recherche des appareils discrets".into(), progress: 0.4 });
    let to_check: Vec<Ipv4Addr> = if plan.on_link {
        arp_after.keys().copied().filter(|ip| plan.range.contains(*ip) && !alive.contains(ip)).collect()
    } else {
        targets.iter().copied().filter(|ip| !alive.contains(ip)).collect()
    };
    let tcp_ok = probe::tcp_sweep(to_check, Duration::from_millis(700), 64).await;
    alive.extend(&tcp_ok);
    publish(&mut devices, &mut tcp_ok.into_iter());
    if stop() {
        return finish(devices, t0, true, &emit);
    }

    // 4. Hôtes d'hyperviseur : port d'administration ouvert (8006 pour Proxmox…).
    {
        let ports: Vec<u16> = crate::virt::HOST_PORTS.iter().map(|(p, _)| *p).collect();
        let mut set = tokio::task::JoinSet::new();
        for ip in devices.keys().copied() {
            let ports = ports.clone();
            set.spawn(async move { (ip, probe::open_ports(ip, &ports, Duration::from_millis(600)).await) });
        }
        while let Some(Ok((ip, open))) = set.join_next().await {
            if let (Some(h), Some(d)) = (crate::virt::host_for_ports(&open), devices.get_mut(&ip)) {
                d.host_of = Some(h.label().to_string());
                d.finalize();
                emit(ScanEvent::Device { device: Box::new(d.clone()) });
            }
        }
    }

    // 5. Noms : DNS inverse + NetBIOS en parallèle, puis Bonjour.
    emit(ScanEvent::Phase { label: "Identification des noms".into(), progress: 0.65 });
    let ips: Vec<Ipv4Addr> = devices.keys().copied().collect();
    let dns_job = {
        let ips = ips.clone();
        async move {
            let mut set = tokio::task::JoinSet::new();
            for ip in ips {
                set.spawn(async move { (ip, probe::reverse_dns(ip, Duration::from_millis(1500)).await) });
            }
            let mut m = HashMap::new();
            while let Some(r) = set.join_next().await {
                if let Ok((ip, Some(n))) = r {
                    m.insert(ip, n);
                }
            }
            m
        }
    };
    let (dns, nb) = tokio::join!(dns_job, probe::netbios_sweep(&ips, Duration::from_millis(1200)));
    for (ip, d) in devices.iter_mut() {
        if enrich(d, dns.get(ip), nb.get(ip), None) {
            emit(ScanEvent::Device { device: Box::new(d.clone()) });
        }
    }

    emit(ScanEvent::Phase { label: "Écoute Bonjour".into(), progress: 0.85 });
    let md = md_rx.await.unwrap_or_default();
    for (ip, host) in md.iter().filter(|(ip, _)| plan.range.contains(**ip)) {
        // Un appareil qui s'annonce en Bonjour est forcément là.
        let d = devices.entry(*ip).or_insert_with(|| base_device(*ip, arp::table_by_ip().get(ip).map(|e| e.mac.as_str()), &plan, None));
        if enrich(d, dns.get(ip), nb.get(ip), Some(host)) {
            emit(ScanEvent::Device { device: Box::new(d.clone()) });
        }
    }
    finish(devices, t0, stop(), &emit)
}

fn finish<F: Fn(ScanEvent)>(devices: HashMap<Ipv4Addr, Device>, t0: Instant, cancelled: bool, emit: &F) -> Vec<Device> {
    let mut v: Vec<Device> = devices.into_values().collect();
    v.sort_by_key(|d| d.ip.map(u32::from).unwrap_or(0));
    emit(ScanEvent::Finished { online: v.len(), duration_ms: t0.elapsed().as_millis() as u64, cancelled });
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(ip: [u8; 4], mac: &str, expire: i32) -> (Ipv4Addr, ArpEntry) {
        let ip = Ipv4Addr::from(ip);
        (ip, ArpEntry { ip, mac: mac.into(), expire })
    }

    fn plan() -> ScanPlan {
        ScanPlan {
            range: "192.168.1.1-192.168.1.254".parse().unwrap(),
            gateway: Some(Ipv4Addr::new(192, 168, 1, 1)),
            own: vec![(Ipv4Addr::new(192, 168, 1, 20), Some("aa:aa:aa:aa:aa:aa".into()))],
            on_link: true,
        }
    }

    #[test]
    fn fresh_arp_detects_new_and_refreshed_entries() {
        let before: HashMap<_, _> = [entry([192, 168, 1, 5], "11:11:11:11:11:11", 100), entry([192, 168, 1, 6], "22:22:22:22:22:22", 100)].into();
        let after: HashMap<_, _> = [
            entry([192, 168, 1, 5], "11:11:11:11:11:11", 100), // inchangée : pas une preuve
            entry([192, 168, 1, 6], "22:22:22:22:22:22", 300), // rafraîchie
            entry([192, 168, 1, 7], "33:33:33:33:33:33", 300), // nouvelle
            entry([10, 0, 0, 7], "44:44:44:44:44:44", 300),    // hors plage
        ]
        .into();
        let f = fresh_arp(&before, &after, &plan().range);
        let mut v: Vec<_> = f.into_iter().collect();
        v.sort();
        assert_eq!(v, vec![Ipv4Addr::new(192, 168, 1, 6), Ipv4Addr::new(192, 168, 1, 7)]);
    }

    #[test]
    fn base_device_flags() {
        let p = plan();
        let gw = base_device(Ipv4Addr::new(192, 168, 1, 1), Some("3c:07:54:00:00:01"), &p, Some(Duration::from_micros(2345)));
        assert!(gw.is_gateway);
        assert_eq!(gw.vendor.as_deref(), Some("Apple"));
        assert_eq!(gw.latency_ms, Some(2.3));
        assert_eq!(gw.key, "3c:07:54:00:00:01");
        let me = base_device(Ipv4Addr::new(192, 168, 1, 20), None, &p, None);
        assert!(me.is_self);
        assert_eq!(me.mac.as_deref(), Some("aa:aa:aa:aa:aa:aa"));
        assert_eq!(me.name, "Ce Mac");
        let anon = base_device(Ipv4Addr::new(192, 168, 1, 50), None, &p, None);
        assert_eq!(anon.key, "ip:192.168.1.50");
    }

    #[test]
    fn base_device_detects_vm_and_shared_mac() {
        let p = plan();
        let ips = [Ipv4Addr::new(192, 168, 1, 150), Ipv4Addr::new(192, 168, 1, 151)];
        let vm = base_device_with(Ipv4Addr::new(192, 168, 1, 151), Some("bc:24:11:00:00:01"), &p, None, &ips);
        assert_eq!(vm.hypervisor.as_deref(), Some("Proxmox"));
        assert_eq!(vm.key, "bc:24:11:00:00:01@192.168.1.151");
        assert_eq!(vm.kind, crate::model::DeviceKind::VirtualMachine);
        let first = base_device_with(Ipv4Addr::new(192, 168, 1, 150), Some("bc:24:11:00:00:01"), &p, None, &ips);
        assert_eq!(first.key, "bc:24:11:00:00:01");
    }

    #[test]
    fn macs_to_ips_groups_arp_entries() {
        let after: HashMap<_, _> = [
            entry([192, 168, 1, 5], "aa:aa:aa:aa:aa:aa", 1),
            entry([192, 168, 1, 6], "aa:aa:aa:aa:aa:aa", 1),
            entry([192, 168, 1, 7], "bb:bb:bb:bb:bb:bb", 1),
        ].into();
        let m = ips_by_mac(&after);
        assert_eq!(m["aa:aa:aa:aa:aa:aa"].len(), 2);
        assert_eq!(m["bb:bb:bb:bb:bb:bb"].len(), 1);
    }

    #[test]
    fn enrich_reports_changes() {
        let p = plan();
        let mut d = base_device(Ipv4Addr::new(192, 168, 1, 50), Some("da:00:00:00:00:01"), &p, None);
        assert!(d.random_mac);
        assert!(!enrich(&mut d, None, None, None));
        let n = "iphone.home".to_string();
        assert!(enrich(&mut d, Some(&n), None, None));
        assert_eq!(d.name, "iphone");
        assert_eq!(d.kind, crate::model::DeviceKind::Phone);
    }

    #[test]
    fn parses_ether() {
        let s = "en0: flags=8863<UP>\n\tether 3c:07:54:AB:CD:EF\n\tinet 192.168.1.20";
        assert_eq!(parse_ifconfig_ether(s).as_deref(), Some("3c:07:54:ab:cd:ef"));
        assert_eq!(parse_ifconfig_ether("lo0: flags"), None);
    }
}
