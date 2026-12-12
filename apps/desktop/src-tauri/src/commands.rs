//! Commandes appelées par l'interface (cf. docs/contract.md).

use constellation_core::groups::{Group, GroupChange};
use constellation_core::iface::{self, Interface};
use constellation_core::model::Device;
use constellation_core::range::IpRange;
use constellation_core::scanner::{self, ScanEvent, ScanPlan};
use constellation_core::store::{self, DeviceStore, Settings};
use serde::Serialize;
use std::collections::HashSet;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

pub struct AppState {
    pub store: Arc<Mutex<DeviceStore>>,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    /// Drapeau d'arrêt du scan en cours (None = aucun scan).
    pub scan: Mutex<Option<Arc<AtomicBool>>>,
}

impl AppState {
    pub fn load(dir: PathBuf) -> Self {
        let settings_path = dir.join("settings.json");
        Self {
            store: Arc::new(Mutex::new(DeviceStore::open(dir.join("devices.json")))),
            settings: Mutex::new(Settings::load(&settings_path)),
            settings_path,
            scan: Mutex::new(None),
        }
    }
}

type Res<T> = Result<T, String>;

// ---------- Réglages ----------

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
pub fn set_settings(state: State<AppState>, mut settings: Settings) -> Res<Settings> {
    settings.live_interval = settings.live_interval.clamp(10, 3600);
    if let Some(r) = settings.custom_range.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
        let parsed: IpRange = r.parse().map_err(|e: constellation_core::range::RangeError| e.to_string())?;
        settings.custom_range = Some(parsed.to_string());
    } else {
        settings.custom_range = None;
    }
    settings.save(&state.settings_path).map_err(|e| e.to_string())?;
    *state.settings.lock().unwrap() = settings.clone();
    Ok(settings)
}

// ---------- Réseau ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkDto {
    interfaces: Vec<Interface>,
    default_interface: Option<String>,
    gateway: Option<Ipv4Addr>,
    /// Plage de l'interface par défaut.
    default_range: Option<String>,
    default_hosts: Option<u32>,
}

