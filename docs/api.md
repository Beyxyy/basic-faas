# API

Base URL : `http://127.0.0.1:8080`

## GET /healthcheck

Vérifie que l'API et Docker répondent.

- `200 OK` → body `OK`
- `503 Service Unavailable` → Docker ne répond pas

## GET /

- `200 OK` → body `welcome home`

## GET /containers

Liste les conteneurs Docker.

Query params :

| Param | Requis | Description |
|---|---|---|
| `status` | non | filtre par statut (`running`, `exited`, ...) |

- `200 OK` → JSON array de `ContainerSummary`
- `500` → erreur Docker

## POST /up

Exécute une fonction dans un conteneur Docker jetable.

### Body (JSON)

| Champ | Requis | Description |
|---|---|---|
| `image` | **oui** | image Docker (ex: `alpine`) |
| `cmd` | non | commande à exécuter (array de strings). Si absent : commande par défaut de l'image |
| `name` | non | nom du conteneur |
| `platform` | non | plateforme (ex: `linux/amd64`) |

### Réponses

- `200 OK` → résultat de l'exécution :

```json
{
  "container_id": "9a78e229...",
  "exit_code": 0,
  "logs": "hello-faas\n",
  "duration_ms": 851
}
```

- `400 Bad Request` → `image` manquant
- `500 Internal Server Error` → erreur Docker (image inexistante, socket indisponible, ...)
- `504 Gateway Timeout` → exécution > 60s (conteneur tué et supprimé)

### Exemples

```bash
# fonction simple
curl -X POST http://127.0.0.1:8080/up \
  -H 'Content-Type: application/json' \
  -d '{"image":"alpine","cmd":["echo","hello"]}'

# exit code non nul
curl -X POST http://127.0.0.1:8080/up \
  -H 'Content-Type: application/json' \
  -d '{"image":"alpine","cmd":["sh","-c","exit 3"]}'
# → exit_code: 3

# timeout (sleep 120 → 504 après 60s)
curl -X POST http://127.0.0.1:8080/up \
  -H 'Content-Type: application/json' \
  -d '{"image":"alpine","cmd":["sleep","120"]}'
```

### Garanties

- Ressources limitées : 1 CPU / 512 Mo par conteneur
- Timeout : 60 secondes max
- Exécution séquentielle (1 conteneur à la fois)
- Logs : stdout + stderr, tronqués aux 1000 dernières lignes
- Le conteneur est toujours supprimé après l'exécution
