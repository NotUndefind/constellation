# Groupes libres : plan d'implémentation

> **Pour les agents :** sous-skill requis : superpowers:subagent-driven-development (recommandé) ou superpowers:executing-plans, pour exécuter ce plan tâche par tâche. Les étapes utilisent des cases à cocher (`- [ ]`).

**Objectif :** créer des groupes nommés d'appareils, sans hôte, avec une icône, une couleur, l'état en ligne du groupe, la recherche par nom de groupe et la possibilité de replier le groupe.

**Architecture :** le `DeviceStore` (core) garde une liste `groups` et un `group_id` par appareil. La logique (validation, membres éligibles, suppression des groupes vides) vit dans un nouveau module `crates/core/src/groups.rs`. Tauri expose 5 commandes et un événement `groups`. Côté UI, `buildRows` ajoute une ligne d'en-tête virtuelle par groupe. ⌘G devient une fenêtre avec un toggle Sans hôte / Avec hôte.

**Stack :** Rust (serde, workspace Cargo), Tauri 2, JS en modules ES natifs sans build, tests `node --test`.

**Spec :** `docs/superpowers/specs/2026-12-12-groupes-libres-design.md`

## Contraintes globales

- Code, commentaires, erreurs et textes d'UI **en français**.
- UI sans build ni framework. CSP `script-src 'self'` : pas de script inline, pas de CDN.
- Toute commande ou tout champ nouveau est mis à jour à 4 endroits : `commands.rs`, `generate_handler!` (`lib.rs`), `docs/contract.md`, `ui/js/mock.js` (plus `api.js`).
- Champs JSON en camelCase : `groupId`, `Group { id, name, icon, color }`.
- Icône d'un groupe : mêmes règles que `set_icon` (`[a-z0-9-]`, 1 à 64 caractères). Couleur : mêmes règles que `set_color` (`[a-z-]`, 1 à 24 caractères). Nom : trim, non vide, 64 caractères au plus.
- Icône par défaut d'un groupe : `boxes`. Couleur par défaut : `gray`.
- Seuls les appareils **à la racine** (`parent_key == None`) peuvent entrer dans un groupe. Un groupe vide est supprimé.
- Commits sous l'identité git locale, **sans** ligne `Co-Authored-By` et sans mention d'IA.
- DA : `tokens.css` et `app.css` existants, on n'en invente pas d'autres.

## Points d'attention en revue

