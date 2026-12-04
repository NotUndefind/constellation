//! Mémoire des appareils connus et réglages, en JSON dans
//! `~/Library/Application Support/Constellation/`.
//! Équivalent du `globalDevicesDict` de LanScan (noms et commentaires par MAC).

use crate::model::Device;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub fn data_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join("Library/Application Support/Constellation")
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(tmp, path)
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

// ---------- Appareils connus ----------

/// Rattachement choisi par l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParentChoice {
    /// Regroupement automatique.
    Auto,
    /// Jamais regroupé.
    None,
    /// Rattaché à cet hôte.
    Host(String),
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct DeviceStore {
    #[serde(default)]
    pub devices: BTreeMap<String, Device>,
    #[serde(skip)]
    path: PathBuf,
}

impl DeviceStore {
    pub fn open(path: PathBuf) -> Self {
        let mut s: DeviceStore = read_json(&path);
        s.path = path;
        for d in s.devices.values_mut() {
            d.online = false;
            d.latency_ms = None;
        }
        s
    }

    pub fn save(&self) -> std::io::Result<()> {
        write_atomic(&self.path, &serde_json::to_vec_pretty(self)?)
    }

    /// Fusionne un appareil vu à l'instant : garde le nom perso, la note et la 1re apparition,
    /// et complète les infos absentes de ce scan avec celles déjà connues.
    pub fn merge(&mut self, mut seen: Device, now: u64) -> Device {
        // Un appareil d'abord vu sans MAC (clé ip:) puis avec : on migre l'entrée.
        if let Some(ip) = seen.ip {
            let ip_key = format!("ip:{ip}");
            if seen.key != ip_key {
                if let Some(old) = self.devices.remove(&ip_key) {
                    self.devices.entry(seen.key.clone()).or_insert(old);
                }
            }
        }
        if let Some(old) = self.devices.get(&seen.key) {
            seen.custom_name = old.custom_name.clone();
            seen.note = old.note.clone();
            seen.first_seen = if old.first_seen > 0 { old.first_seen } else { now };
            macro_rules! keep { ($($f:ident),*) => { $( if seen.$f.is_none() { seen.$f = old.$f.clone(); } )* } }
            keep!(vendor, dns_name, mdns_name, mdns_instance, netbios_name, netbios_group, model, host_of, hypervisor, manual_parent, parent_key);
            seen.detached = old.detached;
            if seen.services.is_empty() {
                seen.services = old.services.clone();
            }
        } else {
            seen.first_seen = now;
        }
        if seen.online {
            seen.last_seen = now;
        } else if let Some(old) = self.devices.get(&seen.key) {
            seen.last_seen = old.last_seen;
        }
        seen.finalize();
        self.devices.insert(seen.key.clone(), seen.clone());
        seen
    }

    pub fn set_user_fields(&mut self, key: &str, custom_name: Option<String>, note: Option<String>) -> Option<Device> {
        let clean = |s: Option<String>| s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let d = self.devices.get_mut(key)?;
        d.custom_name = clean(custom_name);
        d.note = clean(note);
        d.finalize();
        Some(d.clone())
    }

    /// Recalcule les rattachements ; renvoie les appareils dont le parent a changé.
    pub fn regroup(&mut self) -> Vec<Device> {
        let mut map: std::collections::HashMap<String, Device> = self.devices.iter().map(|(k, d)| (k.clone(), d.clone())).collect();
        let changed = crate::group::assign_parents(&mut map);
        changed
            .into_iter()
            .filter_map(|k| {
                let d = self.devices.get_mut(&k)?;
                d.parent_key = map[&k].parent_key.clone();
                Some(d.clone())
            })
            .collect()
    }

    /// Choix manuel du rattachement. Renvoie l'appareil et tous ceux qui ont changé, ou None s'il est inconnu.
    pub fn set_parent(&mut self, key: &str, choice: ParentChoice) -> Option<Vec<Device>> {
        let d = self.devices.get_mut(key)?;
        match choice {
            ParentChoice::Auto => { d.manual_parent = None; d.detached = false; }
            ParentChoice::None => { d.manual_parent = None; d.detached = true; }
            ParentChoice::Host(h) => { d.manual_parent = Some(h); d.detached = false; }
        }
        let mut changed = self.regroup();
        if !changed.iter().any(|c| c.key == key) {
            changed.push(self.devices[key].clone());
        }
        Some(changed)
    }

    pub fn forget(&mut self, key: &str) -> bool {
        self.devices.remove(key).is_some()
    }

    pub fn mark_all_offline(&mut self) {
        for d in self.devices.values_mut() {
            d.online = false;
            d.latency_ms = None;
        }
    }

    pub fn all(&self) -> Vec<Device> {
        self.devices.values().cloned().collect()
    }
}

