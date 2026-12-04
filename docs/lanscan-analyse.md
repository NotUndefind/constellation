# LanScan 8.2.15 — Analyse (reverse engineering) pour Constellation

> Source : `/Applications/LanScan.app` (com.iwaxx.LanScan, build 1027, binaire universel arm64/x86_64, ObjC + un peu de Swift).
> Méthode : REA (inspect_macho, Ghidra sur la tranche arm64), noms de sélecteurs ObjC, chaînes, nib `MainMenu.nib`, ressources embarquées.
> Légende : ✅ observé dans le binaire/ressources · 🔎 déduit (nom de méthode/chaîne, pas d'exécution observée)

## 1. Architecture interne

| Brique | Rôle | Preuve |
|---|---|---|
| `LSAppDelegate` / `LanScanViewController` | Toute la logique tient dans 1 contrôleur géant (scan, UI, export, achats) | ✅ classes + sélecteurs |
| `ScannedDevice` | Modèle d'un appareil | ✅ chaîne `description` (voir §3) |
| `LSPingSocket` + `GCDAsyncIcmpSocket` | Ping ICMP v4/v6 (sockets « discovery » et « keep-alive ») | ✅ logs `Created ping4DiscoverySocket…` |
| `GCDAsyncLsUdpSocket` | UDP : requêtes SMB/NetBIOS, mDNS | ✅ `sendSMBPacket:udpSocket:`, `parseSMBReply:` |
| `GCDAsyncSocket` | Connexions TCP (scan de ports) | ✅ |
| `MDNSService` / `mdnsBrowse` | Découverte Bonjour maison (PTR/SRV/TXT/A) | ✅ `mdnsSocket:didFindSRVRecord…` |
| `DBManager` (sqlite) / `globalDevicesDict` | Persistance des noms/commentaires perso par MAC (+ dossier iCloud) | ✅ `iCloudFolderDevicesDictPath`, `setPropertyInDeviceDictWithKey:…deviceMac:` |
| Firebase (Auth, Firestore, RemoteConfig, Crashlytics, Analytics) | Télémétrie, config distante, licences | ✅ frameworks liés — **inutile pour toi** |
| StoreKit `InAppPurchaseHelper` | Paywall Pro IPv4 / Pro IPv6 / NDI (abonnement) | ✅ product IDs |

## 2. Pipeline de scan (ordre déduit)

1. **Interfaces** : `getAllInterfaces` → IP/masque/IPv6 de chaque interface, sélection (Wi‑Fi/Ethernet), plage par défaut = sous-réseau (`network.firstHost → lastHost`). ✅
2. **Ping sweep + ARP** : thread `arpScanThreadCode` → envoi de paquets vers chaque IP de la plage, puis lecture de la **table ARP système via `sysctl(PF_ROUTE, NET_RT_FLAGS)`** (`arpTableFromSysctlDict`) → `newScannedDeviceWithIp4:andMac:`. 🔎 (pas de capture brute/BPF)
3. **IPv6** : `arpScan6ThreadCode`, ping6 multicast + table NDP (`arpTable6ForInterface:`). ✅
4. **Enrichissement en parallèle** :
   - Vendor via OUI (MAC) → plists `Mac_mal/mam/mas/iab/cid` (registres IEEE), MAJ via `github.com/iwaxx/lanscan/raw/main/mac/<date>.zip`. ✅
   - Nom DNS inverse (`resolveDnsAndUpdateDevice:`, `.in-addr.arpa`). ✅
   - Nom & domaine SMB/NetBIOS (`smbName`, `smbDomain`). ✅
   - Nom mDNS + services Bonjour (`_airplay`, `_googlecast`, `_hap`, `_printer`, `_raop`, `_sonos`, `_ndi`…). ✅
   - **Identification modèle** (« NDI » = Network Device Identification, payant) : TXT mDNS → `appleDeviceFilesById.json` (ex. `MacBookPro18,3` → nom commercial). ✅
5. **Scan de ports TCP** (option) : top‑N ports communs (`TCPPorts.txt`, 8 306 ports triés par fréquence), tous, ou liste custom (`80, 443, 1000-1100`). ✅
6. **Live scan** : boucle infinie + timer de ping keep‑alive pour marquer en ligne/hors ligne. ✅

## 3. Données par appareil (`ScannedDevice`)

`ip4Address`, `ip6LocalAddress`, `ip6GlobalAddress`, `ip6GlobalSecuredAddress`, `macAddress`, `vendor`, `role` (Router…), `displayedHostname`, `dnsName`, `smbName`, `smbDomain`, `mdnsName`, `comments`, `ndInfo` (modèle identifié), `servicesDictByType`, ports ouverts, ping. ✅

## 4. Inventaire des features

| Feature LanScan | Gratuit/Pro | Garder pour Constellation ? |
|---|---|---|
| Choix d'interface réseau | Gratuit | ✅ Oui |
| Plage IP auto (sous-réseau) | Gratuit | ✅ Oui |
| Plages IP perso nommées (`LanScanCustomRanges`, CIDR/from‑to) | Gratuit | ✅ Oui |
| Scan unique / Live scan infini | Gratuit | ✅ Oui |
| Découverte IPv4 (ping + ARP) | Gratuit (MAC masquée en free) | ✅ Cœur |
| Découverte IPv6 (local/global) | Pro IPv6 | 🟡 Optionnel (v2) |
| Vendor via OUI | Pro IPv4 | ✅ Oui |
| Noms DNS / SMB / mDNS | Pro IPv4 | ✅ Oui |
| Services Bonjour par appareil | Pro | ✅ Oui (très utile) |
| Identification du modèle (« NDI ») | Abonnement | 🟡 Version simple : TXT mDNS + table Apple |
| Scan de ports TCP (top‑N / tous / custom) | Pro IPv4 | ✅ Oui |
| Renommer un appareil + commentaire (par MAC) | Gratuit | ✅ Oui (persistant) |
| Couleur pour noms perso | Gratuit | ✅ Via ta DA |
| URL perso « Ouvrir dans le navigateur » par appareil | Gratuit | ✅ Oui |
| Copier IP/MAC/Hostname/Vendor (clic droit) | Gratuit | ✅ Oui |
| Recherche / filtre, masquer appareils IPv6‑only | Gratuit | ✅ Oui |
| Colonnes masquables / réordonnables | Gratuit | 🟡 Simplifier |
| Panneau détails (Cmd+D) | Gratuit | ✅ Oui |
| Export CSV ; / TSV / PSV | Gratuit | ✅ Oui (+ JSON) |
| Import/Export noms perso (soft/hard) | Gratuit | ✅ Oui |
| Notifications macOS | Gratuit | ✅ « Nouvel appareil détecté » |
| Synchro iCloud des noms | — | ❌ Pas prioritaire |
| Firebase, Analytics, Crashlytics, In‑App, What's New, App Store review | — | ❌ À supprimer |

## 5. Pourquoi c'est lent / lourd (hypothèses à valider)

- 🔎 Scan découpé en **threads** (`startArpScanLauncherThread`, `arpScanThread`) + **rafraîchissement UI throttlé** (`rearrangeObjectsIfNotTooFast`) : le tableau entier est retrié à chaque résultat.
- 🔎 Découverte MAC indirecte : ping puis relecture de la table ARP système → dépend des timeouts ARP du noyau.
- ✅ Binaire de ~14 Mo par arch dont la majorité = Firebase/gRPC/abseil/BoringSSL (Firestore + Auth pour un scanner LAN).
- ✅ Démarrage : chargement de ~3,7 Mo de plists OUI + 424 Ko JSON Apple à chaque lancement.
- 🔎 Tout dans un seul `LanScanViewController` (UI + réseau + achats) → couplage fort.

### Confirmé par décompilation (REA + Ghidra, `-[LanScanViewController arpScanThreadCode:]` @ 0x10004ef64)

Tout le scan tourne dans **un seul thread, séquentiel, avec des pauses fixes** :

| Étape | Ce que fait LanScan | Coût pour un /24 |
|---|---|---|
| Ping | `pingIp4Once:` IP par IP, `usleep(2000)` entre chaque, + un `dispatch_sync` vers l'UI par IP | ≈ 0,5 s + attente UI |
| Attente ARP | « Sleeping 200 ms after 254 devices before looping for ARP results » | 0,2 s |
| Attente ICMP | « Sleeping 1 s waiting for ICMP answers » (`usleep(1000000)`) | 1 s |
| SMB + mDNS | `sendSMBPacket:` puis `sendMDNSPacket:` appareil par appareil, `usleep(2000)` | + 1 s d'attente fixe |
| DNS | une opération par appareil sans nom, `usleep(2000)` entre chaque | séquentiel |

`checkArpReplyAndCreateLocalScannedDevice:` (@ 0x100058f00) crée un appareil dès qu'une entrée ARP existe,
**sans vérifier qu'elle est récente** : un appareil parti il y a 15 min peut encore apparaître « en ligne ».

### Ce que Constellation fait autrement

- Ping de toute la plage d'un coup depuis un seul socket, deux passages (≈ 1 s au total).
- Présence = réponse au ping **ou** entrée ARP neuve/rafraîchie pendant le scan **ou** réponse TCP (même « refusée »).
- DNS, NetBIOS et Bonjour en parallèle ; Bonjour écoute pendant tout le scan.
- Résultats envoyés à l'interface au fil de l'eau, un rendu par image (pas de `dispatch_sync` par IP).
- Mesuré sur le réseau réel : 31 appareils en ~3,5 s.

## 6. Ce qui reste inconnu

- Cadence exacte du live scan de LanScan (`startLiveScanLauncherThread:` non décompilé : arrêté, non nécessaire).
- Le « rôle » (Router) : probablement la passerelle par défaut, non vérifié dans le code.
