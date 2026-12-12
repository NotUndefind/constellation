# Groupes libres — design

Date : 2026-12-12 · Statut : à valider

## Intention

Aujourd'hui, le seul regroupement possible est **hôte → enfants** : un appareil réel (hyperviseur, IP principale d'une MAC, ou hôte choisi à la main) sert de tête de groupe (`parentKey`, `group.rs`).

On veut en plus des **groupes libres** : un groupe nommé (ex. « ESP Wi-Fi ») qui contient plusieurs appareils, sans qu'aucun ne soit le chef. Le groupe sert à :

1. voir d'un coup d'œil si ses appareils sont en ligne ;
2. les retrouver par la recherche (nom du groupe) ;
3. ranger la liste (groupe repliable).

## Objectifs / non-objectifs / anti-objectifs

- **Objectifs** : créer, compléter, renommer, changer l'icône et la couleur, supprimer un groupe ; état en ligne agrégé ; recherche par nom de groupe ; persistance côté Rust qui survit aux rescans.
- **Non-objectifs** : groupes imbriqués (pas de groupe dans un groupe) ; appareil dans plusieurs groupes (ce ne sont pas des étiquettes) ; actions groupées (scanner/inspecter un groupe).
- **Anti-objectifs** : casser ou complexifier le regroupement hôte existant ; perdre un groupe au rescan ou au « Vider la liste » avec personnalisations ; supprimer un appareil en supprimant un groupe.

## Approches étudiées

