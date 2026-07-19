#!/bin/sh
set -eu

BASELINE=${FVISION_BUILD_WEEK_BASELINE:-0bbb906}
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$ROOT"

git rev-parse --verify "$BASELINE^{commit}" >/dev/null

HEAD_FULL=$(git rev-parse HEAD)
HEAD_SHORT=$(git rev-parse --short=8 HEAD)
COMMIT_COUNT=$(git rev-list --count "$BASELINE..HEAD")
SHORTSTAT=$(git diff --shortstat "$BASELINE..HEAD")

cat <<EOF
FVision Build Week Evidence
===========================

Baseline:  $BASELINE
Candidate: $HEAD_FULL ($HEAD_SHORT)
Commits after baseline: $COMMIT_COUNT
Range diff: ${SHORTSTAT:-no changes}

Eligible commit range
---------------------
EOF

git log --reverse --format='%h  %aI  %s' "$BASELINE..HEAD"

