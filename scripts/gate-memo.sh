# shellcheck shell=bash
# The gate memo: `just gate` skips a set of suites already passed on a tree.
# A recipe runs, first,
#   source scripts/gate-memo.sh <key>
# (the gate's key names its suites: "gate always ruby") and, as its last
# line, `gate_memo_record`. The memo is
# <git common dir>/nmax-gate-green, one "<key> <tree hash>" line per pass,
# shared by every worktree of the repo. It keys on the tracked content only
# (HEAD's tree on a clean worktree): ignored inputs (node_modules, .venv, the
# machine's toolchains) aren't in the key. A dirty tree (`git status
# --porcelain --untracked-files=normal` not empty, whatever
# status.showUntrackedFiles says) never skips and is never recorded; a pass
# is recorded only if the tree is still clean and the same at the end. A
# tree changed during the run and changed back before its end is recorded:
# only the start and the end are compared.
# NMAX_GATE_FORCE=1 runs a tree that already passed. On a skip it calls the
# recipe's `gate_memo_skipped` first, when there is one (the gate's shows its
# steps as skipped).

_gate_memo_recipe=$1
_gate_memo_file="$(git rev-parse --path-format=absolute --git-common-dir)/nmax-gate-green"
_gate_memo_tree=

# The HEAD tree when the worktree is clean, else nothing.
_gate_memo_clean_tree() {
    [[ -z $(git status --porcelain --untracked-files=normal) ]] && git rev-parse 'HEAD^{tree}'
}

if _gate_memo_tree=$(_gate_memo_clean_tree); then
    if [[ ${NMAX_GATE_FORCE:-} != 1 ]] &&
        grep -qxF "$_gate_memo_recipe $_gate_memo_tree" "$_gate_memo_file" 2>/dev/null; then
        printf 'gate-memo: %s already passed on tree %s; skipped (NMAX_GATE_FORCE=1 runs it)\n' \
            "$_gate_memo_recipe" "$_gate_memo_tree" >&2
        if declare -F gate_memo_skipped >/dev/null; then gate_memo_skipped; fi
        exit 0
    fi
else
    _gate_memo_tree=
    printf "gate-memo: the tree is dirty; %s runs and won't be recorded\n" "$_gate_memo_recipe" >&2
fi

gate_memo_record() {
    local now
    [[ -n $_gate_memo_tree ]] || return 0
    if now=$(_gate_memo_clean_tree) && [[ $now == "$_gate_memo_tree" ]]; then
        grep -qxF "$_gate_memo_recipe $_gate_memo_tree" "$_gate_memo_file" 2>/dev/null ||
            printf '%s %s\n' "$_gate_memo_recipe" "$_gate_memo_tree" >>"$_gate_memo_file"
        printf 'gate-memo: %s recorded as passed on tree %s\n' "$_gate_memo_recipe" "$_gate_memo_tree" >&2
    else
        printf 'gate-memo: the tree changed during the run; %s not recorded\n' "$_gate_memo_recipe" >&2
    fi
}
