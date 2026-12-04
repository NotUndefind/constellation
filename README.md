<p align="center">
  <img src="docs/icon.png" width="96" alt="Constellation">
</p>

<h1 align="center">Constellation</h1>

<p align="center">
  Un scanner de réseau local pour macOS, rapide et léger.<br>
  Il liste les appareils de ton réseau, trouve leur nom, leur fabricant et range les machines virtuelles sous leur serveur.
</p>

<p align="center">
  <img src="docs/screenshots/01-tableau.png" alt="Tableau des appareils, thème sombre">
</p>

Écrit en Rust avec Tauri 2 (app de 7,8 Mo). Pas de pub, pas de télémétrie : tout reste sur ton Mac.

## Fonctionnalités

- **Scan d'un /24 en ~3 s**, sur la plage du réseau actif par défaut.
- **Plage modifiable** : `192.168.1.0/24`, `192.168.1.10-192.168.1.50`, `192.168.1.10-50` ou une seule IP.
- **Scan en continu** (intervalle réglable) : les appareils passent en ligne / hors ligne.
- **Tableau dense et triable** : statut, nom, IP, MAC, fabricant, type, ping, services, description, vu. Chaque colonne peut être masquée.
- **Inspecteur de détail** (`⌘D`) : noms Bonjour / Windows (NetBIOS) / DNS, modèle, services (AirPlay, Chromecast, SMB, page web…), historique.
- **Regroupement par machine** : les VM sont rangées sous leur serveur (voir plus bas).
- **Nom perso et description**, gardés par adresse MAC entre les scans.
- **Appareils hors ligne mémorisés** (« vu il y a 2 h »), recherche et filtres.
- **Ouvrir la page web** d'un appareil (box, NAS, imprimante…).
- **Thème clair / sombre**.

| Raccourci | Action |
|---|---|
| `⌘R` | Scanner |
| `⌘F` | Rechercher |
| `⌘E` | Renommer |
| `⌘D` | Afficher le détail |
| `⌘,` | Réglages |

## Captures

<p align="center">
  <img src="docs/screenshots/02-clair.png" alt="Thème clair" width="49%">
  <img src="docs/screenshots/03-renommer.png" alt="Renommer un appareil" width="49%">
</p>
<p align="center">
  <img src="docs/screenshots/04-reglages.png" alt="Réglages" width="49%">
</p>

## Regroupement par machine

Constellation range les appareils par machine physique, pour qu'un serveur ne ressemble pas à vingt appareils différents. Règles, de la plus forte à la plus faible :

1. **Ton choix** : tu peux rattacher un appareil à un hôte, ou demander de ne jamais le regrouper.
2. **Même MAC, plusieurs IP** : la plus petite IP est la machine, les autres sont ses IP secondaires.
3. **VM d'un hyperviseur** : elle est reconnue par le préfixe de sa MAC (Proxmox, VMware, Hyper-V, QEMU, VirtualBox, Parallels, Xen, Docker) et rattachée à l'hôte compatible, détecté par son port d'administration (8006 Proxmox, 902 VMware, 2179 Hyper-V).

Limites :

- **Pas de devinette** : s'il y a deux hôtes compatibles (par exemple deux Proxmox), les VM restent à la racine. Rattache-les à la main depuis l'inspecteur.
- Un seul niveau : un hôte ne peut pas être lui-même rattaché.
- Une VM dont l'hyperviseur ne se reconnaît pas à sa MAC n'est pas regroupée automatiquement.

## Installation

1. Télécharge le `.dmg` depuis la page [Releases](https://github.com/NotUndefind/constellation/releases).
2. Ouvre-le et glisse **Constellation** dans **Applications**.
3. L'app n'est **pas signée** : au premier lancement, fais clic droit › **Ouvrir**, ou retire la quarantaine :
   ```bash
   xattr -dr com.apple.quarantine /Applications/Constellation.app
   ```
4. Au premier scan, macOS demande l'accès au **Réseau local** : accepte, sinon seuls la box et ton Mac répondent
   (Réglages Système › Confidentialité et sécurité › Réseau local).

## Compiler

Il faut Rust (stable), Node.js et les outils en ligne de commande Xcode (`xcode-select --install`).

```bash
./script/build.sh                       # .app + .dmg dans target/release/bundle/
./script/build.sh --bundles app         # seulement l'.app
open target/release/bundle/macos/Constellation.app
```

Développement :

```bash
cd apps/desktop && npx tauri dev                         # app avec rechargement
cargo run -p constellation-core --example scan           # scan en ligne de commande
cd apps/desktop/ui && python3 -m http.server 8765        # interface seule, avec des données factices
```

L'interface s'ouvre aussi dans un navigateur, sans Tauri : elle utilise alors un faux moteur (`ui/js/mock.js`) avec des appareils fictifs.

## Tests

```bash
cargo test --workspace          # moteur + app (Rust)
cd apps/desktop && npm test     # interface (JavaScript)
```

## Structure

```
crates/core/          moteur de scan (sans interface)
  src/range.rs        plages IP
  src/icmp.rs         ping sans root (un seul socket pour toute la plage)
  src/arp.rs          table ARP via sysctl (IP → MAC)
  src/probe.rs        sondes TCP, DNS inverse
  src/netbios.rs      noms Windows (NetBIOS)
  src/mdns.rs         Bonjour
  src/oui.rs          fabricant via le registre IEEE (data/oui.tsv)
  src/kind.rs         type d'appareil
  src/virt.rs         reconnaissance des hyperviseurs
  src/group.rs        regroupement hôte → VM
  src/scanner.rs      orchestration du scan
  src/store.rs        mémoire des appareils + réglages (JSON)
apps/desktop/         app Tauri : src-tauri/ (commandes) + ui/ (HTML/CSS/JS sans build)
script/               build, génération des icônes et de la table OUI
docs/                 analyse de LanScan, contrat interface ↔ Rust, captures
```

Données : `~/Library/Application Support/Constellation/` (`devices.json`, `settings.json`).

## Licence

[MIT](LICENSE) © 2026 Jules Bourin
