# Golden numbers

`make.sh` runs the **old** C# and Swift code on Linux and writes what it computes to `crates/core/tests/golden/`. `cargo test -p cat-core` then compares the Rust code with it, number by number.

It needs `dotnet` 8 and `swiftc` 6 (set `SWIFTC` if it is not on the path). Only the old random numbers are replaced, by the same generator that the Rust code uses. This folder goes away together with the old code; the numbers stay.
