#!/bin/sh
# b.sh [g1]: builds the plugin, says only what is wrong
cd "$(dirname "$0")/.."
if [ "$1" = g1 ]; then D="build-g1 G1"; else D="build G2A"; fi
cmd //c "tools\build.cmd $D" > /tmp/questie-build.txt 2>&1 || { grep -E "error|FAILED|LNK|rror:" /tmp/questie-build.txt | sort -u | head -30; exit 1; }
