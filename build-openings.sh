#!/bin/sh

set -e
set -x

for dict in short mixed; do
    for mode in strict hard normal; do
        ./target/release/wordle-patterns --web-openings --suggestions 32 --effort 64 --$dict --$mode
    done
done
wait
./target/release/wordle-patterns --web-openings --progress --suggestions 32 --effort 32 --long --strict
./target/release/wordle-patterns --web-openings --progress --suggestions 32 --effort 24 --long --hard
./target/release/wordle-patterns --web-openings --progress --suggestions 32 --effort 16 --long --normal
