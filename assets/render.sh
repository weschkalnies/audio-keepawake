#!/usr/bin/env bash
# Erzeugt PNG und ICO aus den SVG-Dateien. Braucht rsvg-convert und ImageMagick.
set -euo pipefail
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT

rsvg-convert -w 256 -h 256 icon.svg -o icon.png

# Im Infobereich zeigt die Farbe der Pfeile den Zustand.
for state in on:3ecf5a off:a0a0a0 waiting:f59e0b; do
  sed -E "s/#(2ec8ff|a6f04a)/#${state#*:}/g" icon-small.svg |
    rsvg-convert -w 64 -h 64 -o "tray-${state%:*}.png"
done

images=()
for size in 16 20 24 32 40 48 64 256; do
  source=icon.svg
  if ((size <= 32)); then source=icon-small.svg; fi
  rsvg-convert -w $size -h $size "$source" -o "$tmp/$size.png"
  images+=("$tmp/$size.png")
done
magick "${images[@]}" icon.ico
