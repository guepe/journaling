#!/bin/sh
# Copie le coffre FICTIF (fixtures/coffre) dans le dossier de données de l'application
# sur le téléphone. Remplace le contenu de ce dossier de test.
set -eu
cd "$(dirname "$0")/.."
PHONE="${CARNET_PHONE:-192.168.0.222}"
DEST=".local/share/journal.guepewasp/coffre"
[ -d fixtures/coffre ] || python3 scripts/make_fixtures.py
ssh "phablet@$PHONE" "rm -rf $DEST && mkdir -p $DEST"
COPYFILE_DISABLE=1 tar --no-xattrs -C fixtures/coffre -cf - . | ssh "phablet@$PHONE" "tar -C $DEST -xf -"
echo "Coffre fictif copié dans ~/$DEST sur $PHONE."
