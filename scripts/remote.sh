#!/usr/bin/env bash
# Runs the tools on the rented match server (ssh host "autorts-sim": see
# FIRST_PLAYABLE.md, "The match server").
#
#   scripts/remote.sh sync             copies the tracked files as they are in
#                                      this folder (uncommitted changes too) and
#                                      builds the tools there
#   scripts/remote.sh run ARGS...      runs `tools ARGS...` there and prints it
#   scripts/remote.sh bg NAME ARGS...  the same in the background: output goes to
#                                      ~/runs/NAME.txt there
#   scripts/remote.sh get NAME         prints ~/runs/NAME.txt (so far)
#   scripts/remote.sh wait NAME        waits for that run to finish, then prints it
set -euo pipefail
host=autorts-sim
cd "$(dirname "$0")/.."
case "${1:-}" in
  sync)
    { git ls-files -- . ':!art-tests' ':!.github'; git ls-files --others --exclude-standard -- crates data maps scripts; } | sort -u > "${TEMP:-/tmp}/autorts-files.txt"
    tar -czf - -T "${TEMP:-/tmp}/autorts-files.txt" | ssh "$host" 'mkdir -p ~/autorts ~/runs && find ~/autorts/data/teams -name "*.toml" -delete 2>/dev/null; tar -xzf - -C ~/autorts'
    ssh "$host" '. ~/.cargo/env; cd ~/autorts && cargo build --release -p autorts-tools 2>&1 | tail -3'
    ;;
  run)
    shift
    ssh "$host" "cd ~/autorts && ./target/release/tools $(printf '%q ' "$@")"
    ;;
  bg)
    name=$2; shift 2
    ssh "$host" "cd ~/autorts && rm -f ~/runs/$name.done && nohup sh -c './target/release/tools $(printf '%q ' "$@") > ~/runs/$name.txt 2>&1; touch ~/runs/$name.done' > /dev/null 2>&1 < /dev/null &"
    echo "started $name"
    ;;
  get)
    ssh "$host" "cat ~/runs/$2.txt; test -f ~/runs/$2.done && echo '[done]' || echo '[still running]'"
    ;;
  wait)
    ssh "$host" "while ! test -f ~/runs/$2.done; do sleep 5; done; cat ~/runs/$2.txt"
    ;;
  *)
    sed -n '2,14p' "$0"; exit 1
    ;;
esac