| | Approche | Verdict |
|---|---|---|
| **A** | Groupes nommés stockés dans le `DeviceStore` Rust (`groups` + `groupId` par appareil) | **Retenue** (choix de l'utilisateur) : persistant, cohérent avec les autres personnalisations |
| B | Groupes uniquement dans l'UI (`localStorage`) | Écartée : fragile (perdu si la WebView est vidée), séparé des personnalisations |
| C | Étiquettes multiples + « grouper par étiquette » | Écartée : un appareil apparaît plusieurs fois, ça ne range pas |

## Décisions (validées par l'utilisateur)

- Groupes enregistrés côté Rust.
- Chaque groupe a un **nom**, une **icône** (Lucide) et une **couleur** (palette) modifiables.
- **⌘G** ouvre une seule fenêtre « Grouper » avec un toggle **Sans hôte / Avec hôte**. « Avec hôte » = l'écran actuel (`group-sheet.js`). « Sans hôte » = nom + icône, ou choix d'un groupe existant à compléter.
- Toggle par défaut : « Sans hôte », sauf si `suggestHost` trouve un hôte évident dans la sélection (hyperviseur `hostOf`, ou appareil ayant déjà des enfants) → « Avec hôte ».
- Seuls les appareils **à la racine** (sans `parentKey`) entrent dans un groupe libre. Un hôte y entre avec ses enfants (affichage groupe → hôte → VM). Une machine hébergée seule ne peut pas y entrer : elle suit son hôte.
- En-tête de groupe dans le tableau : icône, nom, plage d'IP (`ipSpan`), pastille **« n/m en ligne »** (verte = tous, orange = partiel, grise = aucun). Repliable comme un hôte.
- Recherche : une requête qui correspond au nom du groupe affiche le groupe entier.
- Glisser-déposer : déposer sur un en-tête de groupe ajoute au groupe ; la zone « sortir du groupe » retire aussi d'un groupe libre.
- **⇧⌘G** sort de son groupe, quel qu'il soit (libre ou hôte).
- Supprimer un groupe remet ses appareils à la racine. Un groupe vide est supprimé automatiquement.
- « Vider la liste » en gardant les personnalisations conserve les groupes et leurs membres.

## Conception technique

### Modèle (core)

- Nouveau type `Group { id: String, name: String, icon: Option<String>, color: Option<String> }` (serde camelCase).
  - `id` : généré côté Rust, stable (ex. `g-<horodatage ms>-<compteur>`), jamais réutilisé.
  - `icon` null = icône par défaut `boxes` côté UI ; `color` null = gris.
  - Validation identique à `set_icon` / `set_color` (même règles de caractères) ; nom nettoyé (trim), non vide, ≤ 64 caractères.
- `Device` gagne `group_id: Option<String>` (personnalisation, conservée par `merge` comme `custom_icon`).
- `DeviceStore` gagne `#[serde(default)] groups: BTreeMap<String, Group>` → les anciens fichiers JSON restent lisibles.

### Règles (core, testées)

- Ajouter à un groupe : ignore les appareils avec `parent_key` ; un appareil ne peut être que dans un groupe (l'ajout remplace l'ancien `group_id`).
- `group_under` (rangement sous un hôte) efface le `group_id` des membres rangés (ils suivent l'hôte). L'hôte garde le sien.
- Si un membre devient enfant par le regroupement automatique (`regroup`), son `group_id` est conservé mais **ignoré à l'affichage** tant qu'il a un `parentKey` (pas de perte si l'utilisateur le détache plus tard).
- Après chaque opération : un groupe sans aucun membre (`group_id` pointant dessus) est supprimé.
- `group_id` pointant vers un groupe inexistant → traité comme absent et nettoyé à l'ouverture du store.
- `clear(keep_custom = true)` garde les appareils qui ont un `group_id` ; `clear(false)` vide aussi `groups`.

### Commandes Tauri (à ajouter dans `commands.rs`, `lib.rs`, `docs/contract.md`, `ui/js/mock.js`)

Toutes renvoient `{ groups: Group[], devices: Device[], ignored: string[] }` (liste complète des groupes + appareils modifiés + clés refusées), et émettent l'événement `groups`.

| Commande | Arguments |
|---|---|
| `known_groups` | — (renvoie `Group[]`) |
| `create_group` | `name`, `icon?`, `color?`, `keys[]` |
| `add_to_group` | `id`, `keys[]` |
| `update_group` | `id`, `name?`, `icon?`, `color?` (champ absent = inchangé ; pour remettre icône/couleur par défaut : valeur `""` → null) |
| `delete_group` | `id` |

`ungroup_devices` est étendu : il retire aussi le `group_id` des clés données (en plus du comportement actuel pour les enfants d'hôte).

Nouvel événement `groups` : `Group[]` complet à chaque changement.

### UI

- `store.js` : `state.groups` (Map id → Group), alimenté par `known_groups` au démarrage et l'événement `groups`.
- `table-model.js` (`buildRows`) : les appareils racines avec un `groupId` valide sont placés sous une ligne virtuelle `{ group, depth: 0, childCount, onlineChildren, span, expanded }` ; leurs propres enfants passent en profondeur 2. Le tri s'applique à l'intérieur du groupe ; les groupes se trient entre eux avec les racines selon la même colonne (valeur = celle du premier membre trié, nom du groupe pour la colonne nom). Clé d'expansion : `group:<id>`. Filtre « en ligne » / « hors ligne » : un groupe s'affiche s'il a au moins un membre visible.
- `matches` : le nom du groupe fait partie du texte cherché de chaque membre.
- `selection.js` (`planDrop`) : cible « en-tête de groupe » → `{ action: 'add-group', id, keys }` (clés racines uniquement) ; zone « sortir » → retire aussi des groupes libres.
- `views/group-sheet.js` : fenêtre « Grouper » avec contrôle segmenté Sans hôte / Avec hôte (réutilise `.segmented` existant).
- Édition d'un groupe : clic sur l'en-tête → l'inspecteur affiche un panneau groupe (nom éditable, icône via le sélecteur d'icônes existant, couleur via la fenêtre Apparence existante, liste des membres, bouton « Supprimer le groupe »).
- Icône par défaut d'un groupe : `boxes` (à ajouter au vendor Lucide si absente).

### Tests

- Rust (`store.rs` / nouveau module `groups.rs`) : création, ajout, refus des enfants, remplacement de groupe, suppression auto du groupe vide, `group_under` qui efface `group_id`, `clear` avec et sans personnalisations, lecture d'un ancien JSON sans `groups`, validation nom/icône/couleur.
- JS (`table-model.test.js`, `selection.test.js`) : ligne d'en-tête, compteur en ligne, profondeur groupe → hôte → VM, recherche par nom de groupe, filtre en ligne, `planDrop` sur en-tête de groupe.

## Précisions après relecture (choix de Claude, à vérifier)

- **Sortir d'un groupe libre** : retire seulement `group_id`, **sans** mettre `detached = true`. `ungroup` traite deux cas : appareil avec `parentKey` → comportement actuel (`detached`) ; appareil racine avec `group_id` → efface `group_id`. Sinon une VM sortie d'un groupe libre ne serait plus jamais rattachée automatiquement.
- **Pastille « n/m en ligne »** : compte uniquement les **membres directs** du groupe (racines), pas les VM des hôtes membres. C'est ce que l'utilisateur veut lire (« mes 3 ESP sont-ils en ligne »). Même règle pour la plage d'IP. Filtre en ligne / hors ligne : le groupe s'affiche s'il a au moins une ligne visible dedans (membre ou VM).
- **Clés ignorées** : `create_group` / `add_to_group` renvoient une **erreur en français** si aucune clé n'est éligible (racine connue) ; aucun groupe n'est créé. Si une partie seulement est ignorée, ils réussissent et l'UI affiche un toast orange (« 2 machines hébergées ignorées : elles suivent leur hôte »). La réponse inclut `ignored: string[]`.
- **`forget_device`** déclenche aussi le nettoyage des groupes vides et émet l'événement `groups`.
- **Fenêtre Apparence** (`icon-picker.js`) : aujourd'hui liée à un appareil (`setIcon(device.key)`). Petit refactor : elle reçoit une cible `{ title, icon, color, defaultIcon, onIcon, onColor }`, utilisée pour un appareil comme pour un groupe.

## Laissé au constructeur

- Découpage exact entre `store.rs` et un éventuel `groups.rs`.
- Détails de style de l'en-tête de groupe (en restant dans `tokens.css` / `app.css`).
- Texte exact des toasts et libellés, en français.
