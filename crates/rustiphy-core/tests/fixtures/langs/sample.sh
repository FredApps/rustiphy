#!/usr/bin/env bash
source "$(dirname "$0")/lib/common.sh"
. ./other.sh

readonly MAX_ITEMS=3

# Doc.
# More.
helper() {
  echo "$1"
}

function deploy {
  helper "a" | grep b
  if helper c; then
    curl http://x
  fi
}

deploy "$@"
