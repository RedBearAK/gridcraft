#!/bin/bash
# usage: mutants.sh <name>   builds the mutant on the 1499 worktree, copies the binary, restores
set -u
wt=/home/kris/.cache/gc-enum-r20-1499
f=$wt/crates/calc/src/recalc/pass_host.rs
dest=/tmp/claude-1000/s/416732844879/scratchpad/enum-r20/bins
mkdir -p "$dest"
orig='                held \&\& !(host.first_round \&\& recalculated)'
case "$1" in
  noexempt)   new='                held' ;;
  everyround) new='                held \&\& !recalculated' ;;
  nopython)   new='                held \&\& !(host.first_round \&\& host.exprs.contains_key(\&(sheet, *o)))' ;;
  noexprs)    new='                held \&\& !(host.first_round \&\& host.python.contains_key(\&(sheet, *o)))' ;;
  *) echo "unknown mutant '$1'"; exit 2 ;;
esac
cd "$wt" || exit 1
n=$(grep -c '^                held && !(host.first_round && recalculated)$' "$f")
[ "$n" = 1 ] || { echo "original line found $n times"; exit 1; }
sed -i "s/^$orig\$/$new/" "$f"
git diff --stat
git diff --stat | grep -q pass_host || { echo "mutation not applied"; exit 1; }
git diff | grep '^[-+] ' 
CARGO_TARGET_DIR=/mnt/3TB_HDD/debug_builds/cargo-target/gc-enum-r20-1499 RUSTC_WRAPPER= CARGO_PROFILE_DEV_DEBUG=0 timeout 1500 nice -n 10 cargo test -j 2 -p gridcraft-calc --lib --no-run 2>&1 | grep -E "^error|Executable" | tee /tmp/claude-1000/s/416732844879/scratchpad/enum-r20/build-mutant-$1.log
bin=$(grep -o '/mnt/[^)]*gridcraft_calc-[0-9a-f]*' /tmp/claude-1000/s/416732844879/scratchpad/enum-r20/build-mutant-$1.log | head -1)
[ -n "$bin" ] && cp "$bin" "$dest/mutant-$1-v4.bin"
git checkout -- crates/calc/src/recalc/pass_host.rs
git diff --stat -- crates/calc | grep -q . && echo "RESTORE FAILED" || echo "restored"
ls -la "$dest/mutant-$1-v4.bin"
