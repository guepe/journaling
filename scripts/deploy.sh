#!/bin/sh
# Construit l'application pour arm64 et l'installe sur le téléphone par SSH,
# puis la lance. Usage : scripts/deploy.sh [--clean]
# Adresse modifiable : CARNET_PHONE=192.168.0.50 scripts/deploy.sh
set -eu
cd "$(dirname "$0")/.."
PHONE="${CARNET_PHONE:-192.168.0.222}"

# Le cœur doit passer ses tests avant tout envoi sur le téléphone.
cargo test --quiet -p carnet-core

# --skip-review : le lint OpenStore refuse le nom de paquet (« _ ») ; sans effet sur le téléphone.
# Premier déploiement : le coffre de test fictif est copié s'il n'existe pas encore.
if ! ssh "phablet@$PHONE" 'test -d .local/share/journal.guepewasp/coffre/Journal'; then
  scripts/push-fixtures.sh
fi

clickable build --arch arm64 --non-interactive --skip-review "$@"
clickable install --arch arm64 --ssh "$PHONE" --non-interactive

# Sur Ubuntu Touch 24.04, `lomiri-app-launch` plante à la sortie en SSH alors que l'application
# démarre bien : on ignore ce code de retour et on vérifie le processus.
clickable launch --arch arm64 --ssh "$PHONE" --non-interactive >/dev/null 2>&1 || true
sleep 2
if ssh "phablet@$PHONE" 'pgrep -x journal >/dev/null'; then
  echo "Carnet est lancé sur $PHONE."
else
  echo "Installé sur $PHONE, mais l'application ne tourne pas : voir « clickable logs --ssh $PHONE »." >&2
  exit 1
fi
