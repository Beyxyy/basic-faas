# basic-faas

FaaS (Function as a Service) minimal en Rust : une API HTTP qui exécute des fonctions dans des conteneurs Docker jetables.

## Prérequis

- Rust (edition 2024)
- Docker en cours d'exécution (socket `/var/run/docker.sock`)

## Quickstart

```bash
cargo run          # démarre l'API sur 127.0.0.1:8080
cargo test         # lance les tests (nécessitent Docker)
```

```bash
# santé de l'API + Docker
curl http://127.0.0.1:8080/healthcheck

# exécuter une fonction (conteneur créé, démarré, attendu, loggé, supprimé)
curl -X POST http://127.0.0.1:8080/up \
  -H 'Content-Type: application/json' \
  -d '{"image":"alpine","cmd":["echo","hello-faas"]}'
# → {"container_id":"...","exit_code":0,"logs":"hello-faas\n","duration_ms":851}

# lister les conteneurs
curl "http://127.0.0.1:8080/containers?status=running"
```

## Endpoints

| Méthode | Route | Description |
|---|---|---|
| GET | `/healthcheck` | 200 si Docker répond, 503 sinon |
| GET | `/` | page d'accueil |
| GET | `/containers?status=...` | liste les conteneurs (filtre optionnel) |
| POST | `/up` | exécute une fonction dans un conteneur (voir `docs/api.md`) |

## Architecture

Voir `docs/architecture.md`. En bref : `main.rs` → routes (actix-web) → services → bollard → Docker.

## Capacités et limites de `POST /up`

- Ressources par conteneur : **1 CPU / 512 Mo**
- **Timeout 60s** → réponse 504, conteneur tué et supprimé
- **Exécution séquentielle** : 1 seul conteneur à la fois (mutex)
- Logs retournés : **stdout + stderr, 1000 dernières lignes**
- Nettoyage garanti du conteneur après exécution

### Limites connues

- Pas d'authentification (API locale 127.0.0.1 uniquement)
- Pas de sweeper : si l'API crash entre start et remove, le conteneur reste orphelin
- Pas de parallélisme (séquentiel par design pour le POC)

## Documentation

- [API détaillée](docs/api.md)
- [Architecture](docs/architecture.md)
- [Décisions d'architecture (ADR)](docs/adr/)
- [Changelog](CHANGELOG.md)