// ---------- Réglages ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// "system" | "light" | "dark"
    pub theme: String,
    /// Plage choisie par l'utilisateur (None = plage de l'interface).
    pub custom_range: Option<String>,
    /// Intervalle du scan continu, en secondes.
    pub live_interval: u64,
    /// Afficher les appareils connus mais absents.
    pub show_offline: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: "system".into(), custom_range: None, live_interval: 30, show_offline: true }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        let mut s: Settings = read_json(path);
        s.live_interval = s.live_interval.clamp(10, 3600);
        s
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        write_atomic(path, &serde_json::to_vec_pretty(self)?)
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn seen(key: &str, online: bool) -> Device {
        Device { key: key.into(), ip: Some(Ipv4Addr::new(192, 168, 1, 9)), online, ..Default::default() }
    }

    #[test]
    fn keeps_user_fields_and_first_seen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("devices.json");
        let mut s = DeviceStore::open(path.clone());
        let mut d = seen("aa:bb", true);
        d.vendor = Some("Apple".into());
        s.merge(d, 100);
        s.set_user_fields("aa:bb", Some(" Salon ".into()), Some("TV du salon".into()));
        s.save().unwrap();

        let mut s2 = DeviceStore::open(path);
        assert!(!s2.devices["aa:bb"].online, "au démarrage, rien n'est en ligne");
        let d2 = s2.merge(seen("aa:bb", true), 200);
        assert_eq!(d2.name, "Salon");
        assert_eq!(d2.note.as_deref(), Some("TV du salon"));
        assert_eq!(d2.vendor.as_deref(), Some("Apple"), "info complétée depuis la mémoire");
        assert_eq!(d2.first_seen, 100);
        assert_eq!(d2.last_seen, 200);
    }

    #[test]
    fn offline_keeps_last_seen() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        s.merge(seen("k", true), 10);
        let d = s.merge(seen("k", false), 50);
        assert_eq!(d.last_seen, 10);
    }

    #[test]
    fn migrates_ip_key_to_mac_key() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        s.merge(seen("ip:192.168.1.9", true), 10);
        s.set_user_fields("ip:192.168.1.9", Some("Imprimante".into()), None);
        let d = s.merge(seen("11:22:33:44:55:66", true), 20);
        assert_eq!(d.name, "Imprimante");
        assert!(!s.devices.contains_key("ip:192.168.1.9"));
    }

    #[test]
    fn empty_user_fields_are_cleared() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        s.merge(seen("k", true), 1);
        let d = s.set_user_fields("k", Some("   ".into()), None).unwrap();
        assert_eq!(d.custom_name, None);
        assert!(s.set_user_fields("absent", None, None).is_none());
    }

    fn vm(key: &str, ip: u8) -> Device {
        Device { key: key.into(), ip: Some(Ipv4Addr::new(192, 168, 1, ip)), mac: Some(key.into()), hypervisor: Some("Proxmox".into()), online: true, ..Default::default() }
    }

    #[test]
    fn regroup_after_merge_returns_changed_devices() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        s.merge(vm("bc:24:11:00:00:01", 150), 1);
        s.merge(vm("bc:24:11:00:00:02", 151), 1);
        assert!(s.regroup().is_empty(), "pas d'hôte connu : rien à regrouper");
        let host = Device { key: "6c:2b:59:0a:1b:2c".into(), ip: Some(Ipv4Addr::new(192, 168, 1, 175)), host_of: Some("Proxmox".into()), online: true, ..Default::default() };
        s.merge(host, 2);
        let changed = s.regroup();
        assert_eq!(changed.len(), 2);
        assert!(changed.iter().all(|d| d.parent_key.as_deref() == Some("6c:2b:59:0a:1b:2c")));
    }

    #[test]
    fn host_flag_survives_a_scan_without_probe() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        let mut h = seen("host", true);
        h.host_of = Some("Proxmox".into());
        s.merge(h, 1);
        let d = s.merge(seen("host", true), 2);
        assert_eq!(d.host_of.as_deref(), Some("Proxmox"));
    }

    #[test]
    fn manual_parent_and_detach() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        s.merge(seen("a", true), 1);
        s.merge(seen("b", true), 1);
        let changed = s.set_parent("b", ParentChoice::Host("a".into())).unwrap();
        assert_eq!(changed.iter().find(|d| d.key == "b").unwrap().parent_key.as_deref(), Some("a"));
        // Reste après un nouveau scan.
        s.merge(seen("b", true), 2);
        assert_eq!(s.devices["b"].parent_key.as_deref(), Some("a"));
        s.set_parent("b", ParentChoice::None).unwrap();
        assert!(s.devices["b"].detached);
        assert_eq!(s.devices["b"].parent_key, None);
        s.set_parent("b", ParentChoice::Auto).unwrap();
        assert!(!s.devices["b"].detached);
        assert_eq!(s.devices["b"].manual_parent, None);
        assert!(s.set_parent("absent", ParentChoice::Auto).is_none());
    }

    #[test]
    fn settings_roundtrip_and_clamp() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        assert_eq!(Settings::load(&p), Settings::default());
        let s = Settings { live_interval: 2, custom_range: Some("10.0.0.1-20".into()), ..Default::default() };
        s.save(&p).unwrap();
        let l = Settings::load(&p);
        assert_eq!(l.live_interval, 10);
        assert_eq!(l.custom_range.as_deref(), Some("10.0.0.1-20"));
    }
}
