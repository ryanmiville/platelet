#!/usr/bin/env bash
# Prints the pictures under $1 as text, as JPEGs of quality $2 (70), for .github/mac/pictures.py to
# take out of a run's log.
set -euo pipefail
cd "$1"
find . -name '*.png' | sort | while read -r png; do
  sips -s format jpeg -s formatOptions "${2:-70}" "$png" --out /tmp/picture.jpg >/dev/null
  echo "picture ${png#./}"
  base64 -i /tmp/picture.jpg -b 4000
  echo "end of picture"
done
