#!/bin/bash

set -e

SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
cd "$SCRIPT_DIR/.."

COMMON_DIR="libs/step-common-rust"
COMMON_GIT_URL=git@github.com:step-finance/step-common-rust.git

git subtree pull --prefix "$COMMON_DIR" "$COMMON_GIT_URL" sync-repos --squash
