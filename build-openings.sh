#!/bin/sh

set -e

pids=
cleanup() {
    # Stop and reap this script's workers before removing their shared lock.
    trap - 0 HUP INT TERM
    for pid in $pids; do
        kill "$pid" 2>/dev/null || :
    done
    for pid in $pids; do
        wait "$pid" 2>/dev/null || :
    done
    rm -f openings.json.lock
}
trap cleanup 0
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

# Wait for every worker, even if one fails, and retain a failure status.
wait_batch() {
    failed=0
    while [ -n "$pids" ]; do
        set -- $pids
        pid=$1
        shift
        echo "wait $pid"
        if ! wait "$pid"; then
            failed=1
        fi
        pids="$*"
    done
    [ "$failed" -eq 0 ]
}

for metric in minlong maxshort minmean shortwins; do
    for dict in short mixed; do
        for mode in strict hard normal; do
            echo "./target/release/wordle-patterns --web-openings --suggestions 32 --effort 64 --$dict --$mode --$metric &"
            ./target/release/wordle-patterns --web-openings --suggestions 32 --effort 64 "--$dict" "--$mode" "--$metric" &
            pids="$pids $!"
        done
    done
    wait_batch
done

# Long-list jobs run individually with their mode-specific effort limits.
for metric in minlong maxshort minmean shortwins; do
    for mode in strict hard normal; do
        case $mode in
            strict) effort=32 ;;
            hard) effort=24 ;;
            normal) effort=16 ;;
        esac
        echo "./target/release/wordle-patterns --web-openings --progress --suggestions 32 --effort $effort --long --$mode --$metric &"
        ./target/release/wordle-patterns --web-openings --progress --suggestions 32 --effort "$effort" --long "--$mode" "--$metric" &
        pids=$!
        wait_batch
    done
done
