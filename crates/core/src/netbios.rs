//! Nom Windows/Samba d'un appareil via une requête NetBIOS « NBSTAT » (UDP 137).
//! LanScan fait la même chose (`sendSMBPacket:` / `parseSMBReply:` → smbName, smbDomain).

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetbiosInfo {
    pub name: Option<String>,
    pub group: Option<String>,
}

/// Requête NBSTAT pour le nom joker « * ».
pub fn nbstat_query(txid: u16) -> [u8; 50] {
    let mut q = [0u8; 50];
    q[0..2].copy_from_slice(&txid.to_be_bytes());
    // flags 0, 1 question
    q[5] = 1;
    // Nom encodé (32 octets) : « * » suivi de 15 octets nuls, encodage « half-ASCII ».
    q[12] = 0x20;
    let mut raw = [0u8; 16];
    raw[0] = b'*';
    for (i, b) in raw.iter().enumerate() {
        q[13 + i * 2] = b'A' + (b >> 4);
        q[14 + i * 2] = b'A' + (b & 0x0f);
    }
    q[45] = 0; // fin du nom
    q[46..48].copy_from_slice(&0x0021u16.to_be_bytes()); // type NBSTAT
    q[48..50].copy_from_slice(&0x0001u16.to_be_bytes()); // classe IN
    q
}

/// Lit la réponse : nom de la machine (suffixe 0x00, unique) et groupe de travail (0x00, groupe).
pub fn parse_nbstat(buf: &[u8], txid: u16) -> Option<NetbiosInfo> {
    if buf.len() < 57 || buf[0..2] != txid.to_be_bytes() {
        return None;
    }
    // En-tête 12 o + nom encodé (34 o, puisque la réponse le recopie) + type/classe/TTL/len (10 o).
    let mut p = 12;
    // Saute le nom (séquence de labels terminée par 0).
    while p < buf.len() && buf[p] != 0 {
        p += buf[p] as usize + 1;
    }
    p += 1 + 2 + 2 + 4 + 2;
    let count = *buf.get(p)? as usize;
    p += 1;
    let mut info = NetbiosInfo::default();
    for _ in 0..count {
        let entry = buf.get(p..p + 18)?;
        let name = String::from_utf8_lossy(&entry[..15]).trim_end().trim_end_matches('\0').to_string();
        let suffix = entry[15];
        let is_group = entry[16] & 0x80 != 0;
        if suffix == 0x00 && !name.is_empty() {
            if is_group {
                info.group.get_or_insert(name);
            } else {
                info.name.get_or_insert(name);
            }
        }
        p += 18;
    }
    (info.name.is_some() || info.group.is_some()).then_some(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(txid: u16, names: &[(&str, u8, bool)]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&txid.to_be_bytes());
        b.extend_from_slice(&[0x84, 0x00, 0, 0, 0, 1, 0, 0, 0, 0]);
        b.extend_from_slice(&nbstat_query(txid)[12..46]);
        b.extend_from_slice(&[0, 0x21, 0, 1, 0, 0, 0, 0]);
        let len = 1 + names.len() * 18 + 46;
        b.extend_from_slice(&(len as u16).to_be_bytes());
        b.push(names.len() as u8);
        for (n, suf, grp) in names {
            let mut e = [b' '; 18];
            e[..n.len()].copy_from_slice(n.as_bytes());
            e[15] = *suf;
            e[16] = if *grp { 0x84 } else { 0x04 };
            e[17] = 0;
            b.extend_from_slice(&e);
        }
        b.extend_from_slice(&[0u8; 46]);
        b
    }

    #[test]
    fn query_is_well_formed() {
        let q = nbstat_query(0x1234);
        assert_eq!(&q[0..2], &[0x12, 0x34]);
        assert_eq!(q[12], 0x20);
        assert_eq!(&q[13..15], b"CK"); // '*' = 0x2A → 'C','K'
        assert_eq!(&q[15..17], b"AA");
        assert_eq!(&q[46..50], &[0, 0x21, 0, 1]);
    }

    #[test]
    fn parses_name_and_workgroup() {
        let r = reply(7, &[("NAS-SALON", 0x00, false), ("NAS-SALON", 0x20, false), ("WORKGROUP", 0x00, true)]);
        let info = parse_nbstat(&r, 7).unwrap();
        assert_eq!(info.name.as_deref(), Some("NAS-SALON"));
        assert_eq!(info.group.as_deref(), Some("WORKGROUP"));
    }

    #[test]
    fn rejects_wrong_txid_or_short() {
        let r = reply(7, &[("PC", 0x00, false)]);
        assert_eq!(parse_nbstat(&r, 8), None);
        assert_eq!(parse_nbstat(&r[..20], 7), None);
    }
}
