# Contrat interface ↔ Rust

Commandes Tauri (`invoke`) et événements (`listen`). Les champs sont en camelCase.

## Commandes

| Commande | Arguments | Retour |
|---|---|---|
| `get_settings` | — | `Settings` |
| `set_settings` | `settings` | `Settings` (plage normalisée) ou erreur si plage invalide |
| `network_info` | — | `{ interfaces[], defaultInterface, gateway, defaultRange, defaultHosts }` |
| `check_range` | `text` | `{ range, hosts }` ou message d'erreur en français |
| `known_devices` | — | `Device[]` (tous hors ligne au démarrage) |
| `update_device` | `key, customName?, note?` | `Device` |
| `forget_device` | `key` | — |
| `clear_devices` | `keepCustom` (garde noms, notes, icônes, couleurs, groupes manuels ; les groupes libres sont toujours gardés) | `Device[]` restants |
| `inspect_device` | `key` | `Device` avec `websites` et `webHost` à jour (lu à la demande, au clic) |
| `set_icon` | `key`, `icon?` (nom d'icône Lucide, null = icône automatique) | `Device` |
| `set_color` | `key`, `color?` (nom de la palette, null = couleur du type) | `Device` |
| `group_devices` | `host`, `keys[]` | `Device[]` modifiés |
| `ungroup_devices` | `keys[]` | `Device[]` modifiés |
| `set_parent` | `key`, `mode` (`"auto"` \| `"none"` \| `"host"`), `host?` (clé de l'hôte, requis si `mode = "host"`) | `Device[]` modifiés |
| `known_groups` | — | `Group[]` (triés par nom) |
| `create_group` | `name`, `icon?`, `color?`, `keys[]` (appareils racine) | `GroupChange` |
| `add_to_group` | `id`, `keys[]` | `GroupChange` |
| `update_group` | `id`, `name?`, `icon?`, `color?` (clé absente = inchangé ; `""` = remettre par défaut pour `icon` et `color`) | `GroupChange` (`devices` vide) |
| `delete_group` | `id` (les membres reviennent à la racine) | `GroupChange` |
| `start_scan` | `range?` (null = plage du réseau), `live` | plage scannée (texte) |
| `stop_scan` | — | — |
| `open_url` | `url` (http/https) | — |
| `open_local_network_settings` | — | — |

## Événements

| Événement | Contenu |
|---|---|
| `device` | `Device` complet (fusionné avec le nom perso et la note), à chaque découverte ou mise à jour |
| `groups` | `Group[]` : liste complète des groupes, émise après tout changement de groupe (y compris `ungroup_devices`, `group_devices`, `set_parent`, `forget_device`, `clear_devices`) |
| `scan` | `{ type: "started", range, total }` · `{ type: "phase", label, progress }` · `{ type: "finished", online, durationMs, cancelled }` · `{ type: "localNetworkDenied" }` |
| `scan-state` | `{ running, live, range }` |

## Device

`key` (MAC ou `ip:x.x.x.x`), `ip`, `mac`, `randomMac`, `vendor`, `dnsName`, `mdnsName`, `mdnsInstance`,
`netbiosName`, `netbiosGroup`, `model`, `services[{ kind, label, port }]`, `kind`, `kindLabel`, `online`,
`latencyMs`, `isGateway`, `isSelf`, `customName`, `note`, `firstSeen`, `lastSeen`, `name` (calculé), `webUrl`,
`hypervisor` (Proxmox, VMware… déduit du préfixe MAC, sinon null), `hostOf` (hyperviseur hébergé si la machine est un hôte, sinon null),
`parentKey` (clé de l'hôte auquel l'appareil est rattaché), `manualParent` (rattachement choisi à la main),
`detached` (l'utilisateur a demandé de ne jamais regrouper cet appareil), `customIcon` (nom d'icône Lucide choisi, sinon null), `customColor` (nom de couleur de la palette, sinon null), `groupId` (id du groupe libre, sinon null ; racines seulement),
`websites[{ url, link, port, https, title, server, status, role }]` (`link` = adresse avec le nom DNS vérifié ; `role` = `primary` (lien « Ouvrir », un seul par appareil), `other` (replié sous « Autres ports ») ou `hidden` (doublon ou page d'erreur)), `webHost` (nom DNS/Bonjour qui renvoie bien vers l'IP).

## Group

`id`, `name` (64 caractères au plus), `icon` (nom Lucide, sinon null), `color` (nom de la palette, sinon null).
Un groupe sans membre est supprimé automatiquement. Seuls les appareils racine (sans `parentKey`) peuvent y entrer.

`GroupChange` : `{ groups: Group[], devices: Device[], ignored: string[] }` : tous les groupes après l'opération,
les appareils modifiés, et les clés ignorées (machines hébergées ou inconnues).

## Settings

`theme` (`system` | `light` | `dark`), `customRange` (null = plage du réseau), `liveInterval` (s, 10–3600), `showOffline`.
