#!/bin/sh
# Leaves a marker before serving the key, so the probe knows when the agent first asked for it.
: > "$PEROUN_PROBE_MARKER"
exec "$PEROUN_PROBE_KEY_BIN" "$@"
