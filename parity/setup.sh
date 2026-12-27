#!/bin/bash
# Puts what the checks need into one folder outside of git: sass-spec and the
# type definitions as ../dart-sass.json pins them, `sass`, and Vite. It
# fetches again what has another version.
# usage: setup.sh [WORK_DIR]   (or PARITY_WORK, else ~/.cache/sass-rs)
set -e
pins=$(cat "$(dirname "$0")/../dart-sass.json")
pin() { node -p 'JSON.parse(process.argv[1])[process.argv[2]]' "$pins" "$1"; }
work=${1:-${PARITY_WORK:-$HOME/.cache/sass-rs}}
mkdir -p "$work" && cd "$work"
fetch() {
  [ "$(git -C "$1" rev-parse HEAD 2> /dev/null)" = "$3" ] && return
  git init -q "$1" && git -C "$1" fetch -q --depth 1 "$2" "$3" && git -C "$1" checkout -qf FETCH_HEAD
}
fetch sass-spec https://github.com/sass/sass-spec.git "$(pin sass-spec)"
fetch sass https://github.com/sass/sass.git "$(pin sass)"
install() {
  local folder=$1 && shift
  [ "$(cat "$folder/installed" 2> /dev/null)" = "$*" ] && return
  rm -rf "$folder" && mkdir "$folder" && echo '{"private": true}' > "$folder/package.json"
  (cd "$folder" && npm install --silent --no-audit --no-fund "$@")
  echo "$*" > "$folder/installed"
}
install dart "sass@$(pin version)" "sass-embedded@$(pin version)"
# Vite with what a small project needs, for `tools` and `engine`.
install vite vite@8.4.6 vue@3 @vitejs/plugin-vue bootstrap@5.3.9
[ -d sass-spec/node_modules ] || (cd sass-spec && npm install --silent --no-audit --no-fund)
echo "$work"
