//! Inspection d'un appareil (sites web + nom vérifié) : `cargo run -p constellation-core --example inspect <ip> [noms…]`
use constellation_core::web;
#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let ip: std::net::Ipv4Addr = args.next().expect("IP").parse().expect("IP invalide");
    let names: Vec<String> = args.collect();
    let t0 = std::time::Instant::now();
    let (sites, host) = tokio::join!(web::probe_websites(ip), web::verified_host(ip, names));
    println!("nom vérifié : {host:?}  ({} ms)", t0.elapsed().as_millis());
    for s in sites {
        println!("  {} → {}  titre={:?} serveur={:?} statut={}", s.url, web::with_host(&s.url, ip, host.as_deref()), s.title, s.server, s.status);
    }
}
