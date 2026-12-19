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


srcdir=/usr/lib/$GNU_TRIPLE
dstdir=/usr/lib64
mkdir -p $dstdir

echo "linking from $srcdir to $dstdir"
for src in $srcdir/*; do
    dst="/usr/lib64/$(basename "$src")"
    [ -e "$dst" ] || ln -s "$src" "$dst"
done