#[tauri::command]
pub async fn network_info() -> NetworkDto {
    tauri::async_runtime::spawn_blocking(|| {
        let n = iface::network_info();
        let r = n.default_range();
        NetworkDto {
            default_range: r.map(|r| r.to_string()),
            default_hosts: r.map(|r| r.len()),
            interfaces: n.interfaces,
            default_interface: n.default_interface,
            gateway: n.gateway,
        }
    })
    .await
    .unwrap_or(NetworkDto { interfaces: vec![], default_interface: None, gateway: None, default_range: None, default_hosts: None })
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RangeDto {
    range: String,
    hosts: u32,
}

#[tauri::command]
pub fn check_range(text: String) -> Res<RangeDto> {
    let r: IpRange = text.parse().map_err(|e: constellation_core::range::RangeError| e.to_string())?;
    Ok(RangeDto { range: r.to_string(), hosts: r.len() })
}

// ---------- Appareils ----------

#[tauri::command]
pub fn known_devices(state: State<AppState>) -> Vec<Device> {
    state.store.lock().unwrap().all()
}

#[tauri::command]
pub fn update_device(state: State<AppState>, key: String, custom_name: Option<String>, note: Option<String>) -> Res<Device> {
    let mut s = state.store.lock().unwrap();
    let d = s.set_user_fields(&key, custom_name, note).ok_or("appareil inconnu")?;
    s.save().map_err(|e| e.to_string())?;
    Ok(d)
}

pub fn parse_choice(mode: &str, host: Option<String>) -> Result<store::ParentChoice, String> {
    match (mode, host) {
        ("auto", _) => Ok(store::ParentChoice::Auto),
        ("none", _) => Ok(store::ParentChoice::None),
        ("host", Some(h)) if !h.is_empty() => Ok(store::ParentChoice::Host(h)),
        ("host", _) => Err("hôte manquant".into()),
        (m, _) => Err(format!("mode inconnu : {m}")),
    }
}

/// Détails lus à la demande (clic sur un appareil) pour ne pas ralentir le scan : sites web.
#[tauri::command]
pub async fn inspect_device(app: AppHandle, key: String) -> Res<Device> {
    let state = app.state::<AppState>();
    let (ip, online, names) = {
        let s = state.store.lock().unwrap();
        let d = s.devices.get(&key).ok_or("appareil inconnu")?;
        let names: Vec<String> = [&d.dns_name, &d.mdns_name].iter().filter_map(|n| (*n).clone()).collect();
        (d.ip, d.online, names)
    };
    let Some(ip) = ip.filter(|_| online) else {
        return Ok(state.store.lock().unwrap().devices[&key].clone());
    };
    // Sites web et nom vérifié en parallèle.
    let (sites, host) = tokio::join!(
        constellation_core::web::probe_websites(ip),
        constellation_core::web::verified_host(ip, names)
    );
    let mut s = state.store.lock().unwrap();
    let d = s.set_web(&key, sites, host).ok_or("appareil inconnu")?;
    s.save().map_err(|e| e.to_string())?;
    let _ = app.emit("device", &d);
    Ok(d)
}

/// Change l'icône d'un appareil (nom Lucide), ou revient à l'automatique avec None.
#[tauri::command]
pub fn set_icon(state: State<AppState>, key: String, icon: Option<String>) -> Res<Device> {
    let mut s = state.store.lock().unwrap();
    let d = s.set_icon(&key, icon).ok_or("appareil inconnu")??;
    s.save().map_err(|e| e.to_string())?;
    Ok(d)
}

/// Change la couleur d'un appareil, ou revient à celle de son type avec None.
#[tauri::command]
pub fn set_color(state: State<AppState>, key: String, color: Option<String>) -> Res<Device> {
    let mut s = state.store.lock().unwrap();
    let d = s.set_color(&key, color).ok_or("appareil inconnu")??;
    s.save().map_err(|e| e.to_string())?;
    Ok(d)
}

/// Vide le tableau. `keep_custom` : garde les appareils personnalisés. Renvoie ce qui reste.
#[tauri::command]
pub fn clear_devices(app: AppHandle, state: State<AppState>, keep_custom: bool) -> Res<Vec<Device>> {
    let mut s = state.store.lock().unwrap();
    s.clear(keep_custom);
    s.save().map_err(|e| e.to_string())?;
    let _ = app.emit("groups", s.groups());
    Ok(s.all())
}

/// Range plusieurs appareils sous un hôte (⌘G).
#[tauri::command]
pub fn group_devices(app: AppHandle, state: State<AppState>, host: String, keys: Vec<String>) -> Res<Vec<Device>> {
    let mut s = state.store.lock().unwrap();
    let changed = s.group_under(&host, &keys).ok_or("hôte inconnu")?;
    s.save().map_err(|e| e.to_string())?;
    for d in &changed {
        let _ = app.emit("device", d);
    }
    let _ = app.emit("groups", s.groups());
    Ok(changed)
}

/// Sort des appareils de leur groupe (⇧⌘G).
#[tauri::command]
pub fn ungroup_devices(app: AppHandle, state: State<AppState>, keys: Vec<String>) -> Res<Vec<Device>> {
    let mut s = state.store.lock().unwrap();
    let changed = s.ungroup(&keys);
    s.save().map_err(|e| e.to_string())?;
    for d in &changed {
        let _ = app.emit("device", d);
    }
    let _ = app.emit("groups", s.groups());
    Ok(changed)
}

/// Rattache un appareil à un hôte, le détache, ou revient à l'automatique.
#[tauri::command]
pub fn set_parent(app: AppHandle, state: State<AppState>, key: String, mode: String, host: Option<String>) -> Res<Vec<Device>> {
    let choice = parse_choice(&mode, host)?;
    let mut s = state.store.lock().unwrap();
    let changed = s.set_parent(&key, choice).ok_or("appareil inconnu")?;
    s.save().map_err(|e| e.to_string())?;
    for d in &changed {
        let _ = app.emit("device", d);
    }
    let _ = app.emit("groups", s.groups());
    Ok(changed)
}

#[tauri::command]
pub fn forget_device(app: AppHandle, state: State<AppState>, key: String) -> Res<()> {
    let mut s = state.store.lock().unwrap();
    s.forget(&key);
    for d in s.regroup() {
        let _ = app.emit("device", d);
    }
    for d in s.prune_groups() {
        let _ = app.emit("device", d);
    }
    s.save().map_err(|e| e.to_string())?;
    let _ = app.emit("groups", s.groups());
    Ok(())
}

// ---------- Groupes libres ----------

#[tauri::command]
pub fn known_groups(state: State<AppState>) -> Vec<Group> {
    state.store.lock().unwrap().groups()
}

/// Sauvegarde, puis émet les appareils modifiés et la liste des groupes.
fn publish(app: &AppHandle, s: &DeviceStore, change: &GroupChange) -> Res<()> {
    s.save().map_err(|e| e.to_string())?;
    for d in &change.devices {
        let _ = app.emit("device", d);
    }
    let _ = app.emit("groups", &change.groups);
    Ok(())
}

/// Crée un groupe avec ces appareils (racines seulement).
#[tauri::command]
pub fn create_group(app: AppHandle, state: State<AppState>, name: String, icon: Option<String>, color: Option<String>, keys: Vec<String>) -> Res<GroupChange> {
    let mut s = state.store.lock().unwrap();
    let change = s.create_group(&name, icon, color, &keys)?;
    publish(&app, &s, &change)?;
    Ok(change)
}

#[tauri::command]
pub fn add_to_group(app: AppHandle, state: State<AppState>, id: String, keys: Vec<String>) -> Res<GroupChange> {
    let mut s = state.store.lock().unwrap();
    let change = s.add_to_group(&id, &keys)?;
    publish(&app, &s, &change)?;
    Ok(change)
}

/// Renomme ou restyle un groupe : None = inchangé, chaîne vide = valeur par défaut (icône, couleur).
#[tauri::command]
pub fn update_group(app: AppHandle, state: State<AppState>, id: String, name: Option<String>, icon: Option<String>, color: Option<String>) -> Res<GroupChange> {
    let mut s = state.store.lock().unwrap();
    let change = s.update_group(&id, name, icon, color)?;
    publish(&app, &s, &change)?;
    Ok(change)
}

#[tauri::command]
pub fn delete_group(app: AppHandle, state: State<AppState>, id: String) -> Res<GroupChange> {
    let mut s = state.store.lock().unwrap();
    let change = s.delete_group(&id)?;
    publish(&app, &s, &change)?;
    Ok(change)
}

#[tauri::command]
pub fn open_url(url: String) -> Res<()> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("seules les adresses web sont autorisées".into());
    }
    std::process::Command::new("/usr/bin/open").arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_local_network_settings() -> Res<()> {
    std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_LocalNetwork")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

// ---------- Scan ----------

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ScanState {
    running: bool,
    live: bool,
    range: Option<String>,
}

/// Clés des appareils de la plage qui étaient en ligne mais n'ont pas répondu à ce scan.
pub fn gone_offline(all: &[Device], seen: &HashSet<String>, range: &IpRange) -> Vec<String> {
    all.iter()
        .filter(|d| d.online && !seen.contains(&d.key) && d.ip.is_some_and(|ip| range.contains(ip)))
        .map(|d| d.key.clone())
        .collect()
}

#[tauri::command]
pub fn start_scan(app: AppHandle, state: State<AppState>, range: Option<String>, live: bool) -> Res<String> {
    let range: IpRange = match range.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(r) => r.parse().map_err(|e: constellation_core::range::RangeError| e.to_string())?,
        None => iface::network_info().default_range().ok_or("aucune interface réseau active")?,
    };
    // Un seul scan à la fois : on arrête le précédent.
    let cancel = Arc::new(AtomicBool::new(false));
    if let Some(old) = state.scan.lock().unwrap().replace(cancel.clone()) {
        old.store(true, Ordering::Relaxed);
    }
    let store = state.store.clone();
    let interval = state.settings.lock().unwrap().live_interval;
    let label = range.to_string();
    let _ = app.emit("scan-state", ScanState { running: true, live, range: Some(label.clone()) });

    tauri::async_runtime::spawn(async move {
        loop {
            let net = tauri::async_runtime::spawn_blocking(iface::network_info).await.unwrap_or_else(|_| iface::network_info());
            let plan = ScanPlan::new(range, &net);
            let seen = Arc::new(Mutex::new(HashSet::new()));
            let (app2, store2, seen2) = (app.clone(), store.clone(), seen.clone());
            scanner::run(plan, cancel.clone(), move |ev| match ev {
                ScanEvent::Device { device } => {
                    seen2.lock().unwrap().insert(device.key.clone());
                    let mut s = store2.lock().unwrap();
                    let merged = s.merge(*device, store::now_secs());
                    let _ = app2.emit("device", merged);
                    // Un nouvel hôte ou une nouvelle VM peut changer les regroupements.
                    for d in s.regroup() {
                        let _ = app2.emit("device", d);
                    }
                }
                other => {
                    let _ = app2.emit("scan", other);
                }
            })
            .await;

            let stopped = cancel.load(Ordering::Relaxed);
            {
                let mut s = store.lock().unwrap();
                if !stopped {
                    let seen = seen.lock().unwrap();
                    for key in gone_offline(&s.all(), &seen, &range) {
                        if let Some(d) = s.devices.get_mut(&key) {
                            d.online = false;
                            d.latency_ms = None;
                            let _ = app.emit("device", d.clone());
                        }
                    }
                }
                let _ = s.save();
            }
            if stopped || !live {
                break;
            }
            // Attente du prochain passage, interruptible.
            for _ in 0..interval * 10 {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            if cancel.load(Ordering::Relaxed) {
                break;
            }
        }
        // Ne signale la fin que si aucun autre scan n'a pris la relève.
        let state = app.state::<AppState>();
        let mut current = state.scan.lock().unwrap();
        if current.as_ref().is_some_and(|c| Arc::ptr_eq(c, &cancel)) {
            *current = None;
            let _ = app.emit("scan-state", ScanState { running: false, live: false, range: None });
        }
    });
    Ok(label)
}

#[tauri::command]
pub fn stop_scan(state: State<AppState>) {
    if let Some(c) = state.scan.lock().unwrap().as_ref() {
        c.store(true, Ordering::Relaxed);
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn dev(key: &str, ip: [u8; 4], online: bool) -> Device {
        Device { key: key.into(), ip: Some(Ipv4Addr::from(ip)), online, ..Default::default() }
    }

    #[test]
    fn offline_only_inside_range_and_unseen() {
        let all = vec![
            dev("a", [192, 168, 1, 2], true),  // vu
            dev("b", [192, 168, 1, 3], true),  // pas vu → hors ligne
            dev("c", [192, 168, 1, 4], false), // déjà hors ligne
            dev("d", [10, 0, 0, 1], true),     // hors plage : on ne sait pas
        ];
        let seen: HashSet<String> = ["a".to_string()].into();
        let r: IpRange = "192.168.1.1-192.168.1.254".parse().unwrap();
        assert_eq!(gone_offline(&all, &seen, &r), vec!["b".to_string()]);
    }

    #[test]
    fn parent_choice_from_ui() {
        use constellation_core::store::ParentChoice;
        assert_eq!(parse_choice("auto", None), Ok(ParentChoice::Auto));
        assert_eq!(parse_choice("none", None), Ok(ParentChoice::None));
        assert_eq!(parse_choice("host", Some("k".into())), Ok(ParentChoice::Host("k".into())));
        assert!(parse_choice("host", None).is_err());
        assert!(parse_choice("x", None).is_err());
    }

    #[test]
    fn check_range_reports_errors_in_french() {
        assert_eq!(check_range("192.168.1.0/24".into()).unwrap().hosts, 254);
        assert!(check_range("abc".into()).unwrap_err().contains("invalide"));
    }
}
