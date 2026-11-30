#!/usr/bin/env bash
set -eo pipefail
project_dir=$1
sdk_dir=$2
work_dir="$HOME/.cache/skadi/$(basename "$project_dir")"

source "$sdk_dir/export.sh"
mkdir -p "$work_dir"
defaults_changed=0
if ! cmp -s "$project_dir/sdkconfig.defaults" "$work_dir/sdkconfig.defaults"; then
    defaults_changed=1
fi
cp -a "$project_dir/build/esp32-idf/." "$work_dir/"
cp "$project_dir/sdkconfig.defaults" "$work_dir/sdkconfig.defaults"
if [ "$defaults_changed" -eq 1 ] && [ -f "$work_dir/sdkconfig" ]; then
    cp "$work_dir/sdkconfig" "$work_dir/sdkconfig.previous"
    rm -f "$work_dir/sdkconfig"
fi
idf.py -C "$work_dir" build 2>&1 | tee "$project_dir/build/idf-build.log"

destination="$project_dir/build/firmware"
mkdir -p "$destination"
cp "$work_dir/build/bootloader/bootloader.bin" "$destination/"
cp "$work_dir/build/partition_table/partition-table.bin" "$destination/"
cp "$work_dir/build/"*.bin "$work_dir/build/"*.elf "$destination/"
cp "$work_dir/build/flasher_args.json" "$work_dir/build/flash_args" "$destination/"
cp "$work_dir/sdkconfig" "$destination/"
printf 'Firmware package: %s\n' "$destination"
