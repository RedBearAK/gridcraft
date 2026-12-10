#!/bin/bash
# usage: run2319.sh <name> <env assignments...>; runs the 2319 harness with threads 1 and 4
S=/tmp/claude-1000/s/416732844879/scratchpad/enum-r20
name=$1; shift
env GRIDCRAFT_PARALLEL_MIN=1 ENUM_THREADS=1,4 ENUM_PRINT=0 ENUM_OUT=$S/$name.tsv "$@" timeout 2400 nice -n 5 $S/bins/head-2319-v4.bin enum_spill_first_round --nocapture --test-threads=1 > $S/$name.log 2>&1
echo "exit $?" >> $S/$name.log
