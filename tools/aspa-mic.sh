#!/usr/bin/env bash
set -euo pipefail

# Keep the calling app separate from the desktop speakers.
module_id() {
    pactl list short modules | awk -v module="$1" -v arg="$2" '
      $2 == module { for (i=3;i<=NF;i++) if ($i==arg) print $1 }'
}

if ! pactl info >/dev/null; then
    echo "Start PulseAudio or pipewire-pulse first." >&2
    exit 1
fi
sink=$(module_id module-null-sink sink_name=aspa_output)
mic=$(module_id module-remap-source source_name=aspa_mic)
case "${1:-}" in
    start)
        if [[ -z "$sink" ]]; then
            sink=$(pactl load-module module-null-sink sink_name=aspa_output sink_properties=device.description=Aspa_Output)
            trap 'pactl unload-module "$sink"' ERR
        fi
        if [[ -z "$mic" ]]; then
            pactl load-module module-remap-source master=aspa_output.monitor source_name=aspa_mic \
                source_properties=device.description=Aspa_Mic >/dev/null
        fi
        trap - ERR
        echo "In Aspa, select Aspa_Output. In the call, set the microphone to Aspa_Mic."
        ;;
    stop)
        if [[ -n "$mic" ]]; then pactl unload-module "$mic"; fi
        if [[ -n "$sink" ]]; then pactl unload-module "$sink"; fi
        ;;
    *)
        echo "Usage: aspa-mic start|stop" >&2
        exit 2
        ;;
esac
