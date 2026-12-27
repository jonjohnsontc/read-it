#!/bin/sh
# Fails unless the tests cover every region and every branch.
# Needs rustup, jq and cargo-llvm-cov.
# @ref LLP 0000.008#the-target — 100% of both, measured with a pinned nightly
set -eu

cd "$(dirname "$0")/.."

nightly="nightly-2026-12-20"
summary=target/coverage-summary.json

rustup toolchain install "$nightly" --profile minimal --component llvm-tools-preview
# `--no-report` keeps the results of earlier runs, which would count deleted tests.
cargo "+$nightly" llvm-cov clean --workspace
cargo "+$nightly" llvm-cov --branch --workspace --locked --no-report
cargo "+$nightly" llvm-cov report --show-missing-lines

failed=0

cargo "+$nightly" llvm-cov report --json --summary-only \
    --fail-under-regions 100 --output-path "$summary" || {
    echo "coverage: regions are below 100%" >&2
    failed=1
}

# cargo-llvm-cov has no minimum for branches. A count of zero means that they were
# not measured, so it fails too.
# @ref LLP 0000.008#what-the-tools-measure
jq -r '.data[0].totals.branches | "coverage: \(.covered) of \(.count) branches"' "$summary"
jq -e '.data[0].totals.branches | .count > 0 and .covered == .count' "$summary" >/dev/null || {
    echo "coverage: branches are below 100%, or were not measured" >&2
    failed=1
}

exit "$failed"
