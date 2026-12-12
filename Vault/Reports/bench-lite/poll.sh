#!/bin/bash
# usage: poll.sh TICKET -> prints date, current, status, new step dirs
T=$1; B=D:/AIDP/Vault/Reports/bench-lite
date -u +%H:%M:%S
timeout 30 aidp flow status $T --format json-pretty > $B/s_$T.json 2>&1
grep -E '^  "(status|current)"' $B/s_$T.json
ls -t D:/AIDP/Vault/Pipelines | grep "^$T" | head -4
