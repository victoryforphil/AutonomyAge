#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
engine="${UE_ENGINE:-/mnt/data/engines/Linux_Unreal_Engine_5.8.4/Engine}"
project="$PWD/AshPlume.uproject"
"$engine/Build/BatchFiles/Linux/Build.sh" AshPlumeEditor Linux Development -Project="$project" -WaitMutex -MaxParallelActions=6
if [[ ${1:-} == capture ]]; then
    shift
    exec "$engine/Binaries/Linux/UnrealEditor" "$project" -game -RenderOffscreen -nosound -unattended -NoSplash -ResX=1280 -ResY=720 -windowed -Clean -CapturePlume -PlumeTime=14 "$@"
fi
exec "$engine/Binaries/Linux/UnrealEditor" "$project" -game -windowed -ResX=1440 -ResY=810 -NoSplash "$@"
