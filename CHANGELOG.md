# Changelog

Format [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/).

## [Unreleased]

### Ajouté
- `POST /up` : flow FaaS complet — create (1 CPU / 512 Mo) → start → attente (exit code, timeout 60s → 504) → logs stdout/stderr (1000 dernières lignes) → remove force. Exécution séquentielle (mutex).
- `cmd` et `platform` paramétrables dans le body de `/up` (plus de commande hardcodée).
- Réponse JSON de `/up` : `{container_id, exit_code, logs, duration_ms}`.
- 10 tests unitaires/intégration (service + routes), `cargo test`.
- Documentation : README, `docs/api.md`, `docs/architecture.md`, ADR 001.

### Corrigé
- Faute de frappe `plateform` → `platform` dans le body de `/up`.
