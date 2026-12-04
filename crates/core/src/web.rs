//! Sites web des appareils : ports web ouverts, titre de la page, logiciel serveur.
//!
//! Méthode standard : on teste les ports web courants, puis on lit la page d'accueil
//! (en acceptant les certificats auto-signés, très fréquents sur un réseau local).

use serde::{Deserialize, Serialize};

/// Ports web testés : standards, puis ports par défaut des applications auto-hébergées courantes.
/// (port, https ?) — le protocole est un premier essai, l'autre est tenté en cas d'échec.
pub const WEB_PORTS: &[(u16, bool)] = &[
    // Standards et administration
    (80, false), (443, true), (8080, false), (8443, true), (81, false), (8000, false), (8081, false), (8888, false),
    (10000, true), (8006, true), (9090, true), (8090, false), (3000, false), (3001, false), (3002, false),
    // NAS, conteneurs, supervision
    (5000, false), (5001, true), (9000, false), (9443, true), (19999, false), (8200, false), (8384, false),
    // Domotique, automatisation
    (8123, false), (1880, false), (5678, false),
    // Médias et documents
    (8096, false), (8920, true), (32400, false), (2283, false), (4533, false), (6875, false), (8989, false), (7878, false),
    (9696, false), (8686, false), (5055, false),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub struct WebSite {
    pub url: String,
    pub port: u16,
    pub https: bool,
    /// Titre de la page (<title>), ex. « Proxmox Virtual Environment ».
    pub title: Option<String>,
    /// En-tête Server, ex. « nginx ».
    pub server: Option<String>,
    pub status: u16,
    /// Adresse à ouvrir : avec le nom DNS de l'appareil s'il est fiable, sinon l'IP.
    #[serde(default)]
    pub link: String,
    /// « primary » (le lien à ouvrir), « other » (autre service utile) ou « hidden » (doublon, erreur, page par défaut).
    #[serde(default)]
    pub role: String,
}

/// Adresse de base d'un service web : le port par défaut n'est pas écrit.
pub fn base_url(ip: std::net::Ipv4Addr, port: u16, https: bool) -> String {
    let scheme = if https { "https" } else { "http" };
    if (https && port == 443) || (!https && port == 80) { format!("{scheme}://{ip}") } else { format!("{scheme}://{ip}:{port}") }
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|e| *e <= 10) else { out.push('&'); rest = &rest[1..]; continue };
        let ent = &rest[1..end];
        let ch = match ent {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''),
            "nbsp" => Some(' '), "eacute" => Some('é'), "egrave" => Some('è'), "agrave" => Some('à'), "ccedil" => Some('ç'),
            _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => { out.push(c); rest = &rest[end + 1..]; }
            None => { out.push('&'); rest = &rest[1..]; }
        }
    }
    out.push_str(rest);
    out
}

/// Titre de la page : contenu de <title>, entités HTML courantes décodées, espaces normalisés.
pub fn parse_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let open = lower.find("<title")?;
    let start = open + lower[open..].find('>')? + 1;
    let end = start + lower[start..].find("</title")?;
    let text = decode_entities(&html[start..end]);
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        return None;
    }
    Some(clean.chars().take(120).collect())
}

/// Remplace l'IP par le nom dans l'hôte de l'adresse (et seulement là).
pub fn with_host(url: &str, ip: std::net::Ipv4Addr, host: Option<&str>) -> String {
    let Some(host) = host else { return url.to_string() };
    let ip = ip.to_string();
    for scheme in ["http://", "https://"] {
        if let Some(rest) = url.strip_prefix(scheme) {
            if let Some(after) = rest.strip_prefix(ip.as_str()) {
                if after.is_empty() || after.starts_with(':') || after.starts_with('/') {
                    return format!("{scheme}{host}{after}");
                }
            }
        }
    }
    url.to_string()
}

/// Premier nom qui renvoie bien vers cette IP (vérification aller-retour, sinon le lien serait faux).
pub fn pick_host(ip: std::net::Ipv4Addr, candidates: &[&str], resolve: impl Fn(&str) -> Vec<std::net::Ipv4Addr>) -> Option<String> {
    candidates
        .iter()
        .map(|c| c.trim().trim_end_matches('.'))
        .filter(|c| !c.is_empty() && c.parse::<std::net::Ipv4Addr>().is_err())
        .find(|c| resolve(c).contains(&ip))
        .map(str::to_string)
}

