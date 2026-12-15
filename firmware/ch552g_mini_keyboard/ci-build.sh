#!/usr/bin/env bash
# Builds every firmware variant with arduino-cli (Linux/macOS; used by GitHub Actions).
#   ci-build.sh <version> <out-dir>
# Writes macropad-fw-<version>-<n>key[-dark].hex and manifest.json (read by the web flasher) into <out-dir>.
# Needs arduino-cli on PATH; installs the CH55xDuino core if it is missing.
set -euo pipefail

version=${1:?version}
out=${2:?out dir}
here=$(cd "$(dirname "$0")" && pwd)
fqbn='CH55xDuino:mcs51:ch552:usb_settings=user148,clock=16internal,bootloader_pin=p36,upload_method=usb'
index='https://raw.githubusercontent.com/DeqingSun/ch55xduino/ch55xduino/package_ch55xduino_mcs51_index.json'

if ! arduino-cli core list | grep -q '^CH55xDuino:mcs51'; then
  arduino-cli core update-index --additional-urls "$index"
  arduino-cli core install CH55xDuino:mcs51 --additional-urls "$index"
fi

mkdir -p "$out"
summary=${GITHUB_STEP_SUMMARY:-/dev/null}
echo "| Firmware | Flash | RAM |" >>"$summary"
echo "|---|---|---|" >>"$summary"
entries=()
for keys in 6 3; do
  for rainbow in 1 0; do
    if [ "$rainbow" = 1 ]; then
      suffix='' label="${keys} keys, rainbow without the app" json_rainbow=true
    else
      suffix='-dark' label="${keys} keys, dark LEDs without the app" json_rainbow=false
    fi
    name="macropad-fw-${version}-${keys}key${suffix}.hex"
    flags="-DNUM_KEYS=${keys} -DFALLBACK_RAINBOW=${rainbow}"
    build=$(mktemp -d)
    log=$(arduino-cli compile --fqbn "$fqbn" --build-path "$build" \
      --build-property "compiler.c.extra_flags=${flags}" \
      --build-property "compiler.cpp.extra_flags=${flags}" \
      "$here" 2>&1) || { echo "$log"; exit 1; }
    echo "$log" | grep -E 'Sketch uses|Global variables'
    flash=$(echo "$log" | sed -n 's/^Sketch uses \([0-9]*\) bytes.*/\1/p')
    ram=$(echo "$log" | sed -n 's/^Global variables use \([0-9]*\) bytes.*/\1/p')
    echo "| $name | $flash B | $ram B |" >>"$summary"
    cp "$build/ch552g_mini_keyboard.ino.hex" "$out/$name"
    rm -rf "$build"
    entries+=("{\"file\": \"$name\", \"keys\": $keys, \"rainbow\": $json_rainbow, \"label\": \"$label\"}")
  done
done

{
  echo "{"
  echo "  \"version\": \"$version\","
  echo "  \"variants\": ["
  last=$((${#entries[@]} - 1))
  for i in "${!entries[@]}"; do
    if [ "$i" -lt "$last" ]; then sep=','; else sep=''; fi
    echo "    ${entries[$i]}$sep"
  done
  echo "  ]"
  echo "}"
} >"$out/manifest.json"
