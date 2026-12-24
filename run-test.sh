#!/bin/bash
# Headless world simulation. run-test.sh <name> <enforce 0|1> [extra game args]
R="$(cd "$(dirname "$0")" && pwd -W)"; G="${CK3_EXE:-C:/Program Files (x86)/Steam/steamapps/common/Crusader Kings III/binaries/ck3.exe}"
n=$1; e=$2; shift 2
mkdir -p "$R/testdata/$n/logs"; cp "${ZOC_DLL:-$R/target/release/zone_of_control.dll}" "$R/testdata/$n/zoc_test.dll" || exit 1
ZOC_FORCE=1 ZOC_ENFORCE=$e ZOC_STATS=1 exec "$R/target/release/zoc-launcher.exe" "$G" "$R/testdata/$n/zoc_test.dll" "-userdir=$R/testdata/$n/" \
  -nographics -skip -automated_test -random_seed=4242 -suppress_error_log "$@" > "$R/testdata/$n/launch.txt" 2>&1
