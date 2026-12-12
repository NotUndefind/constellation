//! Mémoire des appareils connus et réglages, en JSON dans
//! `~/Library/Application Support/Constellation/`.
//! Équivalent du `globalDevicesDict` de LanScan (noms et commentaires par MAC).

use crate::groups::{self, Group, GroupChange};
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
    #[serde(default)]
    pub groups: BTreeMap<String, Group>,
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
        s.prune_groups();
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
            seen.custom_icon = old.custom_icon.clone();
            seen.custom_color = old.custom_color.clone();
            seen.group_id = old.group_id.clone();
            seen.first_seen = if old.first_seen > 0 { old.first_seen } else { now };
            macro_rules! keep { ($($f:ident),*) => { $( if seen.$f.is_none() { seen.$f = old.$f.clone(); } )* } }
            keep!(vendor, dns_name, mdns_name, mdns_instance, netbios_name, netbios_group, model, host_of, hypervisor, manual_parent, parent_key, web_host);
            seen.detached = old.detached;
            if seen.services.is_empty() {
                seen.services = old.services.clone();
            }
            if seen.websites.is_empty() {
                seen.websites = old.websites.clone();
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

    /// Icône personnalisée (nom Lucide) ; None = icône automatique selon le type.
    /// Renvoie None si l'appareil est inconnu, Some(Err) si le nom est invalide.
    pub fn set_icon(&mut self, key: &str, icon: Option<String>) -> Option<Result<Device, String>> {
        let d = self.devices.get_mut(key)?;
        if let Some(name) = icon.as_deref() {
            if !groups::valid_icon(name) {
                return Some(Err(format!("nom d'icône invalide : {name}")));
            }
        }
        d.custom_icon = icon;
        Some(Ok(d.clone()))
    }

    /// Couleur personnalisée (nom de la palette) ; None = couleur du type.
    pub fn set_color(&mut self, key: &str, color: Option<String>) -> Option<Result<Device, String>> {
        let d = self.devices.get_mut(key)?;
        if let Some(c) = color.as_deref() {
            if !groups::valid_color(c) {
                return Some(Err(format!("couleur invalide : {c}")));
            }
        }
        d.custom_color = color;
        Some(Ok(d.clone()))
    }

    /// Résultat d'une inspection à la demande (clic sur l'appareil) : remplace les sites web connus.
    pub fn set_websites(&mut self, key: &str, sites: Vec<crate::web::WebSite>) -> Option<Device> {
        self.set_web(key, sites, None)
    }

    /// Sites web + nom vérifié à utiliser dans leurs liens.
    pub fn set_web(&mut self, key: &str, sites: Vec<crate::web::WebSite>, host: Option<String>) -> Option<Device> {
        let d = self.devices.get_mut(key)?;
        d.websites = sites;
        if host.is_some() {
            d.web_host = host;
        }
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
        let mut touched = vec![key.to_string()];
        match choice {
            ParentChoice::Auto => { d.manual_parent = None; d.detached = false; }
            ParentChoice::None => { d.manual_parent = None; d.detached = true; }
            // Un placement manuel sous une machine = quitter le groupe libre.
            ParentChoice::Host(h) => { d.manual_parent = Some(h); d.detached = false; d.group_id = None; }
        }
        touched.extend(self.regroup().into_iter().map(|d| d.key));
        touched.extend(self.prune_groups().into_iter().map(|d| d.key));
        Some(self.current(touched))
    }

    /// Range plusieurs appareils sous `host` (choix manuel). L'hôte redevient une racine.
    /// Renvoie None si l'hôte est inconnu.
    pub fn group_under(&mut self, host: &str, keys: &[String]) -> Option<Vec<Device>> {
        let h = self.devices.get_mut(host)?;
        h.manual_parent = None;
        h.detached = false;
        let mut touched = vec![host.to_string()];
        for k in keys.iter().filter(|k| k.as_str() != host) {
            if let Some(d) = self.devices.get_mut(k) {
                d.manual_parent = Some(host.to_string());
                d.detached = false;
                if d.group_id.take().is_some() {
                    touched.push(k.clone());
                }
            }
        }
        touched.extend(self.regroup().into_iter().map(|d| d.key));
        touched.extend(self.prune_groups().into_iter().map(|d| d.key));
        Some(self.current(touched))
    }

    /// Sort ces appareils de leur groupe et empêche le regroupement automatique.
    pub fn ungroup(&mut self, keys: &[String]) -> Vec<Device> {
        let mut touched = Vec::new();
        for k in keys {
            if let Some(d) = self.devices.get_mut(k) {
                if d.parent_key.is_some() {
                    d.manual_parent = None;
                    d.detached = true;
                } else if d.group_id.take().is_some() {
                    touched.push(k.clone());
                }
            }
        }
        touched.extend(self.regroup().into_iter().map(|d| d.key));
        touched.extend(self.prune_groups().into_iter().map(|d| d.key));
        self.current(touched)
    }

    /// Vide la liste. Avec `keep_custom`, garde les appareils personnalisés (nom, description, icône,
    /// couleur, rattachement manuel) et les hôtes de groupes manuels. Renvoie le nombre d'appareils retirés.
    pub fn clear(&mut self, keep_custom: bool) -> usize {
        let before = self.devices.len();
        if keep_custom {
            let hosts: std::collections::HashSet<String> = self.devices.values().filter_map(|d| d.manual_parent.clone()).collect();
            self.devices.retain(|k, d| {
                d.custom_name.is_some() || d.note.is_some() || d.custom_icon.is_some() || d.custom_color.is_some()
                    || d.manual_parent.is_some() || d.detached || d.group_id.is_some() || hosts.contains(k)
            });
        } else {
            self.devices.clear();
            self.groups.clear();
        }
        self.mark_all_offline();
        self.regroup();
        self.prune_groups();
        before - self.devices.len()
    }

    /// Appareils actuels pour ces clés, sans doublon ni clé inconnue.
    fn current(&self, keys: Vec<String>) -> Vec<Device> {
        let mut seen = std::collections::HashSet::new();
        keys.into_iter().filter(|k| seen.insert(k.clone())).filter_map(|k| self.devices.get(&k).cloned()).collect()
    }

    // ---------- Groupes libres ----------

    /// Groupes triés par nom (insensible à la casse).
    pub fn groups(&self) -> Vec<Group> {
        let mut v: Vec<Group> = self.groups.values().cloned().collect();
        v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
        v
    }

    fn new_group_id(&self) -> String {
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        (0u32..).map(|n| format!("g-{ms}-{n}")).find(|id| !self.groups.contains_key(id)).expect("id libre")
    }

    /// Met ces appareils dans le groupe `id` (qui doit exister). Seuls les appareils racine sont admis.
    fn assign_group(&mut self, id: &str, keys: &[String]) -> Result<GroupChange, String> {
        let (ok, ignored): (Vec<&String>, Vec<&String>) =
            keys.iter().partition(|k| self.devices.get(*k).is_some_and(|d| d.parent_key.is_none()));
        if ok.is_empty() {
            return Err("aucun appareil à la racine : les machines hébergées suivent leur hôte".into());
        }
        let mut touched = Vec::new();
        for k in ok {
            let d = self.devices.get_mut(k).expect("clé vérifiée");
            if d.group_id.as_deref() != Some(id) {
                d.group_id = Some(id.to_string());
                touched.push(k.clone());
            }
        }
        touched.extend(self.prune_groups().into_iter().map(|d| d.key));
        Ok(GroupChange { groups: self.groups(), devices: self.current(touched), ignored: ignored.into_iter().cloned().collect() })
    }

    pub fn create_group(&mut self, name: &str, icon: Option<String>, color: Option<String>, keys: &[String]) -> Result<GroupChange, String> {
        let name = groups::clean_name(name)?;
        groups::check_icon(&icon)?;
        groups::check_color(&color)?;
        let id = self.new_group_id();
        let backup = self.groups.clone();
        self.groups.insert(id.clone(), Group { id: id.clone(), name, icon, color });
        match self.assign_group(&id, keys) {
            Ok(ch) => Ok(ch),
            Err(e) => {
                self.groups = backup;
                Err(e)
            }
        }
    }

    pub fn add_to_group(&mut self, id: &str, keys: &[String]) -> Result<GroupChange, String> {
        if !self.groups.contains_key(id) {
            return Err("groupe inconnu".into());
        }
        self.assign_group(id, keys)
    }

    /// None = inchangé ; Some("") = remettre par défaut (null) pour icon/color.
    pub fn update_group(&mut self, id: &str, name: Option<String>, icon: Option<String>, color: Option<String>) -> Result<GroupChange, String> {
        if !self.groups.contains_key(id) {
            return Err("groupe inconnu".into());
        }
        let name = name.map(|n| groups::clean_name(&n)).transpose()?;
        let reset = |v: Option<String>| v.map(|s| if s.is_empty() { None } else { Some(s) });
        let (icon, color) = (reset(icon), reset(color));
        groups::check_icon(&icon.clone().flatten())?;
        groups::check_color(&color.clone().flatten())?;
        let g = self.groups.get_mut(id).expect("groupe vérifié");
        if let Some(n) = name {
            g.name = n;
        }
        if let Some(i) = icon {
            g.icon = i;
        }
        if let Some(c) = color {
            g.color = c;
        }
        Ok(GroupChange { groups: self.groups(), ..Default::default() })
    }

    /// Supprime le groupe ; ses membres reviennent à la racine (sans être détachés).
    pub fn delete_group(&mut self, id: &str) -> Result<GroupChange, String> {
        if self.groups.remove(id).is_none() {
            return Err("groupe inconnu".into());
        }
        let touched: Vec<String> = self.prune_groups().into_iter().map(|d| d.key).collect();
        Ok(GroupChange { groups: self.groups(), devices: self.current(touched), ignored: Vec::new() })
    }

    /// Efface les group_id qui pointent vers un groupe inexistant et supprime les groupes sans membre.
    /// Renvoie les appareils modifiés.
    pub fn prune_groups(&mut self) -> Vec<Device> {
        let mut changed = Vec::new();
        for d in self.devices.values_mut() {
            if d.group_id.as_ref().is_some_and(|g| !self.groups.contains_key(g)) {
                d.group_id = None;
                changed.push(d.clone());
            }
        }
        let used: std::collections::HashSet<&String> = self.devices.values().filter_map(|d| d.group_id.as_ref()).collect();
        self.groups.retain(|id, _| used.contains(id));
        changed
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
    fn group_several_devices_under_a_host() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        for k in ["nas", "c1", "c2", "c3"] {
            s.merge(seen(k, true), 1);
        }
        // c3 était déjà rattaché ailleurs à la main ; le NAS lui-même avait un rattachement manuel.
        s.set_parent("c3", ParentChoice::Host("c1".into()));
        s.set_parent("nas", ParentChoice::Host("c2".into()));
        let changed = s.group_under("nas", &["c1".into(), "c2".into(), "c3".into(), "nas".into()]).unwrap();
        for k in ["c1", "c2", "c3"] {
            assert_eq!(s.devices[k].parent_key.as_deref(), Some("nas"), "{k}");
        }
        assert_eq!(s.devices["nas"].parent_key, None, "l'hôte redevient racine");
        assert_eq!(s.devices["nas"].manual_parent, None);
        assert!(changed.iter().any(|d| d.key == "nas"));
        assert!(s.group_under("absent", &["c1".into()]).is_none());
    }

    #[test]
    fn set_parent_host_leaves_the_free_group() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        for k in ["h", "a"] {
            s.merge(seen(k, true), 1);
        }
        let ch = s.create_group("ESP", None, None, &["a".to_string()]).unwrap();
        let id = ch.groups[0].id.clone();
        assert_eq!(s.devices["a"].group_id.as_deref(), Some(id.as_str()));
        let changed = s.set_parent("a", ParentChoice::Host("h".into())).unwrap();
        assert_eq!(s.devices["a"].group_id, None);
        assert_eq!(s.devices["a"].parent_key.as_deref(), Some("h"));
        assert!(changed.iter().any(|d| d.key == "a" && d.group_id.is_none()));
        assert!(s.groups().iter().all(|g| g.id != id), "le groupe vidé est supprimé");
    }

    #[test]
    fn ungroup_detaches_devices() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        for k in ["h", "a", "b"] {
            s.merge(seen(k, true), 1);
        }
        s.group_under("h", &["a".into(), "b".into()]).unwrap();
        let changed = s.ungroup(&["a".into(), "absent".into()]);
        assert_eq!(s.devices["a"].parent_key, None);
        assert!(s.devices["a"].detached);
        assert_eq!(s.devices["b"].parent_key.as_deref(), Some("h"));
        assert_eq!(changed.len(), 1);
    }

    #[test]
    fn custom_color_is_kept_and_validated() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        s.merge(seen("k", true), 1);
        assert_eq!(s.set_color("k", Some("indigo".into())).unwrap().unwrap().custom_color.as_deref(), Some("indigo"));
        assert_eq!(s.merge(seen("k", true), 2).custom_color.as_deref(), Some("indigo"), "garde la couleur au scan suivant");
        for bad in ["Indigo", "red;x", "", "url(x)", &"a".repeat(25)] {
            assert!(s.set_color("k", Some(bad.to_string())).unwrap().is_err(), "{bad} devrait être refusé");
        }
        assert_eq!(s.set_color("k", None).unwrap().unwrap().custom_color, None);
        assert!(s.set_color("absent", None).is_none());
    }

    #[test]
    fn websites_survive_a_scan_that_missed_them() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        let mut d = seen("k", true);
        d.websites = vec![crate::web::WebSite { url: "http://192.168.1.9".into(), port: 80, https: false, title: Some("Box".into()), server: None, status: 200, link: String::new(), role: String::new() }];
        s.merge(d, 1);
        let again = s.merge(seen("k", true), 2);
        assert_eq!(again.websites.len(), 1);
        assert_eq!(again.web_url.as_deref(), Some("http://192.168.1.9"));
    }

    #[test]
    fn set_websites_after_inspection() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        s.merge(seen("k", true), 1);
        let site = crate::web::WebSite { url: "http://192.168.1.9:3000".into(), port: 3000, https: false, title: Some("Dokploy".into()), server: None, status: 200, link: String::new(), role: String::new() };
        let d = s.set_websites("k", vec![site]).unwrap();
        assert_eq!(d.web_url.as_deref(), Some("http://192.168.1.9:3000"));
        assert_eq!(d.name, "Dokploy");
        // Une inspection qui ne trouve plus rien vide la liste (c'est l'état réel).
        assert!(s.set_websites("k", vec![]).unwrap().websites.is_empty());
        assert!(s.set_websites("absent", vec![]).is_none());
    }

    #[test]
    fn clear_keeps_customised_devices_on_request() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        for k in ["plain", "named", "noted", "icon", "color", "grouped", "host"] {
            s.merge(seen(k, true), 1);
        }
        s.set_user_fields("named", Some("NAS".into()), None);
        s.set_user_fields("noted", None, Some("à garder".into()));
        s.set_icon("icon", Some("tv".into()));
        s.set_color("color", Some("pink".into()));
        s.group_under("host", &["grouped".into()]);
        let removed = s.clear(true);
        assert_eq!(removed, 1, "seul l'appareil sans personnalisation part");
        assert!(!s.devices.contains_key("plain"));
        assert!(s.devices.contains_key("host"), "l'hôte d'un groupe manuel est gardé");
        assert!(s.devices.values().all(|d| !d.online), "tout repart hors ligne jusqu'au prochain scan");
        assert_eq!(s.clear(false), 6);
        assert!(s.devices.is_empty());
    }

    #[test]
    fn custom_icon_is_kept_and_validated() {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        s.merge(seen("k", true), 1);
        let d = s.set_icon("k", Some("gamepad-2".into())).unwrap().unwrap();
        assert_eq!(d.custom_icon.as_deref(), Some("gamepad-2"));
        // Reste après un nouveau scan.
        assert_eq!(s.merge(seen("k", true), 2).custom_icon.as_deref(), Some("gamepad-2"));
        // Noms refusés : majuscules, espaces, chemins, trop longs.
        for bad in ["Router", "a b", "../x", "<svg>", &"x".repeat(65)] {
            assert!(s.set_icon("k", Some(bad.to_string())).unwrap().is_err(), "{bad} devrait être refusé");
        }
        // None = revenir à l'icône automatique.
        assert_eq!(s.set_icon("k", None).unwrap().unwrap().custom_icon, None);
        assert!(s.set_icon("absent", None).is_none());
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
