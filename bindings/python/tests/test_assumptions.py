"""nmax's own Python assumptions (Decision 32): beliefs no test checks, each listed as
`<file>::<name>::nmax_assumption`, reported skipped (the gate's guard in tests/conftest.py keeps
nmax's own assumption skip), and counted by the gate's `nmax-ratchet --file nmax-assumptions`."""

import nmax

xdist_worker_input_before_configure = nmax.assumption(
    "xdist_worker_input_before_configure",
    about="pypi:pytest-xdist 3.x",
    statement=(
        "a pytest-xdist worker's config has `workerinput` set when that worker's "
        "`pytest_configure` hooks run"
    ),
    context=(
        "nmax's plugin refuses a session inside an xdist worker from `pytest_configure` by "
        "`hasattr(config, 'workerinput')` (plugin.py); formed 2026-12-09 from pytest-xdist "
        "v3.8.0's `is_xdist_worker`, which reads it on a config (the source claim in the plan's "
        "'As built: PY5'); where xdist sets it on a worker wasn't read, and xdist isn't a "
        "dependency, so nothing tests it"
    ),
)
