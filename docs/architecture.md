# Architecture

```
main.rs (actix-web, 127.0.0.1:8080)
  └── routes/routes.rs        endpoints HTTP + validation des entrées
        └── services/
              ├── container_viewer_service.rs   GET /containers, /healthcheck
              ├── container_creator_service.rs  POST /up (flow complet)
              └── image_viewer_service.rs       (réservé)
                    └── bollard → /var/run/docker.sock → Docker
```

## Flow `POST /up`

```
mutex (séquentiel, 1 conteneur max)
  → create_container   image + cmd + HostConfig (1 CPU / 512 Mo)
  → start_container
  → poll inspect_container (200ms) jusqu'à !running   [timeout 60s → 504 + stop]
  → logs (stdout+stderr, tail 1000)
  → remove_container (force=true)                      [toujours exécuté]
  → réponse JSON {container_id, exit_code, logs, duration_ms}
```

## Choix structurants

Voir `docs/adr/` pour le détail. Résumé :

- **Poll `inspect_container` plutôt que `wait_container`** : bollard 0.21 transforme un exit code non nul en erreur de stream ; le poll retourne le code proprement.
- **Timeout 60s** : protège le service séquentiel d'un conteneur infini.
- **Séquentiel** : simplicité du POC ; parallélisme = issue future.
- **Cleanup systématique** : `remove force` après chaque run, même en cas d'erreur.
