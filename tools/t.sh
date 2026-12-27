#!/bin/sh
# t.sh <g1|g2|a> <name> <seconds> steps...: runs steps in the test copy of a game, see src/Test.cpp
case $1 in a) P=archolos-clean;; *) P="gothic${1#g}-test";; esac
N=$2; S=$3; shift 3
L=""; for a in "$@"; do L="$L,'$a'"; done
cd "$(dirname "$0")/.."
powershell -NoProfile -ExecutionPolicy Bypass -Command "& tools/test.ps1 -Game (Join-Path \$env:USERPROFILE $P) -Name $N -Seconds $S $X -Steps ${L#,}"
ls results/$N
