# ADR 001 — Flow `POST /up` : séquentiel, timeout 60s, poll inspect

## Contexte

`POST /up` doit exécuter une fonction dans un conteneur Docker et retourner son résultat. Le POC vise la simplicité et la sécurité (0-trust) avant le parallélisme.

## Décisions

1. **Flow** : `create → start → poll inspect (200ms) → logs (tail 1000) → remove force`.
2. **Poll `inspect_container` plutôt que `wait_container`** : bollard 0.21 transforme un exit code non nul en erreur de stream ; le poll retourne `exit_code` proprement.
3. **Timeout 60s** (`tokio::time::timeout`) → 504 + stop + remove. Protège le service d'un conteneur infini.
4. **Séquentiel** : `tokio::sync::Mutex`, 1 conteneur à la fois. Le parallélisme est une évolution future.
5. **Ressources** : 1 CPU / 512 Mo via `HostConfig` (moindre privilège).
6. **Cleanup systématique** : `remove_container(force=true)` exécuté quoi qu'il arrive après le flow.

## Conséquences

- Un conteneur qui boucle bloque le service entier → mitigé par le timeout 60s.
- Latence = durée réelle de la fonction (pas de file d'attente pour l'instant).
- Aucun conteneur résiduel après un run normal.
- Si l'API crash entre start et remove, le conteneur reste orphelin → **limite connue**, sweeper = issue future.

## Statut

Accepté — en vigueur dans `src/services/container_creator_service.rs`.