/// Résolution réelle d'un nom (DNS de la box, ou Bonjour pour les noms en .local), avec délai max.
pub async fn resolve_v4(name: String, timeout: std::time::Duration) -> Vec<std::net::Ipv4Addr> {
    let job = tokio::task::spawn_blocking(move || {
        dns_lookup::lookup_host(&name)
            .map(|it| it.filter_map(|a| match a { std::net::IpAddr::V4(v) => Some(v), _ => None }).collect::<Vec<_>>())
            .unwrap_or_default()
    });
    tokio::time::timeout(timeout, job).await.ok().and_then(Result::ok).unwrap_or_default()
}

/// Nom vérifié de l'appareil pour ses liens web, parmi ses noms DNS et Bonjour.
pub async fn verified_host(ip: std::net::Ipv4Addr, candidates: Vec<String>) -> Option<String> {
    let mut resolved = std::collections::HashMap::new();
    for c in &candidates {
        let name = c.trim().trim_end_matches('.').to_string();
        if name.is_empty() || name.parse::<std::net::Ipv4Addr>().is_ok() {
            continue;
        }
        resolved.insert(name.clone(), resolve_v4(name, std::time::Duration::from_millis(1500)).await);
    }
    let refs: Vec<&str> = candidates.iter().map(String::as_str).collect();
    pick_host(ip, &refs, |n| resolved.get(n).cloned().unwrap_or_default())
}

/// Taille maximale lue d'une page (le titre est toujours au début).
const MAX_BODY: usize = 128 * 1024;

fn client(timeout: std::time::Duration) -> Option<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(timeout)
        .connect_timeout(timeout)
        // Réseau local : certificats auto-signés partout (Proxmox, NAS, box…).
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .redirect(reqwest::redirect::Policy::limited(4))
        .user_agent(concat!("Constellation/", env!("CARGO_PKG_VERSION"), " (LAN scanner)"))
        .build()
        .ok()
}

async fn try_fetch(c: &reqwest::Client, ip: std::net::Ipv4Addr, port: u16, https: bool) -> Option<WebSite> {
    let url = base_url(ip, port, https);
    let mut resp = c.get(&url).send().await.ok()?;
    let status = resp.status().as_u16();
    let server = resp.headers().get(reqwest::header::SERVER).and_then(|v| v.to_str().ok()).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let mut body = Vec::new();
    while body.len() < MAX_BODY {
        match resp.chunk().await {
            Ok(Some(chunk)) => body.extend_from_slice(&chunk),
            _ => break,
        }
    }
    let title = parse_title(&String::from_utf8_lossy(&body));
    Some(WebSite { link: url.clone(), url, port, https, title, server, status, role: String::new() })
}

/// Lit la page d'accueil d'un service web. Si le protocole annoncé échoue, on tente l'autre
/// (un port « HTTPS » qui parle en HTTP, ou l'inverse, arrive souvent).
pub async fn fetch_site(ip: std::net::Ipv4Addr, port: u16, https: bool, timeout: std::time::Duration) -> Option<WebSite> {
    let c = client(timeout)?;
    match try_fetch(&c, ip, port, https).await {
        Some(s) => Some(s),
        None => try_fetch(&c, ip, port, !https).await.map(fix_https_port),
    }
}

/// Un serveur qui répond « plain HTTP request was sent to HTTPS port » est en HTTPS
/// (la poignée TLS a échoué, souvent faute de nom de domaine) : on l'enregistre comme tel, sans faux titre.
pub fn fix_https_port(mut s: WebSite) -> WebSite {
    let plain_to_tls = s.title.as_deref().is_some_and(|t| t.to_lowercase().contains("plain http request was sent to https"));
    if plain_to_tls && !s.https {
        if let Some(ip) = s.url.strip_prefix("http://").and_then(|r| r.split(':').next()).and_then(|h| h.parse().ok()) {
            s.url = base_url(ip, s.port, true);
            s.link = s.url.clone();
        }
        s.https = true;
        s.title = None;
    }
    s
}

/// Teste ces ports puis lit la page de chaque port ouvert, en parallèle. Résultat trié par port.
pub async fn probe_websites_on(ip: std::net::Ipv4Addr, ports: &[(u16, bool)], timeout: std::time::Duration) -> Vec<WebSite> {
    let list: Vec<u16> = ports.iter().map(|(p, _)| *p).collect();
    let open = crate::probe::open_ports(ip, &list, std::time::Duration::from_millis(600)).await;
    let mut set = tokio::task::JoinSet::new();
    for (port, https) in ports.iter().copied().filter(|(p, _)| open.contains(p)) {
        set.spawn(async move { fetch_site(ip, port, https, timeout).await });
    }
    let mut out = Vec::new();
    while let Some(r) = set.join_next().await {
        if let Ok(Some(s)) = r {
            out.push(s);
        }
    }
    out.sort_by_key(|s| s.port);
    out
}

