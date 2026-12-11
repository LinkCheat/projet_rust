# Tactical Arena — Rapport de projet

**Projet Rust – ENSISA IR 3e année – 2026/2027**

**Binôme :** Nicolas BERNARDI, Lucas Runser

**Date :** 11/12/2026

## 1. Introduction

Tactical Arena est un jeu de stratégie au tour par tour opposant deux camps antiques sur une grille isométrique de 8 × 8 cases. Chaque camp peut être humain ou piloté par une intelligence artificielle de difficulté indépendante.

Le projet vise à modéliser les règles, générer des parties reproductibles, rechercher les meilleurs coups avec alpha-bêta, paralléliser le calcul à la racine avec Rayon et l'intégrer à un serveur Tokio/Axum sans bloquer l'interface.

La GUI SVG, les contrats JSON, les routes HTTP principales et le benchmark sont fournis. Ils ont été conservés afin que l'interface reste uniquement un adaptateur graphique et que toutes les règles restent dans le moteur Rust.

## 2. Architecture

Les responsabilités sont réparties comme suit :

- `model.rs` : contrats sérialisables, peuples, unités, équipes, contrôleurs, parties et erreurs.
- `engine.rs` : génération du terrain, placement, mouvements, effets, validation atomique et transitions du jeu.
- `ai.rs` : évaluation, alpha-bêta, stratégies séquentielle/parallèle et choix du contrôleur courant.
- `service.rs` : session partagée, révisions, sémaphore, tâche `spawn_blocking` et validation finale.
- `main.rs` : routes Axum et démarrage du serveur local.
- `tests/rules.rs` : tests du modèle, moteur, IA et concurrence.
- `examples/benchmark.rs` : comparaison séquentielle/parallèle.

Les `enum` représentent des variantes fermées et évitent les valeurs entières ambiguës. `Copy` simplifie leur utilisation comme clés ou paramètres. `PartialEq` permet les comparaisons et les tests. `Serialize` et `Deserialize` rendent les données compatibles avec la GUI sans changer les noms JSON.

Les PV courants sont séparés des statistiques fixes afin de conserver les caractéristiques permanentes de l'unité tout au long de ses dégâts. Le bonus d'un peuple est appliqué dans `People::stats` à chaque création de l'unité, à partir des statistiques de base, sans modifier les autres unités ni accumuler le bonus.

## 3. Règles et moteur

### 3.1 Peuples, unités et carte

Les trois unités possèdent respectivement les statistiques suivantes :

| Type | Déplacement | Attaque | PV | Portée |
|---|---:|---:|---:|---:|
| Soldat | 1 | 2 | 3 | 1 |
| Archer | 1 | 1 | 1 | 3 |
| Cavalier | 2 | 3 | 2 | 1 |

Les huit peuples modifient exactement une caractéristique :

| Peuple | Unité modifiée | Bonus |
|---|---|---|
| Romans | Soldat | PV +1 |
| Carthaginians | Cavalier | PV +1 |
| Persians | Archer | Portée +1 |
| Numidians | Cavalier | Déplacement +1 |
| Greeks | Soldat | Attaque +1 |
| Egyptians | Archer | Attaque +1 |
| Sumerians | Soldat | PV +1 |
| Germans | Soldat | Déplacement +1 |

La carte contient 4 rochers et 4 forêts sur une grille de 64 cases. Les obstacles sont placés aléatoirement puis la connexe des cases praticables est vérifiée par parcours en largeur. Le générateur utilise une graine dérivée pour obtenir des positions reproductibles.

Les 12 unités sont réparties sur les cases praticables restantes avec un mélange global sans remise. Le placement ne réserve aucune zone aux deux camps.

### 3.2 Déplacements et effets

`reachable` utilise BFS et borne les distances par le déplacement de l'unité. Les unités vivantes bloquent les cases occupées et les rochers/forêts bloquent le chemin. Les déplacements diagonaux vérifient les deux cases latérales.

Les effets sont calculés depuis la position provisoire de l'unité, donc un déplacement puis une attaque reste une seule action complète. Les attaques normales utilisent la distance de Chebyshev. La volée garde la portée normale et ajoute un dégât. L'assaut est limité à une distance de 2 et vérifie l'intersection du segment avec les rochers.

### 3.3 Tour composé et atomicité

Une action représente soit `Pass`, soit une activation complète contenant une unité, une destination facultative et un effet. `apply_action` vérifie d'abord que la partie est jouable et que l'action complète appartient à `legal_actions`.

Cette validation précède toute mutation. Ainsi, un mouvement illégal ou une cible invalide ne modifie ni les unités, ni le compteur de tours, ni le camp courant. `apply_legal` réalise ensuite la mutation réelle ou, pour l'IA, une simulation sans historique.

Le passage efface l'identifiant du dernier activé. Toute unité ayant joué lors du tour précédent est indisponible au tour suivant de son camp. Une unité éliminée libère sa case.

### 3.4 Fin de partie

Le vainqueur est retourné par `winner` sous la forme `Option<Team>`. `Result` est utilisé pour distinguer l'état terminal, une action illégale et une éventuelle action incomplète.

Le score est incrémenté à chaque tour individuel. Une victoire détectée au tour 80 prime sur la limite de tours et aucune action n'est proposée après la fin.

## 4. Intelligence artificielle

### 4.1 Évaluation

La fonction `evaluate(game, root)` représente toujours le score du camp racine :

