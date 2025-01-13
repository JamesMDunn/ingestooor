#!/bin/bash

set -e

# Check if branch name is provided
if [ -z "$1" ]; then
  echo "Usage: $0 <branch-name>"
  exit 1
fi

PULL_BRANCH=$1

SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
cd "$SCRIPT_DIR/.."

COMMON_DIR="libs/step-common-rust"
COMMON_GIT_URL=git@github.com:step-finance/step-common-rust.git

git subtree pull --prefix "$COMMON_DIR" "$COMMON_GIT_URL" $PULL_BRANCH --squash
