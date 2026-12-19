# shellcheck shell=bash
# The gate's step timer. A recipe sources it, naming itself (the gate, whose
# steps are top-level, names nothing):
#   source scripts/gate-steps.sh [<recipe>]
# runs each step as `gate_step <name> <command> [args...]`, and calls
# `gate_steps_summary` as its last line. A step's name is prefixed
# `<recipe>/`, so `gate_step vitest ...` in ts-check is `ts-check/vitest`.
#
# Each step prints `gate-time: <name> <N> s` to stderr when it ends (wall
# time, bash's SECONDS: whole seconds on macOS and Linux alike). The times go
# to one file, NMAX_GATE_TIMES, which the first process to time a step
# creates and exports (the owner), so a recipe the gate runs adds its
# sub-steps' times to the gate's own. The owner prints the summary, each
# recipe's sub-steps indented under it, then the total since it sourced this
# file: at `gate_steps_summary`, or when a step fails. A failing step prints
# `gate-time: <name> <N> s, failed (exit <code>)` and exits with its code,
# whatever the process (so the gate's exit is the failing step's).
# `gate_step_skip <name> <reason>` records a step as skipped. The command
# runs in a `||` list, so `set -e` doesn't reach inside a shell function
# given as one; steps are commands.

_gate_steps_prefix=${1:+$1/}
_gate_steps_start=$SECONDS
_gate_steps_owner=

_gate_steps_file() {
    if [[ -z ${NMAX_GATE_TIMES:-} ]]; then
        NMAX_GATE_TIMES=$(mktemp "${TMPDIR:-/tmp}/nmax-gate-times.XXXXXX")
        export NMAX_GATE_TIMES
        _gate_steps_owner=1
    fi
}

gate_step() {
    local name=$_gate_steps_prefix$1 start=$SECONDS rc=0 took status=ok
    shift
    _gate_steps_file
    "$@" || rc=$?
    took=$((SECONDS - start))
    ((rc == 0)) || status=failed
    printf '%s\t%s\t%d\t%d\n' "$name" "$status" "$took" "$rc" >>"$NMAX_GATE_TIMES"
    if ((rc == 0)); then
        printf 'gate-time: %s %d s\n' "$name" "$took" >&2
    else
        printf 'gate-time: %s %d s, failed (exit %d)\n' "$name" "$took" "$rc" >&2
        gate_steps_summary
        exit "$rc"
    fi
}

gate_step_skip() {
    local name=$_gate_steps_prefix$1
    _gate_steps_file
    printf '%s\tskipped\t0\t0\n' "$name" >>"$NMAX_GATE_TIMES"
    printf 'gate-time: %s skipped (%s)\n' "$name" "$2" >&2
}

# The owner's summary; nothing in any other process. Rows come in the order
# their steps ended, a recipe's sub-steps before it; each row takes the rows
# of its sub-steps that came before it, so they print under it.
gate_steps_summary() {
    [[ -n $_gate_steps_owner ]] || return 0
    echo 'gate-time: summary' >&2
    awk -F '\t' '
        {
            name = $1
            t = ($2 == "skipped") ? "skipped" : $3 " s"
            note = ($2 == "failed") ? "  FAILED (exit " $4 ")" : ""
            tmp = name
            depth = gsub(/\//, "", tmp)
            indent = ""
            for (i = 0; i < depth; i++) indent = indent "  "
            block = sprintf("gate-time: %9s  %s%s%s\n", t, indent, name, note)
            m = 0
            for (i = 1; i <= n; i++) {
                if (index(pname[i], name "/") == 1) {
                    block = block pblock[i]
                } else {
                    m++
                    kname[m] = pname[i]
                    kblock[m] = pblock[i]
                }
            }
            for (i = 1; i <= m; i++) {
                pname[i] = kname[i]
                pblock[i] = kblock[i]
            }
            n = m + 1
            pname[n] = name
            pblock[n] = block
        }
        END { for (i = 1; i <= n; i++) printf "%s", pblock[i] }
    ' "$NMAX_GATE_TIMES" >&2
    printf 'gate-time: %9s  total\n' "$((SECONDS - _gate_steps_start)) s" >&2
    rm -f "$NMAX_GATE_TIMES"
    unset NMAX_GATE_TIMES
    _gate_steps_owner=
}
