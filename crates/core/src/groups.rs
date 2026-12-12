//! Groupes libres : regroupements d'appareils choisis par l'utilisateur
//! (sans hôte), avec un nom, une icône et une couleur.

use crate::model::Device;
use serde::{Deserialize, Serialize};

/// Longueur maximale du nom d'un groupe, en caractères.
const NOM_MAX: usize = 64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub name: String,
    /// Nom d'icône Lucide ; None = icône par défaut.
    pub icon: Option<String>,
    /// Nom de la palette ; None = couleur par défaut.
    pub color: Option<String>,
}

/// Résultat d'une opération sur les groupes : liste complète des groupes après l'opération,
/// appareils modifiés, et clés ignorées (machines hébergées ou inconnues).
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupChange {
    pub groups: Vec<Group>,
    pub devices: Vec<Device>,
    pub ignored: Vec<String>,
}

/// Nom d'icône Lucide : minuscules, chiffres et tirets, 64 caractères au plus.
pub fn valid_icon(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Nom de couleur de la palette : minuscules et tirets, 24 caractères au plus.
pub fn valid_color(name: &str) -> bool {
    !name.is_empty() && name.len() <= 24 && name.chars().all(|c| c.is_ascii_lowercase() || c == '-')
}

/// Nom nettoyé (espaces retirés), refusé s'il est vide ou trop long.
pub fn clean_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("nom de groupe vide".into());
    }
    if n.chars().count() > NOM_MAX {
        return Err("nom de groupe trop long".into());
    }
    Ok(n.to_string())
}

/// Valide une icône optionnelle ; la chaîne vide est refusée ici (voir `update_group`).
pub(crate) fn check_icon(icon: &Option<String>) -> Result<(), String> {
    match icon.as_deref() {
        Some(i) if !valid_icon(i) => Err(format!("icône invalide : {i}")),
        _ => Ok(()),
    }
}

