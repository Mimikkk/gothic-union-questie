#!/bin/sh
# t.sh <g1|g2> <name> <seconds> steps...
G=$1; N=$2; S=$3; shift 3
L=""; for a in "$@"; do L="$L,'$a'"; done
cd "$(dirname "$0")/.."
powershell -NoProfile -ExecutionPolicy Bypass -Command "& tools/test.ps1 -Game \$env:USERPROFILE\gothic${G#g}-test -Name $N -Seconds $S -Steps ${L#,}"
ls results/$N
