#!/bin/sh
# Writes the seed corpora (corpus/<target>/), which aren't committed:
#
# - format: every file of tests/corpus (std, core's fixtures and examples,
#   the CLI's and the editor's projects), each with the defaults' config
#   bytes and with every byte set;
# - config: seeds/config, each config as `format.idf` and as
#   `comline-format.kdl`.
#
#   fuzz/seed-corpus.sh [corpus-dir]
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
out=${1:-$here/corpus}
mkdir -p "$out/format" "$out/config"

# The bytes before the file: the language, then the config's (draw::BYTES).
prefix() {
    printf "\\$(printf '%03o' "$1")"
    i=0
    while [ $i -lt 32 ]; do printf "\\$(printf '%03o' "$2")"; i=$((i + 1)); done
}

for f in "$root"/tests/corpus/*; do
    case $f in *.ids) language=0 ;; *.idp) language=1 ;; *) continue ;; esac
    name=$(basename "$f")
    { prefix $language 0; cat "$f"; } > "$out/format/$name.defaults"
    { prefix $language 255; cat "$f"; } > "$out/format/$name.every"
done
for f in "$here"/seeds/config/*; do
    case $f in *.idf) format=0 ;; *.kdl) format=1 ;; *) continue ;; esac
    { printf "\\$(printf '%03o' $format)"; cat "$f"; } > "$out/config/$(basename "$f")"
done
