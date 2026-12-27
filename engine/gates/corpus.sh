#!/bin/bash
# Fetches the stylesheets of the fifteen projects as corpus.txt pins them, 60 MB in all.
# usage: corpus.sh DIRECTORY
set -e
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$1" && cd "$1"
fetch() {
  git init -q "$1" && cd "$1"
  git sparse-checkout set --no-cone '*.scss' '*.sass' '*.css'
  git fetch -q --depth 1 --filter=blob:none "$2" "$3"
  git checkout -q "$3"
}
while read -r name url commit; do
  [ -d "$name" ] || (fetch "$name" "$url" "$commit")
done < "$here/corpus.txt"
(cd adminlte && npm install --silent --no-audit --no-fund bootstrap@5.3.8)
(cd video.js && npm install --silent --no-audit --no-fund videojs-font@4.2.0)
