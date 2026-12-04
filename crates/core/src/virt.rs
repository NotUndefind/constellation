//! Machines virtuelles et hôtes d'hyperviseur.
//!
//! Une VM se reconnaît au préfixe de sa MAC (chaque hyperviseur a le sien) ;
//! un hôte se reconnaît au port de son interface d'administration (8006 pour Proxmox).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hypervisor {
    Proxmox,
    Qemu,
    VMware,
    HyperV,
    VirtualBox,
    Parallels,
    Xen,
    Docker,
}

const ALL: [Hypervisor; 8] = [
    Hypervisor::Proxmox, Hypervisor::Qemu, Hypervisor::VMware, Hypervisor::HyperV,
    Hypervisor::VirtualBox, Hypervisor::Parallels, Hypervisor::Xen, Hypervisor::Docker,
];

impl Hypervisor {
    pub fn label(self) -> &'static str {
        match self {
            Self::Proxmox => "Proxmox",
            Self::Qemu => "QEMU/KVM",
            Self::VMware => "VMware",
            Self::HyperV => "Hyper-V",
            Self::VirtualBox => "VirtualBox",
            Self::Parallels => "Parallels",
            Self::Xen => "Xen",
            Self::Docker => "Docker",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        ALL.into_iter().find(|h| h.label() == label)
    }
}

/// Préfixes MAC attribués aux cartes réseau virtuelles.
const VM_PREFIXES: &[(&str, Hypervisor)] = &[
    ("bc2411", Hypervisor::Proxmox),
    ("525400", Hypervisor::Qemu),
    ("005056", Hypervisor::VMware),
    ("000c29", Hypervisor::VMware),
    ("000569", Hypervisor::VMware),
    ("001c14", Hypervisor::VMware),
    ("00155d", Hypervisor::HyperV),
    ("080027", Hypervisor::VirtualBox),
    ("0a0027", Hypervisor::VirtualBox),
    ("001c42", Hypervisor::Parallels),
    ("00163e", Hypervisor::Xen),
    ("0242", Hypervisor::Docker),
];

/// Hyperviseur d'une VM d'après sa MAC.
pub fn hypervisor_for_mac(mac: &str) -> Option<Hypervisor> {
    let hex: String = mac.chars().filter(|c| c.is_ascii_hexdigit()).collect::<String>().to_lowercase();
    if hex.len() < 6 {
        return None;
    }
    VM_PREFIXES.iter().find(|(p, _)| hex.starts_with(p)).map(|(_, h)| *h)
}

/// Ports d'administration qui trahissent un hôte d'hyperviseur.
pub const HOST_PORTS: &[(u16, Hypervisor)] = &[(8006, Hypervisor::Proxmox), (902, Hypervisor::VMware), (2179, Hypervisor::HyperV)];

/// Type d'hôte d'après les ports ouverts.
pub fn host_for_ports(open: &[u16]) -> Option<Hypervisor> {
    HOST_PORTS.iter().find(|(p, _)| open.contains(p)).map(|(_, h)| *h)
}

/// Un hôte de ce type peut-il héberger une VM de ce type ?
pub fn can_host(host: Hypervisor, vm: Hypervisor) -> bool {
    host == vm || (host == Hypervisor::Proxmox && vm == Hypervisor::Qemu)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_vm_macs() {
        assert_eq!(hypervisor_for_mac("bc:24:11:a1:b2:c3"), Some(Hypervisor::Proxmox));
        assert_eq!(hypervisor_for_mac("52:54:00:12:34:56"), Some(Hypervisor::Qemu));
        assert_eq!(hypervisor_for_mac("00:50:56:aa:bb:cc"), Some(Hypervisor::VMware));
        assert_eq!(hypervisor_for_mac("00:0C:29:AA:BB:CC"), Some(Hypervisor::VMware));
        assert_eq!(hypervisor_for_mac("00:15:5d:01:02:03"), Some(Hypervisor::HyperV));
        assert_eq!(hypervisor_for_mac("08:00:27:01:02:03"), Some(Hypervisor::VirtualBox));
        assert_eq!(hypervisor_for_mac("00:1c:42:01:02:03"), Some(Hypervisor::Parallels));
        assert_eq!(hypervisor_for_mac("00:16:3e:01:02:03"), Some(Hypervisor::Xen));
        assert_eq!(hypervisor_for_mac("02:42:ac:11:00:02"), Some(Hypervisor::Docker));
    }

    #[test]
    fn physical_macs_are_not_vms() {
        assert_eq!(hypervisor_for_mac("6c:2b:59:0a:1b:2c"), None); // Dell
        assert_eq!(hypervisor_for_mac("da:a1:19:00:00:01"), None); // MAC privée d'iPhone
        assert_eq!(hypervisor_for_mac(""), None);
    }

    #[test]
    fn host_detection_by_port() {
        assert_eq!(host_for_ports(&[22, 8006]), Some(Hypervisor::Proxmox));
        assert_eq!(host_for_ports(&[902, 443]), Some(Hypervisor::VMware));
        assert_eq!(host_for_ports(&[22, 80]), None);
        assert!(HOST_PORTS.iter().any(|(p, _)| *p == 8006));
    }

    #[test]
    fn hyperv_host_by_vmconnect_port() {
        assert_eq!(host_for_ports(&[2179]), Some(Hypervisor::HyperV));
        assert!(can_host(Hypervisor::HyperV, hypervisor_for_mac("00:15:5d:00:00:01").unwrap()));
    }

    #[test]
    fn compatibility() {
        assert!(can_host(Hypervisor::Proxmox, Hypervisor::Proxmox));
        // Les vieilles VMs Proxmox ont une MAC QEMU générique.
        assert!(can_host(Hypervisor::Proxmox, Hypervisor::Qemu));
        assert!(!can_host(Hypervisor::Proxmox, Hypervisor::VMware));
        assert!(can_host(Hypervisor::VMware, Hypervisor::VMware));
    }

    #[test]
    fn labels_roundtrip() {
        for h in [Hypervisor::Proxmox, Hypervisor::Qemu, Hypervisor::VMware, Hypervisor::HyperV, Hypervisor::VirtualBox, Hypervisor::Parallels, Hypervisor::Xen, Hypervisor::Docker] {
            assert_eq!(Hypervisor::from_label(h.label()), Some(h));
        }
        assert_eq!(Hypervisor::Proxmox.label(), "Proxmox");
    }
}
