#!/bin/bash
# Runs the old code and writes down what it computes. See README.md.
set -euo pipefail
cd "$(dirname "$0")/../.."
OUT=$PWD/crates/core/tests/golden; W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
SEED='state += 0x9E3779B97F4A7C15'

# --- C#: poses, toys, bones and the follower
mkdir "$W/cs"; cp tools/golden/csharp/* windows/{Pose,Rig,Follower,Style}.cs "$W/cs"
# The same random numbers as in Rust.
sed -e 's/static readonly Random R = new Random();/public static ulong state; static double Unit() { unchecked { '"$SEED"'UL; ulong z = state; z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9UL; z = (z ^ (z >> 27)) * 0x94D049BB133111EBUL; z ^= z >> 31; return (z >> 11) \/ (double)(1UL << 53); } }/' \
    -e 's/lock (R) return a + (b - a) \* R.NextDouble();/return a + (b - a) * Unit();/' windows/Maths.cs > "$W/cs/Maths.cs"
grep -q 'state +=' "$W/cs/Maths.cs"; ! grep -q NextDouble "$W/cs/Maths.cs"
# Only the moves of the toys. Their drawings need Windows.
sed -e '/\/\/ ---- drawings/,$d' windows/Toys.cs > "$W/cs/Toys.cs"; echo '}' >> "$W/cs/Toys.cs"; sed -i '/^using System.Drawing/d' "$W/cs/Toys.cs"
dotnet run --project "$W/cs" -c Release -- "$OUT"

# --- Swift: capes and superheroes, which the C# app never had
mkdir "$W/sw"; cp tools/golden/swift/*.swift "$W/sw"
for f in Pose Rig; do sed -E '/^import (AppKit|simd)$/d' Sources/$f.swift > "$W/sw/$f.swift"; done
sed -E -e '/^import /d' -e '/^private let sparkShader/,$d' -e 's/\{ \.random\(in: a\.\.\.b\) \}/{ G.range(a, b) }/' -e 's/Bool\.random\(\)/G.coin()/g' Sources/Powers.swift > "$W/sw/Powers.swift"
sed -E -e '/^import /d' -e '/static func random\(\) -> Style/,$d' Sources/Style.swift > "$W/sw/Style.swift"; echo '}' >> "$W/sw/Style.swift"
sed -E -e '/^import /d' -e '/\/\/ ---- drawings/,$d' Sources/Toys.swift > "$W/sw/Toys.swift"; echo '}' >> "$W/sw/Toys.swift"
! grep -q '\.random(' "$W/sw/Powers.swift"
sed -i '1i import Foundation' "$W"/sw/{Powers,Style,Toys}.swift
"${SWIFTC:-swiftc}" -O -o "$W/golden" "$W"/sw/*.swift
"$W/golden" "$OUT"
ls -l "$OUT"
