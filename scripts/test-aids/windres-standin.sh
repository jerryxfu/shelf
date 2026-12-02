#!/bin/sh
# Stands in for the Windows resource compiler, to lint for Windows from a Mac.
out=""
while [ $# -gt 0 ]; do
  case "$1" in
    -V) echo "GNU windres (stand-in) 2.40"; exit 0 ;;
    --output) shift; out="$1" ;;
  esac
  shift
done
[ -n "$out" ] && : > "$out"
exit 0
