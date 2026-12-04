//! Regroupement des appareils par machine physique.
//!
//! Règles, de la plus forte à la plus faible :
//! 1. choix manuel de l'utilisateur (rattacher à un hôte, ou « jamais regrouper ») ;
//! 2. même MAC sur plusieurs IP → la plus petite IP est la machine, les autres sont des IP secondaires ;
//! 3. VM d'un hyperviseur → rattachée à l'unique hôte compatible détecté (port d'admin ouvert).
//!    S'il y a plusieurs hôtes possibles, on ne devine pas.
//!
//! Un seul niveau : un hôte ne peut pas être lui-même rattaché.

use crate::model::Device;
use std::collections::HashMap;
use std::net::Ipv4Addr;

/// Clé d'une IP secondaire d'une MAC déjà vue sur une plus petite IP.
pub fn secondary_key(mac: &str, ip: Ipv4Addr) -> String {
    format!("{}@{ip}", mac.to_lowercase())
}

/// Clé stable de l'appareil `ip` sachant toutes les IP de sa MAC dans la table ARP.
pub fn key_for_ip(mac: &str, ip: Ipv4Addr, ips_of_mac: &[Ipv4Addr]) -> String {
    let lowest = ips_of_mac.iter().copied().chain(std::iter::once(ip)).min_by_key(|i| u32::from(*i));
    if lowest == Some(ip) { mac.to_lowercase() } else { secondary_key(mac, ip) }
}