- victoire : +100 000 ou -100 000 ;
- nul : 0 ;
- matériel : 30 pour un soldat, 25 pour un archer, 35 pour un cavalier ;
- PV restants : 8 points par PV ;
- bonus disponible : 3 points ;
- bouclier disponible : 4 points ;
- repos : légère pénalité ;
- position : légère pénalité selon la distance du coin opposé.

Les poids restent modestes comparés à une victoire terminale. L'évaluation doit être antisymétrique : inverser `root` inverse le score.

L'ordre des coups classe passage, garde, déplacement, attaque, volée et assaut. Il ne supprime aucune action et améliore principalement les coupures sans modifier le résultat exact.

### 4.2 Alpha-bêta

À profondeur nulle ou sur un état terminal, `evaluate` est appelée. Sinon, le camp racine maximise la valeur, met à jour `alpha` et coupe si `alpha >= beta`. Le camp adverse minimise, met à jour `beta` puis utilise la même coupure.

Chaque enfant est obtenu par `simulated`, décrémentant la profondeur de 1. Cette recherche est comparée à un minimax sans élagage sur plusieurs états réduits.

À la racine, toutes les actions sont évaluées avec une fenêtre complète. À égalité, la dernière action trouvée est conservée, garantissant un départage déterministe. Les niveaux utilisent les profondeurs 1 à 6 décrites dans le sujet.

### 4.3 Séquentiel et Rayon

Rayon ne parallélise que les actions indépendantes de la racine. Chaque branche reçoit sa propre fenêtre complète et utilise le même alpha-bêta. L'état partagé n'est pas mutable.

Les tests confirment que les modes séquentiel et parallèle choisissent la même action dans les états testés.

## 5. Asynchronisme et concurrence

Le type `Shared` contient une `Arc<Mutex<Session>>` et un sémaphore de capacité 1.

Une demande IA réserve d'abord le sémaphore. Elle vérifie ensuite la révision, le contrôleur du camp courant et l'état de la partie sous verrou. L'état est cloné, puis le mutex est relâché avant `spawn_blocking`.

Le calcul alpha-bêta est exécuté dans une tâche bloquante dédiée. Après son résultat, le service reprend le mutex, vérifie que la révision n'a pas changé et applique uniquement l'action déjà validée.

Ainsi, une action ancienne ne peut pas modifier une partie réinitialisée et deux demandes concurrentes ne peuvent pas provoquer deux coups IA.

Asynchronisme et parallélisme sont distincts : Tokio organise les attentes réseau et les tâches sans exécuter automatiquement tous les calculs sur plusieurs cœurs. Rayon répartit les branches racine sur plusieurs threads.

Le mutex n'est pas conservé pendant la recherche afin d'éviter de bloquer l'API, les mises à jour humaines et les requêtes d'état.

## 6. Tests et validation

La recette couvre notamment :

- les 29 tests fournis ;
- les 5 tests complémentaires ajoutés ;
- les tours composés invalides ;
- les limites de recherche terminale ;
- les révisions obsolètes ;
- les forêts et cases bloquées ;
- la concurrence IA ;
- les contrôleurs humain/humain, humain/IA et IA/IA.

Résultat final : **34 tests réussis sur 34**, tests unitaires et d'intégration inclus.

Commandes de validation :

```sh
cargo test
cargo fmt --check
cargo clippy --all-targets
```

`cargo clippy --all-targets` ne remonte plus d'avertissement.

## 7. Mesures expérimentales

L'environnement de mesure est à compléter : matériel exact, système, nombre de cœurs physiques/logiques et version de Rust.

La reproduction consiste à compiler en mode release et à lancer :

```sh
cargo run --release --example benchmark -- 2
cargo run --release --example benchmark -- 6 --endgame
```

Chaque benchmark compare quatre états sur trois répétitions et conserve les décisions exactes des modes séquentiel/parallèle.

### Résultats enregistrés

Sur 12 threads Rayon :

| Position | Profondeur | Séquentiel médian | Parallèle médian | Accélération |
|---|---:|---:|---:|---:|
| Plateau complet | 2 | 17.2336 ms | 4.598 ms | 3.75× |
| Fin de partie | 6 | 171.5 µs | 250.7 µs | 0.68× |

À profondeur 2, le gain parallèle est significatif sur le plateau complet, avec une accélération proche de 3.75×.

Sur la position réduite de fin de partie à profondeur 6, le coût de création et de synchronisation des tâches Rayon dépasse le gain de calcul. Ce résultat ne signifie pas que Rayon est inefficace dans tous les cas : il illustre qu'un plateau ou arbre très réduit peut bénéficier davantage du séquentiel.

Les profondeurs 5 et 6 sur des plateaux complets peuvent rester très longues, comme annoncé dans le sujet.

## 8. Difficultés, limites et conclusion

[À compléter : difficultés rencontrées pendant le projet.]

[À compléter : limites restantes et pistes d'amélioration.]

La base finale couvre les règles, la recherche exacte, les contrôleurs humains/IA, l'asynchrone Tokio, le parallélisme Rayon et les tests obligatoires. Elle reste sans persistance, comme demandé.

## Ressources

- Sujet `Sujet projet Rust.pdf`.
- Documentation officielle Rust/Cargo.
- Documentation Axum, Tokio, Rayon, Serde et rand utilisées pour les API concernées.
- Toute aide externe utilisée : [à compléter].

## Contribution du binôme

[À compléter : nom de chaque membre, tâches réalisées, revues effectuées.]
