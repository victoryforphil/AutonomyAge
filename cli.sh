#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: ./cli.sh <command>

  setup                         Install the toolchain and fetch Cargo dependencies
  proto sync|install            Install the configured Proto tools
  cargo fetch|check|build|test   Work with the Rust workspace
  sitl build|up|down             Manage the AutonomyAge ArduPilot SITL service
  moon <args...>                 Run Moon directly
EOF
}

project_version() {
  [[ -f .prototools ]] || return 0
  awk -v tool="$1" '
    /^[[:space:]]*\[/ { exit }
    $0 ~ "^[[:space:]]*" tool "[[:space:]]*=" {
      sub(/^[^=]*=[[:space:]]*/, "")
      quote = substr($0, 1, 1)
      if (quote == "\"" || quote == sprintf("%c", 39)) {
        value = substr($0, 2)
        print substr(value, 1, index(value, quote) - 1)
      }
      exit
    }
  ' .prototools
}

ensure_proto() {
  if command -v proto >/dev/null; then
    return
  fi

  local proto_home
  proto_home="${PROTO_HOME:-${XDG_DATA_HOME:+$XDG_DATA_HOME/proto}}"
  proto_home="${proto_home:-$HOME/.proto}"

  if [[ ! -x "$proto_home/bin/proto" ]]; then
    curl -fsSL --proto '=https' https://moonrepo.dev/install/proto.sh |
      bash -s -- 0.65.2 --yes --no-profile
  fi
  export PATH="$proto_home/bin:$PATH"
}

ensure_moon() {
  moon_version="$(project_version moon)"
  moon_version="${moon_version:-2.6.10}"
  if ! proto bin --config-mode local moon "$moon_version" >/dev/null 2>&1; then
    proto install --config-mode local --yes moon "$moon_version"
  fi
}

sync_tools() {
  proto install --config-mode local --yes
  ensure_moon
}

run_moon() {
  ensure_moon
  exec proto run --config-mode local moon "$moon_version" -- "$@"
}

cd -- "$(dirname -- "${BASH_SOURCE[0]}")"

case "${1:-help}:${2-}" in
  help:*|-h:*|--help:*)
    usage
    ;;
  setup:)
    ensure_proto
    sync_tools
    run_moon run autonomyage:fetch
    ;;
  proto:sync|proto:install)
    ensure_proto
    sync_tools
    ;;
  moon:*)
    shift
    ensure_proto
    run_moon "$@"
    ;;
  cargo:fetch|cargo:check|cargo:build|cargo:test)
    target="autonomyage:$2"
    shift 2
    ensure_proto
    run_moon run "$target" "$@"
    ;;
  sitl:build|sitl:up|sitl:down)
    target="sitl:$2"
    shift 2
    ensure_proto
    run_moon run "$target" "$@"
    ;;
  *)
    usage >&2
    exit 2
    ;;
esac
