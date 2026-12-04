//! Scan en ligne de commande : `cargo run -p constellation-core --example scan [plage]`

use constellation_core::{iface, range::IpRange, scanner};
use std::sync::{atomic::AtomicBool, Arc};

#[tokio::main]
async fn main() {
    let net = iface::network_info();
    let range: IpRange = match std::env::args().nth(1) {
        Some(s) => s.parse().expect("plage invalide"),
        None => net.default_range().expect("aucune interface"),
    };
    println!("Interface {:?} · passerelle {:?} · plage {range}", net.default_interface, net.gateway);
    let plan = scanner::ScanPlan::new(range, &net);
    let devices = scanner::run(plan, Arc::new(AtomicBool::new(false)), |e| {
        if let scanner::ScanEvent::Phase { label, .. } = &e { eprintln!("… {label}"); }
        if let scanner::ScanEvent::Finished { online, duration_ms, .. } = &e { eprintln!("✓ {online} appareils en {duration_ms} ms"); }
    })
    .await;
    for d in devices {
        println!(
            "{:<15} {:<17} {:<22} {:<16} {:>7} {}",
            d.ip.map(|i| i.to_string()).unwrap_or_default(),
            d.mac.unwrap_or_default(),
            d.name.chars().take(22).collect::<String>(),
            d.kind_label,
            d.latency_ms.map(|l| format!("{l} ms")).unwrap_or_default(),
            d.services.iter().map(|s| s.label.as_str()).collect::<Vec<_>>().join(", ")
        );
    }
}
