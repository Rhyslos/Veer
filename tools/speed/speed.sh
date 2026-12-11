#!/usr/bin/env bash
# Times the speed programs in tests/speed: each one is run several times and the quickest run
# is kept, as the others were only slowed by the computer doing something else. Each run's
# output is checked against the program's .out file, so a faster Veer that does something
# different is caught.
#
#   tools/speed/speed.sh                    times target/release/veer (build it first)
#   tools/speed/speed.sh old-veer new-veer  times both, side by side, for a before and after
#
# Set RUNS to change how many times each program runs (5 unless given). Times are in
# milliseconds and include starting Veer.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
programs="$root/tests/speed"
runs="${RUNS:-5}"

if [ "$#" -eq 0 ]; then
    set -- "$root/target/release/veer"
fi
for veer in "$@"; do
    if [ ! -x "$veer" ]; then
        echo "There's no veer to run at $veer. Build it first: cargo build --release" >&2
        exit 1
    fi
done

# The quickest of $runs runs of one program, in milliseconds, after checking its output.
quickest() {
    local veer="$1" file="$2"
    # A program's first line may say how to run it: `-- veer run --step 0.016 --frames 600`.
    local flags
    flags="$(head -n 1 "$file" | sed -n 's/^-- veer run \(.*\)$/\1/p')"
    local expected="${file%.vr}.out"
    local best=""
    for _ in $(seq "$runs"); do
        local start end took output
        start="$(date +%s%N)"
        # shellcheck disable=SC2086
        output="$("$veer" run $flags "$file")"
        end="$(date +%s%N)"
        if [ -f "$expected" ] && [ "$output" != "$(cat "$expected")" ]; then
            echo "$(basename "$file") printed something different from $(basename "$expected") with $veer:" >&2
            echo "$output" >&2
            exit 1
        fi
        took=$(( (end - start) / 1000000 ))
        if [ -z "$best" ] || [ "$took" -lt "$best" ]; then
            best="$took"
        fi
    done
    echo "$best"
}

header="| Program |"
line="| --- |"
for veer in "$@"; do
    header="$header $("$veer" --version | head -n 1) |"
    line="$line ---: |"
done
echo "$header"
echo "$line"
for file in "$programs"/*.vr; do
    row="| $(basename "$file" .vr) |"
    for veer in "$@"; do
        row="$row $(quickest "$veer" "$file") ms |"
    done
    echo "$row"
done