1. **Ancien `devices.json` sans `groups`** : il doit se charger sans erreur ni perte. Test dans la tâche 1.
2. **Rescan d'un membre** : `merge` doit conserver `group_id`, sinon le groupe se vide à chaque scan. Test dans la tâche 1.
3. **Membre devenu VM automatiquement** : son `groupId` est conservé, mais il s'affiche sous son hôte, hors du groupe, et n'est pas compté dans la pastille. Test dans la tâche 3.
4. **Recherche qui ne correspond qu'à un membre** : on affiche l'en-tête du groupe, ouvert, avec ce membre seulement. Si la recherche correspond au nom du groupe, on affiche tous les membres. Test dans la tâche 3.
5. **⇧⌘G sur une sélection mêlée** (enfant d'hôte + membre de groupe libre) : l'enfant devient `detached`, le membre perd seulement son groupe. Test dans la tâche 1.

---

### Tâche 1 : modèle et règles côté core

**Fichiers :**
- Créer : `crates/core/src/groups.rs` (type `Group`, validation, génération d'id, tests)
- Modifier : `crates/core/src/lib.rs` (ajouter `pub mod groups;`)
- Modifier : `crates/core/src/model.rs` (ajouter `#[serde(default)] pub group_id: Option<String>` à `Device`, dans la section des données utilisateur)
- Modifier : `crates/core/src/store.rs` (champ `groups`, méthodes ci-dessous, `merge`, `open`, `ungroup`, `group_under`, `clear`, `set_icon`/`set_color` qui réutilisent la validation)

**Interfaces produites :**
```rust
// groups.rs
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group { pub id: String, pub name: String, pub icon: Option<String>, pub color: Option<String> }
pub fn valid_icon(name: &str) -> bool;
pub fn valid_color(name: &str) -> bool;
pub fn clean_name(name: &str) -> Result<String, String>; // "nom de groupe vide" / "nom de groupe trop long"

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupChange { pub groups: Vec<Group>, pub devices: Vec<Device>, pub ignored: Vec<String> }

// store.rs : impl DeviceStore
#[serde(default)] pub groups: BTreeMap<String, Group>,
pub fn groups(&self) -> Vec<Group>;  // triés par nom (collation simple, insensible à la casse)
pub fn create_group(&mut self, name: &str, icon: Option<String>, color: Option<String>, keys: &[String]) -> Result<GroupChange, String>;
pub fn add_to_group(&mut self, id: &str, keys: &[String]) -> Result<GroupChange, String>;
/// None = inchangé ; Some("") = remettre par défaut (null) pour icon/color.
pub fn update_group(&mut self, id: &str, name: Option<String>, icon: Option<String>, color: Option<String>) -> Result<GroupChange, String>;
pub fn delete_group(&mut self, id: &str) -> Result<GroupChange, String>;
/// Efface les group_id qui pointent vers un groupe inexistant et supprime les groupes sans membre.
/// Renvoie les appareils modifiés.
pub fn prune_groups(&mut self) -> Vec<Device>;
```
- Id : `g-<ms depuis epoch>-<n>`, où `n` est incrémenté jusqu'à obtenir un id libre.
- Éligible = la clé existe et `parent_key.is_none()`. Les autres vont dans `ignored`. Si **aucune** clé n'est éligible : `Err("aucun appareil à la racine : les machines hébergées suivent leur hôte")`, et le store ne change pas.
- Erreurs : `"groupe inconnu"`, `"icône invalide : …"`, `"couleur invalide : …"`.
- `ungroup(keys)` : un appareil avec `parent_key` garde le comportement actuel (`detached = true`, `manual_parent = None`). Un appareil racine qui a un `group_id` le perd, **sans** passer `detached`. La valeur renvoyée inclut ces appareils. On appelle ensuite `prune_groups`.
- `group_under(host, keys)` : efface `group_id` des membres rangés sous l'hôte. L'hôte garde le sien. On appelle ensuite `prune_groups`.
- `open` appelle `prune_groups`. `merge` recopie `group_id` depuis l'ancien appareil, comme `custom_icon`.
- `clear(true)` garde aussi les appareils qui ont un `group_id`. `clear(false)` vide `groups`. Dans les deux cas, on appelle `prune_groups`.

- [ ] **Étape 1 : écrire les tests qui échouent** (dans `groups.rs`, `#[cfg(test)]`, avec un store construit en mémoire comme dans les tests existants de `store.rs`)
  - `cree_un_groupe_avec_ses_membres` : 3 ESP racines → `create_group("ESP Wi-Fi", None, None, &[a,b,c])`. On vérifie que les 3 ont le même `group_id`, que `groups().len() == 1`, que `name == "ESP Wi-Fi"` et que `ignored` est vide.
  - `ignore_les_machines_hebergees` : une clé a `parent_key = Some(host)` → elle est dans `ignored` et garde `group_id == None`.
  - `refuse_si_aucun_appareil_eligible` : seulement des enfants → `Err`, et `groups()` est vide.
  - `un_appareil_change_de_groupe` : `add_to_group(g2, &[a])` met `a.group_id == g2`, et `g1` disparaît s'il est vide.
  - `nom_icone_couleur_valides` : `create_group("  ", …)` → Err ; icône `"Bad Icon"` → Err ; `update_group(id, None, Some("".into()), None)` → `icon == None`.
  - `supprimer_remet_a_la_racine` : `delete_group` → plus aucun appareil n'a ce `group_id`, et aucun ne devient `detached`.
  - `degrouper_membre_libre_sans_detacher` : `ungroup(&[a])` → `a.group_id == None` et `a.detached == false`. Le groupe reste s'il a d'autres membres.
  - `degrouper_selection_melangee` : `ungroup(&[vm, esp])` → `vm.detached == true` et `esp.detached == false`, `esp.group_id == None`.
  - `ranger_sous_hote_retire_du_groupe` : `group_under(h, &[a])` → `a.group_id == None`.
  - `rescan_garde_le_groupe` : `merge(Device { key: a, ..frais }, now)` → `group_id` conservé.
  - `ancien_json_sans_groups` : `serde_json::from_str::<DeviceStore>(r#"{"devices":{}}"#)` → Ok, et `groups` est vide.
  - `prune_nettoie_les_orphelins` : un appareil a `group_id = Some("g-x")` sans groupe correspondant → `prune_groups` le remet à `None`.
  - `vider_garde_les_membres` : `clear(true)` garde un appareil dont la seule personnalisation est `group_id`. `clear(false)` → `groups()` est vide.

- [ ] **Étape 2 : lancer les tests et vérifier qu'ils échouent**
  Commande : `cargo test -p constellation-core groups::`. Attendu : erreurs de compilation (`Group`, `create_group` inconnus).

- [ ] **Étape 3 : implémenter** les interfaces ci-dessus. Déplacer la validation de `set_icon`/`set_color` vers `valid_icon`/`valid_color` pour qu'elle ne soit écrite qu'une fois.

- [ ] **Étape 4 : lancer tous les tests du workspace**
  Commande : `cargo test --workspace`. Attendu : tout passe, y compris les anciens tests de `group.rs` et `store.rs`.

- [ ] **Étape 5 : commit**
  `git add crates/core && git commit -m "feat(core): groupes libres d'appareils"`

---

### Tâche 2 : commandes Tauri, contrat, mock

**Fichiers :**
- Modifier : `apps/desktop/src-tauri/src/commands.rs`, `apps/desktop/src-tauri/src/lib.rs`
- Modifier : `docs/contract.md`, `apps/desktop/ui/js/api.js`, `apps/desktop/ui/js/mock.js`

**Interfaces consommées :** celles de la tâche 1.
**Interfaces produites :**

| Commande | Arguments | Retour |
|---|---|---|
| `known_groups` | — | `Group[]` |
| `create_group` | `name`, `icon?`, `color?`, `keys[]` | `GroupChange` |
| `add_to_group` | `id`, `keys[]` | `GroupChange` |
| `update_group` | `id`, `name?`, `icon?`, `color?` | `GroupChange` |
| `delete_group` | `id` | `GroupChange` |

- Chaque commande qui modifie quelque chose : `save()`, puis émet `device` pour chaque appareil de `devices`, puis l'événement `groups` avec `Group[]`.
- `ungroup_devices`, `group_devices`, `forget_device` et `clear_devices` émettent aussi `groups` après leur `prune_groups`. `forget_device` appelle `prune_groups` après `forget`.
- `api.js` : `knownGroups()`, `createGroup(name, icon, color, keys)`, `addToGroup(id, keys)`, `updateGroup(id, patch)` (le patch `{ name?, icon?, color? }` est envoyé tel quel), `deleteGroup(id)`.
- `mock.js` : mêmes commandes et mêmes règles (racines seulement, `ignored`, suppression des groupes vides, `ungroup` qui retire `groupId`), plus un groupe de démo « ESP Wi-Fi » qui contient 3 appareils du jeu factice, dont 1 hors ligne.
- `contract.md` : les 5 lignes du tableau, l'événement `groups`, `groupId` dans `Device`, la section `Group`. Mettre à jour la ligne `clear_devices` pour dire que les groupes sont gardés.

- [ ] **Étape 1 : écrire le test qui échoue.** Dans `commands.rs`, les commandes sont minces et testées via le core. Pas de nouveau test Rust ici. Ajouter `ui/tests/mock-groups.test.js` : importer `invoke` depuis `../js/mock.js` (si l'import du module dépend de `window`, définir `globalThis.window = {}` avant). Vérifier que `create_group` sur 2 clés racines renvoie `groups.length` = ancien nombre + 1, et que `delete_group` remet `groupId` à `null` pour ces 2 clés.
- [ ] **Étape 2 :** `cd apps/desktop && node --test ui/tests/mock-groups.test.js` → ÉCHEC.
- [ ] **Étape 3 : implémenter** les commandes, `generate_handler!`, `api.js`, `mock.js` et `contract.md`.
- [ ] **Étape 4 :** `cargo build -p constellation` → compile. Puis `cd apps/desktop && npm test` → tout passe.
- [ ] **Étape 5 :** `git commit -m "feat(desktop): commandes des groupes libres"`

---

### Tâche 3 : lignes du tableau (`table-model.js`)

**Fichiers :** modifier `apps/desktop/ui/js/table-model.js` et tester dans `apps/desktop/ui/tests/table-model.test.js`.

**Interfaces produites :**
- `buildRows(devices, options)` accepte `options.groups` (un tableau de `Group`, vide par défaut).
- Nouvelle forme de ligne d'en-tête : `{ group, device: null, depth: 0, childCount, onlineChildren, span, expanded, forcedOpen }`.
  - `childCount` et `onlineChildren` comptent les **membres directs** uniquement.
  - `span` = `ipSpan` des membres.
- Un membre (racine + `groupId` valide + `parentKey` nul) devient une ligne `depth: 1` avec `last` ; ses enfants deviennent `depth: 2`, affichés si l'hôte membre est déplié.
- Clé de dépliage d'un groupe : `` `group:${id}` `` dans `expanded`.
- Tri : les membres sont triés entre eux avec le même `cmp` que les racines. Un groupe se place parmi les racines selon son premier membre trié, ou selon son nom quand `sort.col === 'name'`.
- `matches(d, query, groupName?)` : `groupName` est ajouté au texte cherché.
- Visibilité : le groupe s'affiche si au moins un membre (ou un de leurs enfants) passe le filtre et la recherche. Si la recherche correspond au nom du groupe, tous les membres qui passent le filtre sont affichés. Si elle correspond à certains membres seulement, eux seuls sont affichés, et le groupe est ouvert de force (`forcedOpen`).

- [ ] **Étape 1 : tests qui échouent**
  - `groupe libre : en-tête + membres` : 3 ESP dans `g1`, 2 en ligne, `expanded` contient `group:g1` → `rows[0].group.id === 'g1'`, `childCount === 3`, `onlineChildren === 2`, `span === '192.168.1.150 – .152'`, puis 3 lignes `depth: 1`.
  - `groupe replié` : `expanded` vide → une seule ligne pour le groupe.
  - `hôte membre → VM en profondeur 2` : un hôte dans `g1` avec une VM, hôte et groupe dépliés → la VM est en `depth === 2` et n'est pas comptée dans `childCount`.
  - `membre devenu VM ignoré` : un appareil avec `groupId: 'g1'` et `parentKey: 'h'` → il apparaît sous `h` et n'est pas dans le décompte de `g1`.
  - `recherche par nom de groupe` : `query: 'esp'` alors que les membres s'appellent `capteur-1…3` → en-tête et 3 membres affichés, `forcedOpen === true`.
  - `recherche sur un seul membre` : `query: 'capteur-2'` → en-tête et ce seul membre.
  - `filtre en ligne` : groupe entièrement hors ligne et `filter: 'online'` → aucune ligne pour ce groupe.
  - `groupId inconnu` : un appareil avec `groupId: 'zz'` absent de `groups` → affiché comme une racine normale.
- [ ] **Étape 2 :** `cd apps/desktop && node --test ui/tests/table-model.test.js` → ÉCHEC.
- [ ] **Étape 3 : implémenter.**
- [ ] **Étape 4 :** `npm test` → tout passe, y compris les tests existants (le cas sans groupes ne change pas).
- [ ] **Étape 5 :** `git commit -m "feat(desktop): lignes de groupe libre dans le tableau"`

---

### Tâche 4 : glisser-déposer et choix du mode (`selection.js`)

**Fichiers :** modifier `apps/desktop/ui/js/selection.js` et tester dans `apps/desktop/ui/tests/selection.test.js`.

**Interfaces produites :**
- `planDrop(keys, target, devices)` : `target` peut être une clé d'appareil, `null` (zone « sortir ») ou `{ group: id }`.
  - `{ group: id }` → `{ action: 'add-group', id, keys }`, avec seulement les clés racines dont le `groupId` n'est pas déjà `id`. Renvoie `null` si aucune.
  - `null` → `ungroup` pour les clés qui ont un `parentKey` **ou** un `groupId`.
- `defaultGroupMode(keys, devices) → 'free' | 'host'` : `'host'` si la sélection contient un appareil avec `hostOf` ou un appareil qui a déjà des enfants, sinon `'free'`.

- [ ] **Étape 1 : tests qui échouent** : `planDrop sur en-tête de groupe`, `planDrop ignore les VM`, `planDrop null sort d'un groupe libre`, `defaultGroupMode free pour 3 ESP`, `defaultGroupMode host avec un hyperviseur`.
- [ ] **Étape 2 :** `node --test ui/tests/selection.test.js` → ÉCHEC.
- [ ] **Étape 3 : implémenter.**
- [ ] **Étape 4 :** `npm test` → tout passe.
- [ ] **Étape 5 :** `git commit -m "feat(desktop): glisser-déposer vers un groupe libre"`

---

### Tâche 5 : état, actions et rendu du tableau

**Fichiers :** modifier `ui/js/store.js` (`state.groups = new Map()`), `ui/js/main.js` (`knownGroups()` au démarrage, `listen('groups')` → remplace `state.groups` puis `emit('devices-changed', null)`), `ui/js/actions.js`, `ui/js/views/table.js`, `ui/styles/app.css`.

**Interfaces produites (`actions.js`) :** `createGroup(name, icon, color, keys)`, `addToGroup(id, keys)`, `updateGroup(id, patch)`, `deleteGroup(id)`. Chacune renvoie un `GroupChange` en cas de succès, `null` en cas d'échec (avec un toast rouge `Groupe : <erreur>`). Chacune applique `devices` et `groups` à l'état. Si `ignored.length > 0`, elles affichent le toast orange « N machine(s) hébergée(s) ignorée(s) : elles suivent leur hôte ».

- `table.js` :
  - passer `groups: [...state.groups.values()]` à `buildRows` ;
  - rendre la ligne de groupe : icône du groupe dans sa couleur (`set.svg(icon || 'boxes')` + `colorFor({ customColor: color })`), nom, pastille `n/m en ligne` (verte si n = m, orange si 0 < n < m, grise si n = 0), `span` dans la colonne IP, autres colonnes vides ;
  - `data-group="<id>"` au lieu de `data-key` ; triangle de dépliage sur `group:<id>` ;
  - dépôt sur la ligne de groupe → `planDrop(dragging, { group: id }, …)` → `addToGroup` ;
  - ⇧⌘G et la zone de dépôt « sortir » utilisent le nouveau `planDrop(null)`.
  - Le clic sur l'en-tête sélectionne le groupe : `state.selectedGroup = id`, `state.selected = null`, puis `emit('selection-changed')`.
- [ ] **Étape 1 : vérifier dans le navigateur** (rendu DOM, pas de test unitaire) : `cd apps/desktop/ui && python3 -m http.server 8765`. Dans le mock, le groupe « ESP Wi-Fi » affiche « 2/3 en ligne » en orange, se replie, et un appareil glissé dessus y entre.
- [ ] **Étape 2 :** `npm test` → tout passe.
- [ ] **Étape 3 :** `git commit -m "feat(desktop): affichage des groupes libres"`

---

### Tâche 6 : fenêtre ⌘G avec toggle Sans hôte / Avec hôte

**Fichiers :** modifier `apps/desktop/ui/js/views/group-sheet.js`.

- Titre « Grouper ». Contrôle `.segmented` « Sans hôte | Avec hôte », valeur initiale = `defaultGroupMode(keys, devices)`.
- **Avec hôte** : le formulaire actuel, inchangé (lead, liste hôte, « Seront rangés dessous », `groupDevices`).
- **Sans hôte** :
  - liste `Ajouter à` avec « — Nouveau groupe — » puis les groupes existants triés par nom ;
  - si « nouveau » : champ `Nom du groupe` (requis, autofocus) et bouton `Icône et couleur…` qui ouvre la fenêtre Apparence (tâche 7) sur un brouillon local `{ icon, color }` ;
  - « Seront regroupés » liste la sélection, et les machines hébergées apparaissent grisées avec la mention « suit son hôte ».
- Validation : `createGroup` ou `addToGroup`. En cas de succès : `emit('expand', 'group:' + id)`, toast vert « N appareil(s) ajouté(s) à « nom » », puis fermeture.
- ⇧⌘G (`ungroupSelection`) : accepte aussi les membres de groupe libre et appelle `ungroupDevices`.
- [ ] **Étape 1 : vérifier dans le mock** : sélectionner 2 appareils sans groupe, ⌘G. Le mode « Sans hôte » est présélectionné. Créer « Test » : la ligne de groupe apparaît, ouverte. ⌘G sur un hyperviseur : « Avec hôte » est présélectionné.
- [ ] **Étape 2 :** `npm test` → tout passe.
- [ ] **Étape 3 :** `git commit -m "feat(desktop): ⌘G crée des groupes avec ou sans hôte"`

---

### Tâche 7 : panneau groupe dans l'inspecteur et fenêtre Apparence générique

**Fichiers :** modifier `ui/js/views/icon-picker.js`, `ui/js/views/inspector.js`, et les appels existants de `openIconPicker`.

**Interfaces produites :**
- `openAppearance(target)`, avec `target = { title, icon, color, defaultIcon, onIcon(name|null), onColor(name|null), preview() → Node }`.
- `openIconPicker(device)` devient une enveloppe mince qui construit `target` à partir de l'appareil (`setIcon` / `setColor`). Son comportement actuel ne change pas.
- Inspecteur, quand `state.selectedGroup` est défini :
  - en-tête avec icône, nom éditable (`updateGroup(id, { name })` au blur ou à Entrée) et pastille en ligne ;
  - bouton « Apparence… » → `openAppearance` branché sur `updateGroup(id, { icon })` / `{ color }`, avec `""` pour revenir au défaut ;
  - liste des membres (clic = sélectionne l'appareil) ;
  - bouton « Supprimer le groupe » → `deleteGroup(id)`, sans boîte de confirmation (aucun appareil n'est supprimé), avec un toast « Groupe supprimé, N appareil(s) remis à la racine ».
- Si le groupe sélectionné disparaît (événement `groups`), l'inspecteur revient à l'état vide.
- [ ] **Étape 1 : vérifier dans le mock** : clic sur l'en-tête « ESP Wi-Fi » → panneau groupe. Renommer : la ligne du tableau change. Changer l'icône et la couleur : la ligne suit. Supprimer : les 3 appareils reviennent à la racine et l'inspecteur se vide. Vérifier aussi que la fenêtre Apparence d'un **appareil** fonctionne toujours.
- [ ] **Étape 2 :** `npm test && cargo test --workspace` → tout passe.
- [ ] **Étape 3 :** `git commit -m "feat(desktop): édition des groupes libres dans l'inspecteur"`

---

### Tâche 8 : vérification finale dans l'app

- [ ] `./script/build.sh --bundles app`, ouvrir l'.app, scanner le vrai réseau. Créer « ESP Wi-Fi » avec les 3 ESP, relancer un scan et vérifier que le groupe est toujours là. Quitter puis rouvrir l'app et vérifier encore.
- [ ] Mettre à jour `README.md` (section raccourcis : ⌘G) si elle décrit le groupement.
- [ ] `git commit -m "docs: groupes libres"`
