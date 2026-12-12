<p align="center">
  <img src="docs/icon.png" width="96" alt="Constellation">
</p>

<h1 align="center">Constellation</h1>

<p align="center">
  Un scanner de réseau local pour macOS, rapide et léger.<br>
  Il liste les appareils de ton réseau, trouve leur nom, leur fabricant et range les machines hébergées sous leur serveur.
</p>

<p align="center">
  <img src="docs/screenshots/01-tableau.png" alt="Tableau des appareils, thème sombre">
</p>

Écrit en Rust avec Tauri 2 (app de 7,8 Mo). Pas de pub, pas de télémétrie : tout reste sur ton Mac.

## Fonctionnalités

- **Scan d'un /24 en ~3 s**, sur la plage du réseau actif par défaut.
- **Plage modifiable** : `192.168.1.0/24`, `192.168.1.10-192.168.1.50`, `192.168.1.10-50` ou une seule IP.
- **Scan en continu** (intervalle réglable) : les appareils passent en ligne / hors ligne.
- **Tableau dense et triable** : statut, nom, IP, MAC, fabricant, type, ping, services, description, vu. Chaque colonne peut être masquée et **redimensionnée** (glisser le bord d'un en-tête, double-clic pour réinitialiser). Le panneau de détail se redimensionne aussi.
- **Icône personnalisable** pour chaque appareil, parmi les 2 177 icônes [Lucide](https://lucide.dev) (recherche en français ou en anglais) : clic sur l'icône dans le détail, ou double-clic dans le tableau.
- **Inspecteur de détail** (`⌘D`) : noms Bonjour / Windows (NetBIOS) / DNS, modèle, services (AirPlay, Chromecast, SMB, page web…), historique.
- **Regroupement par machine** : les machines hébergées (VM, LXC, conteneurs) sont rangées sous leur serveur, en arbre (voir plus bas). Sélection multiple (⌘+clic, ⇧+clic) puis `⌘G` pour grouper à la main, ou **glisser-déposer** d'une ligne (ou de la sélection) sur une machine, et sur la zone « Déposer ici pour sortir du groupe » en haut du tableau pour la retirer.
- **Groupes libres** : un groupe nommé, sans machine hôte, pour ranger des appareils qui vont ensemble (capteurs, prises…), avec icône et couleur. L'en-tête indique « n/m en ligne », la recherche trouve aussi par nom de groupe, on dépose des lignes directement sur l'en-tête, et on édite le groupe (nom, icône, couleur, membres) dans l'inspecteur.
- **Icône et couleur** de chaque appareil au choix (16 couleurs ; la fenêtre reste ouverte après un choix, Échap ou clic à côté pour la fermer), densité du tableau Confortable ou Compacte.
- **Nom perso et description**, gardés par adresse MAC entre les scans.
- **Appareils hors ligne mémorisés** (« vu il y a 2 h »), recherche et filtres.
- **Sites web des appareils** : au clic sur un appareil, Constellation teste les ports web courants (80, 443, 8080, 8006, 5000, 8123…) et ceux des applications auto-hébergées (Uptime Kuma 3001, Jellyfin 8096, Plex 32400, Immich 2283, Netdata 19999, Node-RED 1880, n8n 5678, Syncthing 8384…), lit le titre de chaque page (« Proxmox Virtual Environment », « Pi-hole », « Freebox OS »…) et propose **un seul lien** par appareil : le site principal (titre parlant, jamais une page d'erreur ou par défaut, HTTPS en cas de doublon) avec un bouton « Ouvrir » et un petit lien « par IP ». Les autres services utiles sont repliés sous « Autres ports », doublons et erreurs masqués. Le lien utilise le **nom DNS** de l'appareil (ex. `http://pi.hole`) quand ce nom renvoie bien vers son IP, sinon l'IP. Si le nom d'hôte est générique (`proxmox`, `pve`, `debian`, `ct100`…), le titre du site passe devant. Ces détails sont lus à la demande pour garder un scan rapide.
- **Vider le tableau** : bouton « Vider » à côté de « Scanner », avec le choix de garder ou non les appareils personnalisés.
- **Thème clair / sombre**.

| Raccourci | Action |
|---|---|
| `⌘R` | Scanner |
| `⌘F` | Rechercher |
| `⌘E` | Renommer |
| `⌘D` | Afficher le détail |
| `⌘,` | Réglages |
| `⌘G` / `⇧⌘G` | Grouper la sélection (sans hôte ou sous une machine) / la sortir de son groupe |
| `⌘+clic`, `⇧+clic`, `⇧↑↓` | Sélection multiple |

## Captures

<p align="center">
  <img src="docs/screenshots/02-clair.png" alt="Thème clair, sites web d'un appareil" width="49%">
  <img src="docs/screenshots/03-apparence.png" alt="Couleur et icône d'un appareil" width="49%">
</p>
<p align="center">
  <img src="docs/screenshots/04-grouper.png" alt="Grouper : groupe libre sans hôte ou sous une machine" width="49%">
  <img src="docs/screenshots/05-reglages.png" alt="Réglages" width="49%">
</p>

## Regroupement par machine

Constellation range les appareils par machine physique, pour qu'un serveur ne ressemble pas à vingt appareils différents. Règles, de la plus forte à la plus faible :

1. **Ton choix** : tu peux rattacher un appareil à un hôte, ou demander de ne jamais le regrouper.
2. **Même MAC, plusieurs IP** : la plus petite IP est la machine, les autres sont ses IP secondaires.
3. **Machine hébergée** (VM, LXC ou conteneur) : elle est reconnue par le préfixe de sa MAC (Proxmox, VMware, Hyper-V, QEMU, VirtualBox, Parallels, Xen, Docker) et rattachée à l'hôte compatible, détecté par son port d'administration (8006 Proxmox, 902 VMware, 2179 Hyper-V).

Limites :

- **Pas de devinette** : s'il y a deux hôtes compatibles (par exemple deux Proxmox), les machines hébergées restent à la racine. Groupe-les à la main (`⌘G`).
- Un seul niveau : un hôte ne peut pas être lui-même rattaché.
- Une machine hébergée dont l'hyperviseur ne se reconnaît pas à sa MAC n'est pas regroupée automatiquement.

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
cargo run -p constellation-core --example inspect 192.168.1.10 nas.home   # sites web + nom vérifié d'un appareil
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
  src/web.rs          sites web des appareils (ports, titres, nom DNS vérifié)
  src/group.rs        regroupement hôte → machines hébergées
  src/groups.rs       groupes libres (nom, icône, couleur, validation)
  src/scanner.rs      orchestration du scan
  src/store.rs        mémoire des appareils + réglages (JSON)
apps/desktop/         app Tauri : src-tauri/ (commandes) + ui/ (HTML/CSS/JS sans build)
script/               build, génération des icônes et de la table OUI
docs/                 analyse de LanScan, contrat interface ↔ Rust, captures
```

Données : `~/Library/Application Support/Constellation/` (`devices.json`, `settings.json`).

## Licence

[MIT](LICENSE) © 2026 Jules Bourin

Icônes : [Lucide](https://lucide.dev), licence ISC (`apps/desktop/ui/vendor/lucide/LICENSE`). Pour les mettre à jour : `cd apps/desktop && npm install && node ../../script/vendor-lucide.mjs`.
