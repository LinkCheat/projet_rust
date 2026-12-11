# Tactical Arena — Chroniques antiques

Projet de synthèse Rust en binôme. GUI SVG isométrique fournie, serveur HTTP local et moteur Rust. Pas de sauvegarde.

## Lancer

Installer Rust stable récent et Cargo, puis `cargo run --release`. Ouvrir http://127.0.0.1:8080. Une seule session locale, commune aux onglets ; deux humains jouent sur le même écran, pas de multijoueur réseau distant.

- Pour chaque camp, choisir le peuple, Humain ou IA, le niveau et le mode de calcul (séquentiel ou Rayon). Cliquer sur Nouvelle bataille. Les réglages prennent effet à la création. La graine facultative reproduit terrain et placement.
- Les 12 unités sont réparties sur les 56 cases praticables sans remise ; aucune zone réservée. Les Bleus commencent. Deux unités de chaque type par camp.
- Sélectionner une unité du camp humain actif, prévisualiser son déplacement, puis attaquer/utiliser une capacité/confirmer le déplacement. Le passage est possible. Les diagonales et les capacités suivent les règles du sujet.
- Les IA jouent automatiquement ; Pause IA arrête l'enchaînement entre tours, pas le calcul en cours. Les niveaux 1/2/3/4/5/6 sont exacts : seules les coupures alpha-bêta et les fins de partie écourtent les branches. Aucune limite de temps ou de nœuds. Les profondeurs 5/6 peuvent prendre énormément de temps sur un plateau complet. Les réglages et la nouvelle bataille sont désactivés pendant un calcul. Pour interrompre réellement un calcul, arrêter le processus serveur (Ctrl+C).

## Tests et mesures

```sh
cargo test
cargo fmt --check
cargo clippy --all-targets
cargo run --release --example benchmark -- 2
cargo run --release --example benchmark -- 6 --endgame
```

Le benchmark compare quatre états et trois répétitions, en séquentiel et parallèle, sans réduction de profondeur. `--endgame` construit des états à deux unités pour les grandes profondeurs. Commencer petit ; noter matériel, threads Rayon, temps médians, accélération, qualité des coups et limites. Ne pas inventer de résultats.

## Architecture

- `model.rs` : contrat JSON, enums des peuples et unités, caractéristiques, contrôleur indépendant de chaque camp.
- `engine.rs` : terrain connexe, placement, BFS, actions, règles et simulation.
- `ai.rs` : fonction d'évaluation, alpha-bêta exact, trait, deux stratégies et fabrique selon le camp courant.
- `service.rs` : contrôle humain/IA, état partagé, révision, sémaphore, spawn_blocking.
- `main.rs` et `web/` : adaptateur HTTP et GUI fournis.
- `tests/rules.rs` : tests de règles, IA et concurrence ; `examples/benchmark.rs` : mesure.

## Squelette

Le squelette ne contient initialement que Romans et Soldier : quatre unités, carte provisoire et aucun coup jouable. Compléter les enums, les statistiques, la génération et le placement, puis les règles, l’évaluation, l’alpha-bêta et les tâches asynchrones. Les autres variantes échouent volontairement avant l'exercice 1. Ne pas modifier le contrat JSON ni la GUI. Voir le sujet.
