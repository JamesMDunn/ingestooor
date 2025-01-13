#!/bin/bash

set -e

SYNC_BRANCH=sync-repos
# If $1 is provided, use it as the branch name
if [ -n "$1" ]; then
  SYNC_BRANCH=$1
fi

SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
cd "$SCRIPT_DIR/.."

COMMON_DIR="libs/step-common-rust"
COMMON_GIT_URL=git@github.com:step-finance/step-common-rust.git

git subtree push --prefix "$COMMON_DIR" "$COMMON_GIT_URL" $SYNC_BRANCH