/// Sites web d'un appareil sur les ports courants.
pub async fn probe_websites(ip: std::net::Ipv4Addr) -> Vec<WebSite> {
    probe_websites_on(ip, WEB_PORTS, std::time::Duration::from_millis(2500)).await
}

/// Autres sites à proposer en plus du principal : sans le principal ni ses doublons (même titre sur un autre port),
/// sans les pages d'erreur ou par défaut.
pub fn secondary(sites: &[WebSite]) -> Vec<&WebSite> {
    let Some(main) = best(sites) else { return Vec::new() };
    sites
        .iter()
        .filter(|w| w.port != main.port)
        .filter(|w| !(w.title.is_some() && w.title == main.title))
        .filter(|w| w.status < 400 && !w.title.as_deref().is_some_and(crate::model::is_generic_title))
        .collect()
}

/// Le site le plus utile à ouvrir : avec un titre d'abord, HTTPS standard, puis HTTP standard, puis par port.
pub fn best(sites: &[WebSite]) -> Option<&WebSite> {
    let rank = |s: &WebSite| {
        let std_port = match (s.https, s.port) { (true, 443) => 0, (false, 80) => 1, _ => 2 };
        let useless = s.status >= 400 || s.title.as_deref().is_some_and(crate::model::is_generic_title);
        (useless, s.title.is_none(), std_port, s.port)
    };
    sites.iter().min_by_key(|s| rank(s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn site(port: u16, https: bool, title: Option<&str>) -> WebSite {
        WebSite { url: base_url(Ipv4Addr::new(10, 0, 0, 2), port, https), port, https, title: title.map(str::to_string), server: None, status: 200, link: String::new(), role: String::new() }
    }

    #[test]
    fn common_ports_are_listed() {
        for (p, tls) in [(80, false), (443, true), (8080, false), (8443, true), (8006, true), (5000, false), (5001, true), (8123, false), (9443, true)] {
            assert!(WEB_PORTS.contains(&(p, tls)), "port {p}");
        }
    }

    #[test]
    fn urls() {
        let ip = Ipv4Addr::new(192, 168, 1, 30);
        assert_eq!(base_url(ip, 80, false), "http://192.168.1.30");
        assert_eq!(base_url(ip, 443, true), "https://192.168.1.30");
        assert_eq!(base_url(ip, 5001, true), "https://192.168.1.30:5001");
        assert_eq!(base_url(ip, 8080, false), "http://192.168.1.30:8080");
    }

    #[test]
    fn titles() {
        assert_eq!(parse_title("<html><head><title>Proxmox Virtual Environment</title></head>").as_deref(), Some("Proxmox Virtual Environment"));
        assert_eq!(parse_title("<TITLE lang=\"fr\">\n  Freebox   OS \n</TITLE>").as_deref(), Some("Freebox OS"));
        assert_eq!(parse_title("<title>Tom &amp; Jerry &#39;s &quot;NAS&quot; &lt;3 &eacute;t&eacute;</title>").as_deref(), Some("Tom & Jerry 's \"NAS\" <3 été"));
        assert_eq!(parse_title("<title></title>"), None);
        assert_eq!(parse_title("<title>   </title>"), None);
        assert_eq!(parse_title("pas de titre"), None);
        assert_eq!(parse_title("<title>non fermé"), None);
        // Le <title> d'un SVG intégré après le titre de la page ne compte pas.
        assert_eq!(parse_title("<title>Pi-hole</title><svg><title>icon</title></svg>").as_deref(), Some("Pi-hole"));
        let long = format!("<title>{}</title>", "a".repeat(300));
        assert_eq!(parse_title(&long).unwrap().chars().count(), 120);
    }

    /// Mini serveur HTTP local qui répond une seule page.
    async fn serve_once(body: &'static str, server: &'static str) -> u16 {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut c, _)) = l.accept().await {
                let mut buf = [0u8; 2048];
                let _ = c.read(&mut buf).await;
                let resp = format!("HTTP/1.1 200 OK\r\nServer: {server}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = c.write_all(resp.as_bytes()).await;
            }
        });
        port
    }

    #[tokio::test]
    async fn fetches_title_and_server() {
        let port = serve_once("<html><title>Pi-hole Admin</title></html>", "lighttpd/1.4").await;
        let s = fetch_site(Ipv4Addr::LOCALHOST, port, false, std::time::Duration::from_secs(2)).await.unwrap();
        assert_eq!(s.title.as_deref(), Some("Pi-hole Admin"));
        assert_eq!(s.server.as_deref(), Some("lighttpd/1.4"));
        assert_eq!(s.status, 200);
        assert_eq!(s.url, format!("http://127.0.0.1:{port}"));
        assert!(!s.https);
    }

    #[tokio::test]
    async fn https_port_serving_plain_http_falls_back() {
        // Annoncé HTTPS mais le serveur parle HTTP : on retente en HTTP.
        let port = serve_once("<title>Admin</title>", "nginx").await;
        let s = fetch_site(Ipv4Addr::LOCALHOST, port, true, std::time::Duration::from_secs(2)).await.unwrap();
        assert!(!s.https);
        assert_eq!(s.title.as_deref(), Some("Admin"));
    }

    #[tokio::test]
    async fn closed_port_gives_nothing() {
        let port = { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); l.local_addr().unwrap().port() };
        assert!(fetch_site(Ipv4Addr::LOCALHOST, port, false, std::time::Duration::from_millis(500)).await.is_none());
    }

    #[tokio::test]
    async fn probe_finds_only_open_web_ports() {
        let open = serve_once("<title>Grafana</title>", "").await;
        let closed = { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); l.local_addr().unwrap().port() };
        let sites = probe_websites_on(Ipv4Addr::LOCALHOST, &[(closed, false), (open, false)], std::time::Duration::from_secs(2)).await;
        assert_eq!(sites.len(), 1);
        assert_eq!(sites[0].port, open);
        assert_eq!(sites[0].title.as_deref(), Some("Grafana"));
        assert_eq!(sites[0].server, None, "en-tête Server vide ignoré");
    }

    #[test]
    fn best_skips_error_pages() {
        let mut err = site(80, false, Some("404 Not Found"));
        err.status = 404;
        let npm = site(81, false, Some("Nginx Proxy Manager"));
        assert_eq!(best(&[err.clone(), npm]).unwrap().port, 81);
        // Une page d'erreur reste mieux que rien.
        assert_eq!(best(&[err]).unwrap().port, 80);
    }

    #[test]
    fn urls_with_hostname() {
        let ip = Ipv4Addr::new(192, 168, 1, 177);
        assert_eq!(with_host("http://192.168.1.177", ip, Some("pi.hole")), "http://pi.hole");
        assert_eq!(with_host("https://192.168.1.175:8006", Ipv4Addr::new(192, 168, 1, 175), Some("pve.home")), "https://pve.home:8006");
        assert_eq!(with_host("http://192.168.1.177", ip, None), "http://192.168.1.177");
        // Le nom ne remplace que l'hôte, jamais une autre IP de l'adresse.
        assert_eq!(with_host("http://10.0.0.1/x/192.168.1.177", ip, Some("a.b")), "http://10.0.0.1/x/192.168.1.177");
    }

    #[test]
    fn hostname_must_point_back_to_the_ip() {
        let ip = Ipv4Addr::new(192, 168, 1, 177);
        let resolve = |name: &str| -> Vec<Ipv4Addr> {
            match name {
                "pi.hole" => vec![ip],
                "ailleurs.home" => vec![Ipv4Addr::new(192, 168, 1, 9)],
                "Brother-HL.local" => vec![Ipv4Addr::new(10, 0, 0, 1), ip],
                _ => vec![],
            }
        };
        assert_eq!(pick_host(ip, &["ailleurs.home", "pi.hole"], resolve).as_deref(), Some("pi.hole"));
        assert_eq!(pick_host(ip, &["Brother-HL.local."], resolve).as_deref(), Some("Brother-HL.local"), "point final retiré");
        assert_eq!(pick_host(ip, &["ailleurs.home", "inconnu"], resolve), None);
        // Une IP écrite comme nom ne sert à rien.
        assert_eq!(pick_host(ip, &["192.168.1.177"], |_| vec![ip]), None);
    }

    /// Cas réel : NPM sur 443 refuse la poignée TLS sans nom ; le repli HTTP répond
    /// « 400 The plain HTTP request was sent to HTTPS port ». Ce port est donc en HTTPS.
    #[test]
    fn plain_http_to_https_port_means_https() {
        let ip = Ipv4Addr::new(192, 168, 1, 180);
        let fallback = WebSite { url: base_url(ip, 443, false), link: String::new(), port: 443, https: false,
            title: Some("400 The plain HTTP request was sent to HTTPS port".into()), server: Some("openresty".into()), status: 400, role: String::new() };
        let fixed = fix_https_port(fallback);
        assert!(fixed.https);
        assert_eq!(fixed.url, "https://192.168.1.180");
        assert_eq!(fixed.title, None, "pas de faux titre");
        // Une vraie page HTTP n'est pas touchée.
        let ok = site(8080, false, Some("Grafana"));
        assert_eq!(fix_https_port(ok.clone()), ok);
    }

    #[test]
    fn homelab_app_ports_are_probed() {
        // Ports par défaut des applications auto-hébergées courantes.
        for (p, app) in [(3001, "Uptime Kuma"), (8096, "Jellyfin"), (32400, "Plex"), (2283, "Immich"), (9090, "Cockpit/Prometheus"),
            (19999, "Netdata"), (8384, "Syncthing"), (1880, "Node-RED"), (5678, "n8n"), (8989, "Sonarr"), (7878, "Radarr"),
            (9696, "Prowlarr"), (4533, "Navidrome"), (6875, "BookStack"), (8090, "divers"), (8200, "Duplicati"), (3002, "divers")] {
            assert!(WEB_PORTS.iter().any(|(x, _)| *x == p), "port {p} ({app}) manquant");
        }
        let mut seen = std::collections::HashSet::new();
        assert!(WEB_PORTS.iter().all(|(p, _)| seen.insert(*p)), "port en double");
    }

    fn real(port: u16, https: bool, title: Option<&str>, status: u16) -> WebSite {
        let mut w = site(port, https, title);
        w.status = status;
        w
    }

    /// Le site principal de chaque appareil de ton réseau réel : un seul lien, le plus précis.
    #[test]
    fn primary_site_on_a_real_network() {
        // Nginx Proxy Manager (.180) : 80 = 404 du proxy, 443 = HTTPS sans titre, 81 = l'admin.
        let npm = [real(80, false, Some("404 Not Found"), 404), real(81, false, Some("Nginx Proxy Manager"), 200), real(443, true, None, 200), real(3000, false, None, 200)];
        assert_eq!(best(&npm).unwrap().port, 81);
        // Paperless (.178) : page Apache par défaut sur 80, l'app sur 8000.
        let paperless = [real(80, false, Some("Apache2 Debian Default Page: It works"), 200), real(8000, false, Some("Paperless-ngx sign in"), 200)];
        assert_eq!(best(&paperless).unwrap().port, 8000);
        // Dokploy (.160) : 80 et 443 sans titre, l'app sur 3000.
        let dokploy = [real(80, false, None, 200), real(443, true, None, 200), real(3000, false, Some("Dokploy"), 200)];
        assert_eq!(best(&dokploy).unwrap().port, 3000);
        // Même page en HTTP et HTTPS (Reolink, Brother, Freebox) : HTTPS.
        let reolink = [real(80, false, Some("Reolink"), 200), real(443, true, Some("Reolink"), 200), real(8000, false, None, 200)];
        assert_eq!(best(&reolink).unwrap().port, 443);
        // Uptime Kuma (.162) seul sur 3001.
        assert_eq!(best(&[real(3001, false, Some("Uptime Kuma"), 200)]).unwrap().port, 3001);
    }

    #[test]
    fn other_sites_exclude_the_primary_and_duplicates() {
        let reolink = vec![real(80, false, Some("Reolink"), 200), real(443, true, Some("Reolink"), 200), real(8000, false, None, 200)];
        let others = secondary(&reolink);
        // 80 « Reolink » est le doublon HTTP de la page principale : inutile de le proposer.
        assert_eq!(others.iter().map(|w| w.port).collect::<Vec<_>>(), vec![8000]);
        assert!(secondary(&[]).is_empty());
    }

    #[test]
    fn client_builds() {
        // Garde-fou : un en-tête invalide (ex. accent dans le User-Agent) empêche silencieusement tout le scan web.
        assert!(client(std::time::Duration::from_secs(1)).is_some());
    }

    #[test]
    fn best_site() {
        let sites = vec![site(8080, false, None), site(443, true, None), site(80, false, None), site(5001, true, Some("Synology DiskStation"))];
        assert_eq!(best(&sites).unwrap().port, 5001, "un titre l'emporte");
        let no_title = vec![site(8080, false, None), site(80, false, None), site(443, true, None)];
        assert_eq!(best(&no_title).unwrap().port, 443);
        assert_eq!(best(&[site(8080, false, None), site(80, false, None)]).unwrap().port, 80);
        assert!(best(&[]).is_none());
    }
}