/// Calcule `parent_key` pour chaque appareil. Renvoie les clés dont le parent a changé.
pub fn assign_parents(devices: &mut HashMap<String, Device>) -> Vec<String> {
    use crate::virt::{can_host, hypervisor_for_mac, Hypervisor};

    let is_virtual = |d: &Device| d.mac.as_deref().and_then(hypervisor_for_mac).is_some();
    // Hôtes d'hyperviseur candidats.
    let hosts: Vec<(String, Hypervisor, bool)> = devices
        .values()
        .filter_map(|d| Some((d.key.clone(), Hypervisor::from_label(d.host_of.as_deref()?)?, is_virtual(d))))
        .collect();

    let mut wanted: HashMap<String, Option<String>> = HashMap::new();
    for d in devices.values() {
        let p = if d.detached {
            None
        } else if let Some(m) = d.manual_parent.as_ref().filter(|m| *m != &d.key && devices.contains_key(*m)) {
            Some(m.clone())
        } else if let Some((mac, _)) = d.key.split_once('@') {
            // IP secondaire d'une MAC : rattachée à l'IP principale.
            devices.contains_key(mac).then(|| mac.to_string())
        } else if let Some(vm) = d.hypervisor.as_deref().and_then(Hypervisor::from_label) {
            let compatible: Vec<&(String, Hypervisor, bool)> =
                hosts.iter().filter(|(k, h, _)| k != &d.key && can_host(*h, vm)).collect();
            // Un hôte physique l'emporte sur un hôte virtuel (Proxmox imbriqué).
            let physical: Vec<_> = compatible.iter().filter(|(_, _, virt)| !virt).collect();
            match (physical.len(), compatible.len()) {
                (1, _) => Some(physical[0].0.clone()),
                (0, 1) => Some(compatible[0].0.clone()),
                _ => None,
            }
        } else {
            None
        };
        wanted.insert(d.key.clone(), p);
    }

    // Un seul niveau : si le parent a lui-même un parent, on remonte ; on coupe les cycles.
    let mut resolved: HashMap<String, Option<String>> = HashMap::new();
    let mut keys: Vec<&String> = wanted.keys().collect();
    keys.sort();
    for k in keys {
        let mut p = wanted[k].clone();
        let mut hops = 0;
        while let Some(pk) = p.clone() {
            match wanted.get(&pk).cloned().flatten() {
                Some(gp) if hops < 8 => { p = Some(gp); hops += 1; }
                _ => break,
            }
        }
        if p.as_deref() == Some(k.as_str()) || hops >= 8 {
            p = None;
        }
        resolved.insert(k.clone(), p);
    }
    // Celui qui sert de parent reste à la racine.
    let parents: std::collections::HashSet<String> = resolved.values().flatten().cloned().collect();
    for (k, p) in resolved.iter_mut() {
        if parents.contains(k) {
            *p = None;
        }
    }
    // Un parent qui vient d'être remis à la racine ne doit plus avoir d'enfants « orphelins » de niveau 2.
    let roots: std::collections::HashSet<String> = resolved.iter().filter(|(_, p)| p.is_none()).map(|(k, _)| k.clone()).collect();
    for p in resolved.values_mut() {
        if p.as_ref().is_some_and(|pk| !roots.contains(pk)) {
            *p = None;
        }
    }

    let mut changed = Vec::new();
    for (k, p) in resolved {
        let d = devices.get_mut(&k).unwrap();
        if d.parent_key != p {
            d.parent_key = p;
            changed.push(k);
        }
    }
    changed.sort();
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Device;

    fn dev(key: &str, ip: [u8; 4], mac: &str) -> Device {
        Device { key: key.into(), ip: Some(Ipv4Addr::from(ip)), mac: Some(mac.into()), online: true, ..Default::default() }
    }

    fn map(v: Vec<Device>) -> HashMap<String, Device> {
        v.into_iter().map(|d| (d.key.clone(), d)).collect()
    }

    fn parent(m: &HashMap<String, Device>, k: &str) -> Option<String> {
        m[k].parent_key.clone()
    }

    /// Un labo maison : un hôte Proxmox (Dell, .175) et ses VMs bc:24:11 de .150 à .181.
    fn proxmox_lab() -> HashMap<String, Device> {
        let mut host = dev("6c:2b:59:0a:1b:2c", [192, 168, 1, 175], "6c:2b:59:0a:1b:2c");
        host.host_of = Some("Proxmox".into());
        let mut v = vec![host];
        for (i, last) in [150u8, 160, 161, 177, 180, 181].iter().enumerate() {
            let mac = format!("bc:24:11:00:00:{i:02x}");
            let mut d = dev(&mac, [192, 168, 1, *last], &mac);
            d.hypervisor = Some("Proxmox".into());
            v.push(d);
        }
        v.push(dev("8c:97:ea:11:22:33", [192, 168, 1, 254], "8c:97:ea:11:22:33"));
        map(v)
    }

    #[test]
    fn keys_for_shared_mac() {
        let ips = [Ipv4Addr::new(192, 168, 1, 20), Ipv4Addr::new(192, 168, 1, 9)];
        assert_eq!(key_for_ip("aa:bb:cc:dd:ee:ff", Ipv4Addr::new(192, 168, 1, 9), &ips), "aa:bb:cc:dd:ee:ff");
        assert_eq!(key_for_ip("aa:bb:cc:dd:ee:ff", Ipv4Addr::new(192, 168, 1, 20), &ips), "aa:bb:cc:dd:ee:ff@192.168.1.20");
        assert_eq!(key_for_ip("aa:bb:cc:dd:ee:ff", Ipv4Addr::new(192, 168, 1, 9), &[]), "aa:bb:cc:dd:ee:ff");
        assert_eq!(secondary_key("AA:BB:CC:DD:EE:FF", Ipv4Addr::new(10, 0, 0, 2)), "aa:bb:cc:dd:ee:ff@10.0.0.2");
    }

    #[test]
    fn vms_attach_to_the_single_proxmox_host() {
        let mut m = proxmox_lab();
        let changed = assign_parents(&mut m);
        for k in ["bc:24:11:00:00:00", "bc:24:11:00:00:05"] {
            assert_eq!(parent(&m, k).as_deref(), Some("6c:2b:59:0a:1b:2c"));
        }
        assert_eq!(parent(&m, "6c:2b:59:0a:1b:2c"), None, "l'hôte reste à la racine");
        assert_eq!(parent(&m, "8c:97:ea:11:22:33"), None, "la box n'est pas concernée");
        assert_eq!(changed.len(), 6);
        // Deuxième passage : rien ne change.
        assert!(assign_parents(&mut m).is_empty());
    }

    #[test]
    fn no_guess_with_two_hosts() {
        let mut m = proxmox_lab();
        let mut other = dev("11:11:11:11:11:11", [192, 168, 1, 50], "11:11:11:11:11:11");
        other.host_of = Some("Proxmox".into());
        m.insert(other.key.clone(), other);
        assign_parents(&mut m);
        assert_eq!(parent(&m, "bc:24:11:00:00:00"), None);
    }

    #[test]
    fn prefers_physical_host_over_virtual_one() {
        // Une VM qui expose aussi le port 8006 (Proxmox imbriqué) ne vole pas les VMs.
        let mut m = proxmox_lab();
        m.get_mut("bc:24:11:00:00:04").unwrap().host_of = Some("Proxmox".into());
        assign_parents(&mut m);
        assert_eq!(parent(&m, "bc:24:11:00:00:00").as_deref(), Some("6c:2b:59:0a:1b:2c"));
        assert_eq!(parent(&m, "bc:24:11:00:00:04").as_deref(), Some("6c:2b:59:0a:1b:2c"));
    }

    #[test]
    fn incompatible_hypervisor_is_not_grouped() {
        let mut m = proxmox_lab();
        let mut vmw = dev("00:50:56:00:00:01", [192, 168, 1, 90], "00:50:56:00:00:01");
        vmw.hypervisor = Some("VMware".into());
        m.insert(vmw.key.clone(), vmw);
        assign_parents(&mut m);
        assert_eq!(parent(&m, "00:50:56:00:00:01"), None);
    }

    #[test]
    fn same_mac_secondary_ips_group_under_primary() {
        let mut m = map(vec![
            dev("aa:aa:aa:aa:aa:aa", [192, 168, 1, 10], "aa:aa:aa:aa:aa:aa"),
            dev("aa:aa:aa:aa:aa:aa@192.168.1.11", [192, 168, 1, 11], "aa:aa:aa:aa:aa:aa"),
            dev("aa:aa:aa:aa:aa:aa@192.168.1.12", [192, 168, 1, 12], "aa:aa:aa:aa:aa:aa"),
        ]);
        assign_parents(&mut m);
        assert_eq!(parent(&m, "aa:aa:aa:aa:aa:aa@192.168.1.11").as_deref(), Some("aa:aa:aa:aa:aa:aa"));
        assert_eq!(parent(&m, "aa:aa:aa:aa:aa:aa@192.168.1.12").as_deref(), Some("aa:aa:aa:aa:aa:aa"));
        assert_eq!(parent(&m, "aa:aa:aa:aa:aa:aa"), None);
    }

    #[test]
    fn manual_parent_wins_and_detach_blocks_auto() {
        let mut m = proxmox_lab();
        // Rattacher la box à la main (cas d'un conteneur Docker, etc.).
        m.get_mut("8c:97:ea:11:22:33").unwrap().manual_parent = Some("6c:2b:59:0a:1b:2c".into());
        // Détacher une VM précise.
        m.get_mut("bc:24:11:00:00:01").unwrap().detached = true;
        assign_parents(&mut m);
        assert_eq!(parent(&m, "8c:97:ea:11:22:33").as_deref(), Some("6c:2b:59:0a:1b:2c"));
        assert_eq!(parent(&m, "bc:24:11:00:00:01"), None);
        assert_eq!(parent(&m, "bc:24:11:00:00:02").as_deref(), Some("6c:2b:59:0a:1b:2c"));
    }

    #[test]
    fn manual_parent_to_missing_or_self_is_ignored() {
        let mut m = proxmox_lab();
        m.get_mut("8c:97:ea:11:22:33").unwrap().manual_parent = Some("absent".into());
        m.get_mut("6c:2b:59:0a:1b:2c").unwrap().manual_parent = Some("6c:2b:59:0a:1b:2c".into());
        assign_parents(&mut m);
        assert_eq!(parent(&m, "8c:97:ea:11:22:33"), None);
        assert_eq!(parent(&m, "6c:2b:59:0a:1b:2c"), None);
    }

    #[test]
    fn only_one_level_and_no_cycles() {
        let mut m = map(vec![
            dev("a", [10, 0, 0, 1], "01:00:00:00:00:01"),
            dev("b", [10, 0, 0, 2], "01:00:00:00:00:02"),
            dev("c", [10, 0, 0, 3], "01:00:00:00:00:03"),
        ]);
        m.get_mut("a").unwrap().manual_parent = Some("b".into());
        m.get_mut("b").unwrap().manual_parent = Some("a".into());
        m.get_mut("c").unwrap().manual_parent = Some("a".into());
        assign_parents(&mut m);
        // Personne n'est à la fois parent et enfant.
        for d in m.values() {
            if let Some(p) = &d.parent_key {
                assert!(m[p].parent_key.is_none(), "{} → {p} qui a lui-même un parent", d.key);
                assert_ne!(p, &d.key);
            }
        }
    }

    #[test]
    fn host_offline_still_groups_known_vms() {
        let mut m = proxmox_lab();
        m.get_mut("6c:2b:59:0a:1b:2c").unwrap().online = false;
        assign_parents(&mut m);
        assert_eq!(parent(&m, "bc:24:11:00:00:03").as_deref(), Some("6c:2b:59:0a:1b:2c"));
    }

    // ---------- Scénarios hors Proxmox ----------

    fn host(key: &str, ip: [u8; 4], kind: &str) -> Device {
        let mut d = dev(key, ip, key);
        d.host_of = Some(kind.into());
        d
    }

    fn vm(key: &str, ip: [u8; 4], kind: &str) -> Device {
        let mut d = dev(key, ip, key);
        d.hypervisor = crate::virt::hypervisor_for_mac(key).map(|h| h.label().to_string()).or(Some(kind.into()));
        d
    }

    /// Scénario 1 : serveur VMware ESXi (port 902) dans une PME.
    /// Ses VMs (00:50:56 et 00:0c:29) se rangent sous lui ; la VM VirtualBox d'un portable reste seule ;
    /// l'arrivée d'un 2e ESXi rend la situation ambiguë → plus de regroupement automatique.
    #[test]
    fn scenario_vmware_esxi() {
        let mut m = map(vec![
            host("d0:94:66:00:00:01", [10, 0, 0, 5], "VMware"),
            vm("00:50:56:00:00:0a", [10, 0, 0, 20], "VMware"),
            vm("00:0c:29:00:00:0b", [10, 0, 0, 21], "VMware"),
            vm("08:00:27:00:00:0c", [10, 0, 0, 40], "VirtualBox"),
            dev("3c:07:54:00:00:0d", [10, 0, 0, 50], "3c:07:54:00:00:0d"),
        ]);
        assert_eq!(m["00:50:56:00:00:0a"].hypervisor.as_deref(), Some("VMware"));
        assign_parents(&mut m);
        assert_eq!(parent(&m, "00:50:56:00:00:0a").as_deref(), Some("d0:94:66:00:00:01"));
        assert_eq!(parent(&m, "00:0c:29:00:00:0b").as_deref(), Some("d0:94:66:00:00:01"));
        assert_eq!(parent(&m, "08:00:27:00:00:0c"), None, "VirtualBox ne tourne pas sur ESXi");
        assert_eq!(parent(&m, "3c:07:54:00:00:0d"), None, "machine physique non concernée");

        let second = host("d0:94:66:00:00:02", [10, 0, 0, 6], "VMware");
        m.insert(second.key.clone(), second);
        assign_parents(&mut m);
        assert_eq!(parent(&m, "00:50:56:00:00:0a"), None, "deux ESXi : on ne devine pas");
    }

    /// Scénario 2 : une machine avec plusieurs IP sur la même carte réseau
    /// (alias IP, conteneurs Docker en ipvlan). Les IP secondaires vont sous l'IP principale,
    /// sans mélanger deux machines différentes, même si l'IP principale est hors ligne.
    #[test]
    fn scenario_ip_aliases_on_one_nic() {
        let mac_a = "f4:4d:30:00:00:01";
        let mac_b = "f4:4d:30:00:00:02";
        let ips_a = [Ipv4Addr::new(192, 168, 0, 10), Ipv4Addr::new(192, 168, 0, 11), Ipv4Addr::new(192, 168, 0, 12)];
        let ips_b = [Ipv4Addr::new(192, 168, 0, 20), Ipv4Addr::new(192, 168, 0, 21)];
        let mut v = Vec::new();
        for ip in ips_a {
            v.push(dev(&key_for_ip(mac_a, ip, &ips_a), ip.octets(), mac_a));
        }
        for ip in ips_b {
            v.push(dev(&key_for_ip(mac_b, ip, &ips_b), ip.octets(), mac_b));
        }
        let mut m = map(v);
        m.get_mut(mac_a).unwrap().online = false;
        assign_parents(&mut m);
        assert_eq!(parent(&m, mac_a), None);
        assert_eq!(parent(&m, "f4:4d:30:00:00:01@192.168.0.11").as_deref(), Some(mac_a));
        assert_eq!(parent(&m, "f4:4d:30:00:00:01@192.168.0.12").as_deref(), Some(mac_a));
        assert_eq!(parent(&m, "f4:4d:30:00:00:02@192.168.0.21").as_deref(), Some(mac_b));
        assert_eq!(m.values().filter(|d| d.parent_key.is_none()).count(), 2, "deux machines physiques");
    }

    /// Scénario 3 : NAS Synology avec des conteneurs Docker en macvlan (MAC aléatoires, non reconnaissables).
    /// Rien n'est deviné ; l'utilisateur les rattache à la main. Si le NAS est oublié, ils reviennent à la racine.
    #[test]
    fn scenario_nas_with_macvlan_containers() {
        let nas = "00:11:32:aa:bb:cc";
        let mut m = map(vec![
            dev(nas, [192, 168, 1, 30], nas),
            dev("12:5e:7a:00:00:01", [192, 168, 1, 31], "12:5e:7a:00:00:01"),
            dev("1a:2b:3c:00:00:02", [192, 168, 1, 32], "1a:2b:3c:00:00:02"),
        ]);
        assign_parents(&mut m);
        assert!(m.values().all(|d| d.parent_key.is_none()), "aucune règle automatique ne s'applique");

        for k in ["12:5e:7a:00:00:01", "1a:2b:3c:00:00:02"] {
            m.get_mut(k).unwrap().manual_parent = Some(nas.into());
        }
        assign_parents(&mut m);
        assert_eq!(parent(&m, "12:5e:7a:00:00:01").as_deref(), Some(nas));
        assert_eq!(parent(&m, "1a:2b:3c:00:00:02").as_deref(), Some(nas));

        m.remove(nas);
        assign_parents(&mut m);
        assert!(m.values().all(|d| d.parent_key.is_none()), "hôte oublié : les conteneurs reviennent à la racine");
    }
}
