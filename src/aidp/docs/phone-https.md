# Accès HTTPS depuis le téléphone (Tailscale)

Le démon `aidp gateway serve` écoute par défaut sur le port `3001` (`src/aidp/crates/aidp-cli/src/args/gateway.rs:56`) et sur l'adresse `127.0.0.1` (`gateway.rs:58`). Il sert l'interface AIDP Studio sur `/`. Quand le launcher active `lan_access`, il démarre avec `--bind 0.0.0.0` (`src/aidp-launcher/src/spec.rs:56-57`) et exige `AIDP_UI_TOKEN`, lu dans `gateway\ui-token.txt` (`src/aidp-launcher/README.md:27`).

Le navigateur du téléphone ouvert sur `http://192.168.x.x:3001` ne donne pas accès au micro. Il bloque `navigator.mediaDevices` hors contexte sécurisé. Le bouton « Dicter » de Studio ne fonctionne donc pas. Il faut une connexion HTTPS ou une origine `localhost`. Tailscale fournit un certificat HTTPS valide pour le nom du PC, ce qui règle le problème sans exposer le port sur le réseau local.

## Pourquoi cette méthode

Tailscale relie le PC et le téléphone dans un réseau privé. `tailscale serve` publie le démon dans ce réseau privé en HTTPS, avec un certificat signé pour `<nom-du-pc>.<tailnet>.ts.net`.

## Étapes

1. Installer Tailscale sur le PC, avec l'installeur officiel de tailscale.com ou `winget install Tailscale.Tailscale`.
2. Installer l'application Tailscale sur le téléphone.
3. Se connecter sur les deux appareils avec le même compte.
4. Dans la console d'administration Tailscale, page DNS, activer MagicDNS et les certificats HTTPS.
5. Sur le PC, lancer le démon AIDP, puis exécuter `tailscale serve --bg 3001`. La commande relaie `https://<nom-du-pc>.<tailnet>.ts.net` vers `http://127.0.0.1:3001`.
6. Sur le téléphone, ouvrir `https://<nom-du-pc>.<tailnet>.ts.net`, puis saisir le jeton de `gateway\ui-token.txt` si Studio le demande.

Vérifier la publication avec `tailscale serve status`. Annuler la publication avec `tailscale serve reset`.

## Remarque sur l'adresse d'écoute

`tailscale serve` joint le démon sur `127.0.0.1`. Un démon lancé avec `--bind 127.0.0.1` convient. Un démon lancé avec `--bind 0.0.0.0` (`lan_access`) convient aussi, car cette adresse inclut la boucle locale. Il ne faut pas lier le démon à une seule adresse du LAN, sinon `tailscale serve` ne l'atteindra pas.