pub(crate) fn check_color(color: &Option<String>) -> Result<(), String> {
    match color.as_deref() {
        Some(c) if !valid_color(c) => Err(format!("couleur invalide : {c}")),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use crate::model::Device;
    use crate::store::DeviceStore;
    use std::net::Ipv4Addr;
    use std::path::PathBuf;

    fn store(keys: &[&str]) -> DeviceStore {
        let mut s = DeviceStore::open(PathBuf::from("/nonexistent/x.json"));
        for (i, k) in keys.iter().enumerate() {
            s.merge(Device { key: (*k).into(), ip: Some(Ipv4Addr::new(192, 168, 1, 10 + i as u8)), online: true, ..Default::default() }, 1);
        }
        s
    }

    fn k(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn cree_un_groupe_avec_ses_membres() {
        let mut s = store(&["a", "b", "c"]);
        let ch = s.create_group("ESP Wi-Fi", None, None, &k(&["a", "b", "c"])).unwrap();
        let id = s.devices["a"].group_id.clone().unwrap();
        assert!(["a", "b", "c"].iter().all(|x| s.devices[*x].group_id.as_deref() == Some(id.as_str())));
        assert_eq!(s.groups().len(), 1);
        assert_eq!(s.groups()[0].name, "ESP Wi-Fi");
        assert!(ch.ignored.is_empty());
        assert!(id.starts_with("g-"));
    }

    #[test]
    fn ignore_les_machines_hebergees() {
        let mut s = store(&["a", "vm"]);
        s.devices.get_mut("vm").unwrap().parent_key = Some("a".into());
        let ch = s.create_group("G", None, None, &k(&["a", "vm"])).unwrap();
        assert_eq!(ch.ignored, k(&["vm"]));
        assert_eq!(s.devices["vm"].group_id, None);
        assert!(s.devices["a"].group_id.is_some());
    }

    #[test]
    fn refuse_si_aucun_appareil_eligible() {
        let mut s = store(&["a", "vm"]);
        s.devices.get_mut("vm").unwrap().parent_key = Some("a".into());
        assert!(s.create_group("G", None, None, &k(&["vm", "absent"])).is_err());
        assert!(s.groups().is_empty());
    }

    #[test]
    fn un_appareil_change_de_groupe() {
        let mut s = store(&["a", "b"]);
        s.create_group("G1", None, None, &k(&["a"])).unwrap();
        s.create_group("G2", None, None, &k(&["b"])).unwrap();
        let g2 = s.devices["b"].group_id.clone().unwrap();
        s.add_to_group(&g2, &k(&["a"])).unwrap();
        assert_eq!(s.devices["a"].group_id.as_deref(), Some(g2.as_str()));
        assert_eq!(s.groups().len(), 1, "G1 est vide : il disparaît");
        assert!(s.add_to_group("g-inconnu", &k(&["a"])).is_err());
    }

    #[test]
    fn nom_icone_couleur_valides() {
        let mut s = store(&["a"]);
        assert!(s.create_group("  ", None, None, &k(&["a"])).is_err());
        assert!(s.create_group("G", Some("Bad Icon".into()), None, &k(&["a"])).is_err());
        assert!(s.create_group("G", None, Some("Red;".into()), &k(&["a"])).is_err());
        assert!(s.create_group(&"x".repeat(200), None, None, &k(&["a"])).is_err());
        assert!(s.create_group(&"x".repeat(65), None, None, &k(&["a"])).is_err());
        assert!(s.groups().is_empty());
        s.create_group(&"x".repeat(64), None, None, &k(&["a"])).expect("64 caractères acceptés");
        s.groups.clear();
        s.devices.get_mut("a").unwrap().group_id = None;
        s.create_group("G", Some("cpu".into()), Some("indigo".into()), &k(&["a"])).unwrap();
        let id = s.devices["a"].group_id.clone().unwrap();
        s.update_group(&id, None, Some("".into()), None).unwrap();
        let g = &s.groups()[0];
        assert_eq!(g.icon, None);
        assert_eq!(g.color.as_deref(), Some("indigo"));
        s.update_group(&id, Some(" Neuf ".into()), None, Some("".into())).unwrap();
        assert_eq!(s.groups()[0].name, "Neuf");
        assert_eq!(s.groups()[0].color, None);
        assert!(s.update_group("g-x", None, None, None).is_err());
    }

    #[test]
    fn supprimer_remet_a_la_racine() {
        let mut s = store(&["a", "b"]);
        s.create_group("G", None, None, &k(&["a", "b"])).unwrap();
        let id = s.devices["a"].group_id.clone().unwrap();
        let ch = s.delete_group(&id).unwrap();
        assert!(s.devices.values().all(|d| d.group_id.is_none() && !d.detached));
        assert_eq!(ch.devices.len(), 2);
        assert!(s.groups().is_empty());
        assert!(s.delete_group(&id).is_err());
    }

    #[test]
    fn degrouper_membre_libre_sans_detacher() {
        let mut s = store(&["a", "b"]);
        s.create_group("G", None, None, &k(&["a", "b"])).unwrap();
        let changed = s.ungroup(&k(&["a"]));
        assert_eq!(s.devices["a"].group_id, None);
        assert!(!s.devices["a"].detached);
        assert!(changed.iter().any(|d| d.key == "a"));
        assert_eq!(s.groups().len(), 1);
    }

    #[test]
    fn degrouper_selection_melangee() {
        let mut s = store(&["h", "vm", "esp"]);
        s.group_under("h", &k(&["vm"])).unwrap();
        s.create_group("G", None, None, &k(&["esp"])).unwrap();
        s.ungroup(&k(&["vm", "esp"]));
        assert!(s.devices["vm"].detached);
        assert!(!s.devices["esp"].detached);
        assert_eq!(s.devices["esp"].group_id, None);
    }

    #[test]
    fn ranger_sous_hote_retire_du_groupe() {
        let mut s = store(&["h", "a", "b"]);
        s.create_group("G", None, None, &k(&["a", "b"])).unwrap();
        s.group_under("h", &k(&["a"])).unwrap();
        assert_eq!(s.devices["a"].group_id, None);
        assert!(s.devices["b"].group_id.is_some());
    }

    #[test]
    fn rescan_garde_le_groupe() {
        let mut s = store(&["a"]);
        s.create_group("G", None, None, &k(&["a"])).unwrap();
        let id = s.devices["a"].group_id.clone();
        let d = s.merge(Device { key: "a".into(), ip: Some(Ipv4Addr::new(192, 168, 1, 10)), online: true, ..Default::default() }, 5);
        assert_eq!(d.group_id, id);
    }

    #[test]
    fn ancien_json_sans_groups() {
        let s = serde_json::from_str::<DeviceStore>(r#"{"devices":{}}"#).unwrap();
        assert!(s.groups().is_empty());
    }

    #[test]
    fn prune_nettoie_les_orphelins() {
        let mut s = store(&["a"]);
        s.devices.get_mut("a").unwrap().group_id = Some("g-x".into());
        let changed = s.prune_groups();
        assert_eq!(changed.len(), 1);
        assert_eq!(s.devices["a"].group_id, None);
    }

    #[test]
    fn vider_garde_les_membres() {
        let mut s = store(&["a", "plain"]);
        s.create_group("G", None, None, &k(&["a"])).unwrap();
        assert_eq!(s.clear(true), 1);
        assert!(s.devices.contains_key("a"));
        assert_eq!(s.groups().len(), 1);
        s.clear(false);
        assert!(s.groups().is_empty());
    }
}
