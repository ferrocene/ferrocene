#!/usr/bin/env bash

# SPDX-License-Identifier: MIT OR Apache-2.0
# SPDX-FileCopyrightText: The Ferrocene Developers

set -exo pipefail

TARGETPLATFORM=$1

if [ "$TARGETPLATFORM" = "linux/amd64" ]; then
    export GNU_TRIPLE=x86_64-linux-gnu
elif [ "$TARGETPLATFORM" = "linux/arm64" ]; then
    export GNU_TRIPLE=aarch64-linux-gnu
else
    echo "Unsupported platform"
    exit 1
fi

mkdir -p /usr/lib64
src=/usr/lib/$GNU_TRIPLE
echo "linking from $src to /usr/lib64"
for p in $src/*; do
    [ -x "$p" ] || ln -s "$p" "/usr/lib64/$(basename "$p")"
done
