#!/bin/bash
# usage: mutants.sh <name>   builds the mutant on the 1499 worktree, copies the binary, restores
# environment: SETTLING_WORKTREE (checkout to mutate; default: the repo this script sits in),
# SETTLING_TARGET_DIR (cargo target dir; default: CARGO_TARGET_DIR, else ${TMPDIR:-/tmp}/settling-target),
# SETTLING_OUT (output folder for logs and bins/; default: ${TMPDIR:-/tmp}/settling-out)
set -u
wt=${SETTLING_WORKTREE:-$(cd "$(dirname "$0")/../.." && pwd)}
target=${SETTLING_TARGET_DIR:-${CARGO_TARGET_DIR:-${TMPDIR:-/tmp}/settling-target}}
out=${SETTLING_OUT:-${TMPDIR:-/tmp}/settling-out}
f=$wt/crates/calc/src/recalc/pass_host.rs
dest=$out/bins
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
CARGO_TARGET_DIR=$target RUSTC_WRAPPER= CARGO_PROFILE_DEV_DEBUG=0 timeout 1500 nice -n 10 cargo test -j 2 -p gridcraft-calc --lib --no-run 2>&1 | grep -E "^error|Executable" | tee "$out/build-mutant-$1.log"
bin=$(grep -o '[^( ]*gridcraft_calc-[0-9a-f]*' "$out/build-mutant-$1.log" | head -1)
[ -n "$bin" ] && cp "$bin" "$dest/mutant-$1-v4.bin"
git checkout -- crates/calc/src/recalc/pass_host.rs
git diff --stat -- crates/calc | grep -q . && echo "RESTORE FAILED" || echo "restored"
ls -la "$dest/mutant-$1-v4.bin"
