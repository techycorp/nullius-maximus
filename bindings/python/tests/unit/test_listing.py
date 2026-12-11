"""What `nmax-ratchet` and `nmax-real-guard` read (the plan's "Ratchet and real-tier guard"; the
counterpart of bindings/node/ts/tests/unit/listing.test.ts), as pure functions: the bins' arguments,
the plugin's listing and outcomes files, the node IDs counted, and the real tier's verdict."""

import json
from random import Random

import pytest
from hypothesis import given
from hypothesis import strategies as st

from nmax._listing import (
    Args,
    Outcomes,
    Refused,
    judge_real_run,
    parse_args,
    read_listing,
    read_outcomes,
    real_tests,
    tail,
    unique,
)

READ = [
    pytest.param([], True, Args(None, ()), id="nothing"),
    pytest.param(["--file", "count"], True, Args("count", ()), id="file"),
    pytest.param(["--file=c/n"], True, Args("c/n", ()), id="file-equals"),
    pytest.param(
        ["--", "-k", "fast", "--file", "x"],
        True,
        Args(None, ("-k", "fast", "--file", "x")),
        id="dashes-first",
    ),
    pytest.param(["--file", "n", "--", "-k", "q"], True, Args("n", ("-k", "q")), id="file-dashes"),
    pytest.param(["--", "-k", "real"], False, Args(None, ("-k", "real")), id="guard-dashes"),
    pytest.param(["-k", "real"], False, Args(None, ("-k", "real")), id="guard-no-dashes"),
    pytest.param(["--file", "n"], False, Args(None, ("--file", "n")), id="guard-has-no-file"),
    pytest.param(["tests/a.py"], True, Args(None, ("tests/a.py",)), id="ratchet-no-dashes"),
    pytest.param(
        ["--file", "n", "-k", "fast", "--file", "x"],
        True,
        Args("n", ("-k", "fast", "--file", "x")),
        id="file-then-pytest-s",
    ),
]


@pytest.mark.parametrize(("argv", "file", "want"), READ)
def test_parse_args_must_read_the_bin_s_options_then_pytest_s(
    argv: list[str], file: bool, want: Args
) -> None:
    assert parse_args(argv, file) == want


@pytest.mark.parametrize(
    "argv", [pytest.param(["--file"], id="no-path"), pytest.param(["--file="], id="empty")]
)
def test_parse_args_must_refuse_a_file_without_a_path(argv: list[str]) -> None:
    assert parse_args(argv, True) == Refused("--file needs a path")


def test_read_listing_must_read_a_json_list_of_node_ids() -> None:
    assert read_listing('["a.py::c::nmax_fast", "a.py::q::nmax_assumption"]') == [
        "a.py::c::nmax_fast",
        "a.py::q::nmax_assumption",
    ]


@pytest.mark.parametrize(
    ("text", "why"),
    [
        pytest.param("{", "isn't JSON", id="not-json"),
        pytest.param('{"a": 1}', "isn't a list of node IDs", id="not-a-list"),
        pytest.param('["a", 1]', "isn't a list of node IDs", id="not-strings"),
    ],
)
def test_read_listing_must_refuse_anything_else(text: str, why: str) -> None:
    assert read_listing(text) == Refused(f"nmax's listing {why}")


def test_read_outcomes_must_read_the_call_outcomes_and_the_modules_skipped_at_collection() -> None:
    text = json.dumps({"ran": {"a.py::c::nmax_real": "passed"}, "skipped": {"b.py": "Skipped: x"}})
    assert read_outcomes(text) == Outcomes({"a.py::c::nmax_real": "passed"}, {"b.py": "Skipped: x"})


@pytest.mark.parametrize(
    ("text", "why"),
    [
        pytest.param("[", "isn't JSON", id="not-json"),
        pytest.param('["a"]', "isn't an object of outcomes", id="a-list"),
        pytest.param('{"ran": {}}', "isn't an object of outcomes", id="no-skipped"),
        pytest.param(
            '{"ran": {"a": 1}, "skipped": {}}', "isn't an object of outcomes", id="ran-int"
        ),
        pytest.param(
            '{"ran": {}, "skipped": []}', "isn't an object of outcomes", id="skipped-list"
        ),
    ],
)
def test_read_outcomes_must_refuse_anything_else(text: str, why: str) -> None:
    assert read_outcomes(text) == Refused(f"nmax's outcomes {why}")


IDS = st.lists(
    st.sampled_from(
        ["a.py::q::nmax_assumption", "a.py::c::nmax_fast", "b.py::q::nmax_assumption", "b.py::t"]
    ),
    max_size=12,
)


@given(IDS, st.randoms())
def test_unique_must_not_depend_on_the_listing_s_order_or_repeats(
    ids: list[str], rnd: Random
) -> None:
    shuffled = [*ids, *ids]
    rnd.shuffle(shuffled)
    assert unique(shuffled) == unique(ids)
    assert set(unique(ids)) == set(ids)
    assert len(unique(ids)) == len(set(ids))


def test_real_tests_must_keep_each_nmax_real_once() -> None:
    ids = ["a.py::c::nmax_real", "a.py::c::nmax_fast", "a.py::c::nmax_real", "a.py::nmax_realm"]
    assert real_tests(ids) == ["a.py::c::nmax_real"]


def test_judge_real_run_must_count_the_listed_tests_when_each_passed_or_failed() -> None:
    listed = ["a.py::c::nmax_real", "b.py::d::nmax_real"]
    ran = {"a.py::c::nmax_real": "passed", "b.py::d::nmax_real": "failed", "x": "skipped"}
    assert judge_real_run(listed, Outcomes(ran, {})) == 2


def test_judge_real_run_must_refuse_naming_each_listed_test_that_didn_t_run() -> None:
    listed = ["a.py::c::nmax_real", "b.py::d::nmax_real", "c.py::e::nmax_real"]
    ran = {"a.py::c::nmax_real": "passed", "b.py::d::nmax_real": "skipped"}
    why = "deselected during the run, or left out when the session stopped early"
    assert judge_real_run(listed, Outcomes(ran, {})) == Refused(
        f"2 of 3 listed real-tier tests didn't run ({why}): b.py::d::nmax_real, c.py::e::nmax_real"
    )


SKIPPED_AT_COLLECTION = [
    pytest.param(
        {"b.py": "Skipped: no sdk"},
        (
            "1 module was skipped at collection, so no real-tier test in it can be listed or "
            "run: b.py (Skipped: no sdk)"
        ),
        id="one",
    ),
    pytest.param(
        {"b.py": "Skipped: no sdk", "c.py": "Skipped: not here"},
        (
            "2 modules were skipped at collection, so no real-tier test in them can be listed or "
            "run: b.py (Skipped: no sdk), c.py (Skipped: not here)"
        ),
        id="two",
    ),
]


@pytest.mark.parametrize(("skipped", "message"), SKIPPED_AT_COLLECTION)
def test_judge_real_run_must_refuse_naming_each_module_skipped_at_collection(
    skipped: dict[str, str], message: str
) -> None:
    listed = ["a.py::c::nmax_real"]
    assert judge_real_run(listed, Outcomes({"a.py::c::nmax_real": "passed"}, skipped)) == Refused(
        message
    )


def test_tail_must_keep_the_last_lines() -> None:
    assert tail("a\nb\nc\n\n", 2) == "b\nc"
    assert tail(json.dumps("x"), 5) == '"x"'
