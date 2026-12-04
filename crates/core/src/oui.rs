//! Fabricant d'un appareil à partir des 3 premiers octets de son adresse MAC (OUI).
//! Données : registre public IEEE MA-L (script/make_oui.py).

use std::collections::HashMap;
use std::sync::OnceLock;

static DATA: &str = include_str!("../data/oui.tsv");

/// Préfixes en hexa majuscule : 6 (MA-L), 7 (MA-M) ou 9 (MA-S) chiffres.
pub struct OuiDb {
    map: HashMap<&'static str, &'static str>,
}

impl OuiDb {
    pub fn parse(tsv: &'static str) -> Self {
        let mut map = HashMap::with_capacity(48_000);
        for line in tsv.lines() {
            let Some((hex, name)) = line.split_once('\t') else { continue };
            map.insert(hex, name);
        }
        Self { map }
    }

    pub fn global() -> &'static OuiDb {
        static DB: OnceLock<OuiDb> = OnceLock::new();
        DB.get_or_init(|| OuiDb::parse(DATA))
    }

    /// Nom court du fabricant, ou None si inconnu. Le préfixe le plus long l'emporte
    /// (les blocs « IEEE Registration Authority » sont revendus par tranches MA-M / MA-S).
    pub fn vendor(&self, mac: &str) -> Option<String> {
        let hex: String = mac.chars().filter(|c| c.is_ascii_hexdigit()).collect::<String>().to_uppercase();
        if hex.len() < 6 {
            return None;
        }
        [9, 7, 6]
            .iter()
            .filter(|&&n| hex.len() >= n)
            .find_map(|&n| self.map.get(&hex[..n]))
            .filter(|n| !n.starts_with("IEEE Registration"))
            .map(|n| short_vendor(n))
    }
}

fn hex_prefix(hex: &str) -> Option<[u8; 3]> {
    if hex.len() != 6 {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([b(0)?, b(2)?, b(4)?])
}

fn mac_prefix(mac: &str) -> Option<[u8; 3]> {
    let hex: String = mac.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if hex.len() < 6 {
        return None;
    }
    hex_prefix(&hex[..6])
}

/// Vrai si la MAC est « administrée localement » (adresse privée/aléatoire des iPhone, Android…).
pub fn is_random_mac(mac: &str) -> bool {
    mac_prefix(mac).is_some_and(|p| p[0] & 0b10 != 0)
}

/// « Apple, Inc. » → « Apple », « Synology Incorporated » → « Synology ».
pub fn short_vendor(name: &str) -> String {
    // Mots juridiques ou génériques retirés en fin de nom, quelle que soit la ponctuation
    // (« CO.,LTD. », « Co., Ltd », « S.A. »…).
    const TAIL: &[&str] = &[
        "inc", "incorporated", "ltd", "co", "corporation", "corp", "gmbh", "sa", "sas", "s.a", "llc", "limited",
        "technologies", "technology", "electronics", "international", "(shanghai)", "ag", "bv", "b.v", "srl", "s.r.l", "solutions", "systems", "server", "innovation", "co.,ltd", "pte",
    ];
    let mut s = name.trim().to_string();
    loop {
        let trimmed = s.trim_end_matches([' ', ',', '.']).to_string();
        let cut = trimmed.rfind([' ', ',', '.']).map(|i| i + 1).unwrap_or(0);
        let last = trimmed[cut..].to_lowercase();
        // On garde toujours au moins un mot.
        if cut == 0 || !TAIL.contains(&last.as_str()) {
            s = trimmed;
            break;
        }
        s = trimmed[..cut].to_string();
    }
    // Majuscules du registre : « SAMSUNG ELECTRONICS » → « Samsung Electronics »,
    // mais on garde les sigles courts ou composés (« TP-LINK », « HP », « LG »).
    if s.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase()) {
        s = s
            .split(' ')
            .map(|w| {
                if w.len() <= 4 || w.contains('-') || w.chars().any(|c| c.is_ascii_digit()) {
                    return w.to_string();
                }
                let mut c = w.chars();
                c.next().map(|f| f.to_string() + &c.as_str().to_lowercase()).unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" ");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_up_known_vendor_any_mac_format() {
        let db = OuiDb::global();
        assert_eq!(db.vendor("3c:07:54:aa:bb:cc").as_deref(), Some("Apple"));
        assert_eq!(db.vendor("3C-07-54-AA-BB-CC").as_deref(), Some("Apple"));
        assert_eq!(db.vendor("0011.32ab.cdef").as_deref(), Some("Synology"));
    }

    #[test]
    fn unknown_or_garbage() {
        let db = OuiDb::global();
        assert_eq!(db.vendor("zz"), None);
        assert_eq!(db.vendor("02:00:00:00:00:01"), None);
    }

    #[test]
    fn longest_prefix_wins_over_ieee_blocks() {
        let db = OuiDb::global();
        assert_eq!(db.vendor("6c:93:08:d1:23:45").as_deref(), Some("Annapurna labs"));
        // Bloc revendu mais tranche inconnue : on ne montre pas « IEEE Registration Authority ».
        assert!(db.vendor("6c:93:08:f1:23:45").map_or(true, |v| !v.starts_with("IEEE")));
    }

    #[test]
    fn random_mac() {
        assert!(is_random_mac("da:a1:19:00:00:01"));
        assert!(!is_random_mac("3c:07:54:aa:bb:cc"));
    }

    #[test]
    fn shortens_names() {
        assert_eq!(short_vendor("Apple, Inc."), "Apple");
        assert_eq!(short_vendor("Synology Incorporated"), "Synology");
        assert_eq!(short_vendor("Freebox SAS"), "Freebox");
        assert_eq!(short_vendor("SAMSUNG ELECTRONICS"), "Samsung");
        assert_eq!(short_vendor("HUAWEI DEVICE CO., LTD"), "Huawei Device");
        assert_eq!(short_vendor("TP-LINK TECHNOLOGIES CO.,LTD."), "TP-LINK");
        assert_eq!(short_vendor("Sonos, Inc."), "Sonos");
        assert_eq!(short_vendor("Proxmox Server Solutions GmbH"), "Proxmox");
        assert_eq!(short_vendor("TP-Link Systems Inc"), "TP-Link");
        assert_eq!(short_vendor("Reolink Innovation Limited"), "Reolink");
        assert_eq!(short_vendor("Raspberry Pi Trading Ltd"), "Raspberry Pi Trading");
    }
}
