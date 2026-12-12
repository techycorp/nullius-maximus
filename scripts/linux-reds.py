#!/usr/bin/env python
"""Re-sees, on this OS, each clause's red for the ten claim tests whose subject differs by OS.

Temporary: run after the gate has built everything (CI's step after Gate, on the two Linux
runners); deleted before the PR merges. For each perturbation: apply a small edit (an exact
string replace whose anchor occurs once, or a build product swapped for another file), rebuild
what the test needs, run that one test, check it failed with the clause's own assertion text,
then restore every file byte for byte and rebuild back. Then each test file runs unperturbed
and must pass. Exits 1 if any perturbation wasn't red or any file wasn't green.

Usage: python scripts/linux-reds.py [filter ...]   (filters: substrings of "<claim> <clause>";
with a filter, only the matching perturbations run, and no greens).
"""

import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable
from contextlib import ExitStack
from dataclasses import dataclass
from pathlib import Path
from typing import Protocol

ROOT = Path(__file__).resolve().parent.parent
NODE = ROOT / "bindings/node"
PY = ROOT / "bindings/python"
RB = ROOT / "bindings/ruby"
LINUX = sys.platform.startswith("linux")
MISE = ("mise", "exec", "--")
ANSI = re.compile(r"\x1b\[[0-9;?]*[A-Za-z]")

TS_CLAIM = "bindings/node/ts/tests/trusted/addon.claim.test.ts"
PY_EXT_CLAIM = "bindings/python/tests/trusted/test_claim_extension.py"
PY_SIGNAL_CLAIM = "bindings/python/tests/trusted/test_claim_cpython_signal_off_main_thread.py"
RB_EXT_CLAIM = "bindings/ruby/spec/trusted/extension_claim_spec.rb"
GVL_CLAIM = "bindings/ruby/spec/trusted/gvl_claim_spec.rb"
PANIC_CLAIM = "bindings/ruby/spec/trusted/panic_claim_spec.rb"
EXAMPLE_CLAIM = "bindings/ruby/spec/trusted/rspec_example_claim_spec.rb"
REAL_PANIC_CLAIM = "bindings/ruby/spec/trusted/rspec_real_panic_claim_spec.rb"
RUST_CLAIM = "tests/claim_rust_toolchain.rs"

# The toolchain the Rust claim's header saw its wrong worlds with; installed if missing.
OTHER_TOOLCHAIN = "1.92.0"


@dataclass(frozen=True)
class Cmd:
    cwd: Path
    argv: tuple[str, ...]
    env: tuple[tuple[str, str], ...] = ()
    timeout: int = 1800


class Change(Protocol):
    def apply(self) -> bytes: ...
    def restore(self, original: bytes) -> None: ...


@dataclass(frozen=True)
class Edit:
    """An exact string replace in a source file, its anchor occurring once."""

    path: Path
    old: str
    new: str

    def apply(self) -> bytes:
        original = self.path.read_bytes()
        text = original.decode()
        count = text.count(self.old)
        if count != 1:
            raise ValueError(f"anchor occurs {count} times in {self.path.relative_to(ROOT)}")
        self.path.write_text(text.replace(self.old, self.new))
        return original

    def restore(self, original: bytes) -> None:
        restore_bytes(self.path, original, self.path.write_bytes)


@dataclass(frozen=True)
class LateEdit:
    """An Edit whose replacement names a build product, found when it is applied."""

    path: Path
    old: str
    new: Callable[[], str]

    def apply(self) -> bytes:
        return Edit(self.path, self.old, self.new()).apply()

    def restore(self, original: bytes) -> None:
        restore_bytes(self.path, original, self.path.write_bytes)


@dataclass(frozen=True)
class Perturbation:
    claim: str
    clause: str
    changes: tuple[Change, ...]
    run: Cmd
    # Every one must be in the failed run's output; the first names the clause's assertion.
    expect: tuple[str, ...]
    build: Cmd | None = None

    @property
    def name(self) -> str:
        return f"{self.claim} {self.clause}"


def restore_bytes(path: Path, original: bytes, write: Callable[[bytes], object]) -> None:
    _ = write(original)
    if path.read_bytes() != original:
        raise RuntimeError(f"{path} not restored byte for byte")


def child_env(extra: tuple[tuple[str, str], ...]) -> dict[str, str]:
    # NMAX_REAL unset, as rb-check runs.
    base = {k: v for k, v in os.environ.items() if k != "NMAX_REAL"}
    return {**base, **dict(extra)}


def run(cmd: Cmd) -> tuple[int, str]:
    try:
        done = subprocess.run(
            cmd.argv,
            check=False,
            cwd=cmd.cwd,
            env=child_env(cmd.env),
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=cmd.timeout,
        )
    except subprocess.TimeoutExpired as e:
        return -1, f"{(e.stdout or b'').decode(errors='replace')}\n(timed out after {cmd.timeout} s)"
    return done.returncode, ANSI.sub("", done.stdout.decode(errors="replace"))


def tail(out: str, lines: int = 30) -> str:
    return "\n".join(f"    | {line}" for line in out.rstrip().splitlines()[-lines:])


def line_with(text: str, out: str) -> str:
    return next(line.strip() for line in out.splitlines() if text in line)[:300]


def matched(expect: tuple[str, ...], out: str) -> str:
    return " || ".join(dict.fromkeys(line_with(e, out) for e in expect))


def verdict(p: Perturbation, code: int, out: str) -> tuple[bool, str]:
    missing = [e for e in p.expect if e not in out]
    if code == 0:
        return False, f"NOT RED {p.name}: the test passed\n{tail(out)}"
    if missing:
        return False, f"NOT RED {p.name}: exit {code}, but no {missing!r} in its output\n{tail(out)}"
    return True, f"RED {p.name}: {matched(p.expect, out)}"


def rebuild(cmd: Cmd) -> None:
    code, out = run(cmd)
    if code != 0:
        raise RuntimeError(f"the rebuild back failed ({' '.join(cmd.argv)}):\n{tail(out)}")


def perturb(p: Perturbation) -> tuple[bool, str]:
    with ExitStack() as stack:
        # Registered first, so it runs after every restore.
        if p.build is not None:
            _ = stack.callback(rebuild, p.build)
        try:
            for change in p.changes:
                _ = stack.callback(change.restore, change.apply())
        except (OSError, ValueError) as e:
            return False, f"NOT RED {p.name}: the perturbation didn't apply: {e}"
        if p.build is not None:
            code, out = run(p.build)
            if code != 0:
                return False, f"NOT RED {p.name}: the perturbed build failed\n{tail(out)}"
        return verdict(p, *run(p.run))


# --- builds and test commands -------------------------------------------------------------

BUILD_ADDON = Cmd(NODE, (*MISE, "node", "../../scripts/build-addon.mjs"))
BUILD_PY = Cmd(
    PY,
    (*MISE, "uv", "run", "--no-sync", "maturin", "develop", "--release", "--locked", "--features", "local-network"),
)
BUILD_RB = Cmd(RB, (*MISE, "ruby", "scripts/compile.rb"))
BUILD_RB_TEST = Cmd(RB, (*MISE, "bundle", "exec", "ruby", "scripts/build-test-ext.rb"))
BUILD_RUST_TEST = Cmd(ROOT, ("cargo", "test", "--test", "claim_rust_toolchain", "--no-run"))
TS_FILE = TS_CLAIM.removeprefix("bindings/node/")


def vitest_node() -> Cmd:
    return Cmd(NODE, (*MISE, "node_modules/.bin/vitest", "run", TS_FILE))


def vitest_bun() -> Cmd:
    argv = ("bun", "--bun", "node_modules/vitest/vitest.mjs", "run", "--config", "vitest.bun.config.ts", TS_FILE)
    return Cmd(NODE, (*MISE, *argv))


def pytest(claim: str) -> Cmd:
    return Cmd(
        PY, (*MISE, "uv", "run", "--no-sync", "pytest", "-p", "no:randomly", claim.removeprefix("bindings/python/"))
    )


def rspec(claim: str, example: str | None = None) -> Cmd:
    filtered = ("-e", example) if example else ()
    return Cmd(RB, (*MISE, "bundle", "exec", "rspec", claim.removeprefix("bindings/ruby/"), *filtered))


def clause_run(claim: str, clause: str) -> Cmd:
    """The claim's examples tagged `(CLAUSE)` in their names."""
    return rspec(claim, f"({clause})")


def proc_macro_library(crate: str) -> Path:
    """A proc-macro crate's library from the gate's release build: a loadable shared library
    that isn't an extension (the TS and Python claims' headers' non-addon world)."""
    suffix = "dylib" if sys.platform == "darwin" else "so"
    found = sorted((ROOT / "target/release/deps").glob(f"lib{crate}-*.{suffix}"))
    if not found:
        raise ValueError(f"no lib{crate}-*.{suffix} in target/release/deps")
    return found[0]


def non_addon() -> Path:
    """napi-derive's proc-macro library copied to target/linux-reds/non-addon.node: Node and Bun
    load a native module only by the `.node` extension."""
    copy = ROOT / "target/linux-reds/non-addon.node"
    copy.parent.mkdir(parents=True, exist_ok=True)
    _ = shutil.copyfile(proc_macro_library("napi_derive"), copy)
    return copy


# --- the perturbations --------------------------------------------------------------------


def ts_perturbations() -> list[Perturbation]:
    runtimes = [
        # The header's control world: the test loading a non-addon library renamed `.node`; each
        # runtime's loader message. (The shipped addon can't be the one replaced: ts/src/native.ts
        # loads it when the test imports it, so the file would fail before its assertion.)
        ("Node", vitest_node(), "Module did not self-register"),
        ("Bun", vitest_bun(), "symbol 'napi_register_module_v1' not found"),
    ]
    no_napi = Edit(NODE / "src/lib.rs", "#[napi]\npub fn table_of_runs(", "pub fn table_of_runs(")
    load = [
        Perturbation(
            TS_CLAIM,
            f"load ({name})",
            (
                LateEdit(
                    NODE / TS_FILE, "loaded = loadAddon(ADDON_PATH);", lambda: f'loaded = loadAddon("{non_addon()}");'
                ),
            ),
            cmd,
            (message, "to be 'loaded'"),
        )
        for name, cmd, message in runtimes
    ]
    exports = [
        Perturbation(
            TS_CLAIM,
            f"exports ({name})",
            (no_napi,),
            cmd,
            ("to strictly equal", '-     "tableOfRuns",'),
            build=BUILD_ADDON,
        )
        for name, cmd, _ in runtimes
    ]
    return [*load, *exports]


def py_perturbations() -> list[Perturbation]:
    source = PY / "src/source.rs"
    return [
        # The header's control world: a non-extension library (pyo3-macros') as the copy's `_core`.
        Perturbation(
            PY_EXT_CLAIM,
            "load",
            (
                LateEdit(
                    PY / "tests/trusted/test_claim_extension.py",
                    "extension = package_copy(tmp_path, CORE)",
                    lambda: f'extension = package_copy(tmp_path, Path("{proc_macro_library("pyo3_macros")}"))',
                ),
            ),
            pytest(PY_EXT_CLAIM),
            ("dynamic module does not define module export function (PyInit__core)", "== 'loaded'"),
        ),
        Perturbation(
            PY_EXT_CLAIM,
            "exports",
            (Edit(PY / "src/lib.rs", "    #[pyfunction]\n    fn table_of_runs(", "    fn table_of_runs("),),
            pytest(PY_EXT_CLAIM),
            ('>       assert got["exports"] == sorted(', "!= ['table_of_runs', 'builtin_function_or_method']"),
            build=BUILD_PY,
        ),
        # The header's stand-in (1): the binding's cancel check cancels after one fetch.
        Perturbation(
            PY_SIGNAL_CLAIM,
            "(1) off-main-thread call not ended",
            (
                Edit(
                    source,
                    "    let cancelled = || {\n",
                    "    let checks = std::sync::atomic::AtomicUsize::new(0);\n"
                    "    let cancelled = || {\n"
                    "        if checks.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= 1 {\n"
                    "            return true;\n"
                    "        }\n",
                ),
            ),
            pytest(PY_SIGNAL_CLAIM),
            ("assert ['/a'] == ['/a', '/b', '/c']",),
            build=BUILD_PY,
        ),
        # The header's stand-in (2): the binding raises KeyboardInterrupt after the fetches.
        Perturbation(
            PY_SIGNAL_CLAIM,
            "(2) the call returns its result",
            (
                Edit(
                    source,
                    "        Ok(Ran { block, verdict }) => Ok(judged(&header, block, verdict)),",
                    '        Ok(Ran { .. }) => Err(pyo3::exceptions::PyKeyboardInterrupt::new_err("after the fetches")),',
                ),
            ),
            pytest(PY_SIGNAL_CLAIM),
            ("== {'green': True}", "{'worker': {'raised': 'KeyboardInterrupt'}"),
            build=BUILD_PY,
        ),
    ]


# dlopen's message for a file that isn't a library: glibc's on Linux, dyld's on macOS.
NOT_A_LIBRARY = "invalid ELF header" if LINUX else "not valid mach-o file"


def rb_extension_perturbations() -> list[Perturbation]:
    return [
        # A non-library file in place of the copy's bundle.
        Perturbation(
            RB_EXT_CLAIM,
            "LOADS",
            (
                Edit(
                    RB / "spec/trusted/extension_claim_spec.rb",
                    "      FileUtils.cp_r(lib, @copy)\n",
                    "      FileUtils.cp_r(lib, @copy)\n"
                    '      File.write(File.join(@copy, "nmax", bundle), "not an extension\\n" * 64)\n',
                ),
            ),
            # A short temp dir, so the message RSpec prints, cut to 200 characters, keeps dlopen's reason.
            Cmd(RB, clause_run(RB_EXT_CLAIM, "LOADS").argv, env=(("TMPDIR", "/tmp"),)),
            ('expected: "loaded"', NOT_A_LIBRARY),
        ),
        Perturbation(
            RB_EXT_CLAIM,
            "EXPORTS",
            (
                Edit(
                    RB / "ext/nmax/src/lib.rs",
                    '    native.define_module_function("table_of_runs", function!(table_of_runs, 2))?;\n',
                    "",
                ),
            ),
            clause_run(RB_EXT_CLAIM, "EXPORTS"),
            ("expected: [[", '"table_of_runs"'),
            build=BUILD_RB,
        ),
    ]


def gvl_perturbations() -> list[Perturbation]:
    """The header's worlds, in the test bundle (ext/nmax with local-network) the specs load."""
    gvl, source = RB / "ext/nmax/src/gvl.rs", RB / "ext/nmax/src/source.rs"
    return [
        # The GVL held through the call: the function run directly, not through rb_thread_call_without_gvl2.
        Perturbation(
            GVL_CLAIM,
            "RELEASED (GVL held)",
            (
                Edit(
                    gvl,
                    "        rb_sys::rb_thread_call_without_gvl2(\n"
                    "            Some(trampoline(&state)),\n"
                    "            &mut state as *mut _ as *mut c_void,\n"
                    "            Some(unblock_with::<U>),\n"
                    "            unblock as *const U as *mut c_void,\n"
                    "        );\n",
                    "        let _ = unblock;\n        trampoline(&state)(&mut state as *mut _ as *mut c_void);\n",
                ),
            ),
            clause_run(GVL_CLAIM, "RELEASED"),
            ('got: {"no result"=>',),
            build=BUILD_RB_TEST,
        ),
        Perturbation(
            GVL_CLAIM,
            "RAISES (cancel check ignored)",
            (Edit(source, "    let check = || cancelled.load(Ordering::SeqCst);\n", "    let check = || false;\n"),),
            clause_run(GVL_CLAIM, "RAISES"),
            ('got: {"green"=>nil, "hits"=>{"/a"=>1, "/b"=>1}',),
            build=BUILD_RB_TEST,
        ),
        Perturbation(
            GVL_CLAIM,
            "RAISES (loop without thread_check_ints)",
            (
                Edit(
                    source,
                    "            return Ok(done);\n        }\n        ruby.thread_check_ints()?;\n    }\n",
                    "            return Ok(done);\n        }\n        let _ = ruby;\n    }\n",
                ),
            ),
            clause_run(GVL_CLAIM, "RAISES"),
            ('got: {"no result"=>',),
            build=BUILD_RB_TEST,
        ),
        Perturbation(
            GVL_CLAIM,
            "WAKEUP (raise on every cancelled attempt)",
            (
                Edit(
                    source,
                    "        ruby.thread_check_ints()?;\n    }\n}\n",
                    "        ruby.thread_check_ints()?;\n"
                    '        return Err(Error::new(ruby.exception_runtime_error(), "cancelled attempt"));\n'
                    "    }\n}\n",
                ),
            ),
            clause_run(GVL_CLAIM, "WAKEUP"),
            ('"raised"=>"cancelled attempt"',),
            build=BUILD_RB_TEST,
        ),
        Perturbation(
            GVL_CLAIM,
            "DEFERRED (raise after git when an interrupt is pending)",
            (
                Edit(
                    source,
                    "    })?;\n    ruby.thread_check_ints()?;\n",
                    "    })?;\n    ruby.thread_check_ints()?;\n"
                    "    let _: magnus::Value = ruby.eval(\"raise 'raised in the block' if Thread.pending_interrupt?\")?;\n",
                ),
            ),
            clause_run(GVL_CLAIM, "DEFERRED"),
            ('got: {"green"=>nil, "hits"=>{}, "judged"=>false',),
            build=BUILD_RB_TEST,
        ),
    ]


PROBE = RB / "spec/fixtures/panic_probe"
# The probe built with panic=abort: nothing unwinds, so magnus can't guard the export (SIGABRT).
ABORT = Edit(
    PROBE / "extconf.rb",
    'r.env = { "MACOSX_DEPLOYMENT_TARGET" => "11.0" }',
    'r.env = { "MACOSX_DEPLOYMENT_TARGET" => "11.0", "CARGO_PROFILE_RELEASE_PANIC" => "abort" }',
)
# The probe catches its own panic and returns: the swallow world.
SWALLOW = Edit(
    PROBE / "src/lib.rs",
    '    panic!("{message}")\n',
    '    std::panic::catch_unwind(|| -> String { panic!("{message}") }).unwrap_or(message)\n',
)
# The probe catches its own panic and raises RuntimeError: an ordinary exception.
RUNTIME = Edit(
    PROBE / "src/lib.rs",
    'fn panic_with(message: String) -> String {\n    panic!("{message}")\n}\n',
    "fn panic_with(ruby: &Ruby, message: String) -> Result<String, Error> {\n"
    '    std::panic::catch_unwind(|| -> String { panic!("{message}") })\n'
    "        .map_err(|_| Error::new(ruby.exception_runtime_error(), message.clone()))\n"
    "}\n",
)
WEBMOCK_STATE = RB / "lib/nmax/webmock_state.rb"
# Strict mode's state and net-connect frames restoring without `ensure`.
NO_ENSURE = (
    Edit(
        WEBMOCK_STATE,
        "      saved = state\n      begin\n        yield\n      ensure\n        restore(saved)\n      end\n",
        "      saved = state\n      result = yield\n      restore(saved)\n      result\n",
    ),
    Edit(
        WEBMOCK_STATE,
        "      begin\n        ::WebMock.allow_net_connect!\n        yield\n      ensure\n"
        '        saved.each { |s, value| config.public_send(:"#{s}=", value) }\n      end\n',
        "      ::WebMock.allow_net_connect!\n      result = yield\n"
        '      saved.each { |s, value| config.public_send(:"#{s}=", value) }\n      result\n',
    ),
)
BOTH = "2 examples, 2 failures"
# These examples give their assertion a custom message (the child's stderr), which RSpec prints
# instead of expected/got: their red is matched by the failing assertion's line RSpec quotes, and
# for *FAILS by its diff's received rows.
PATH_FAILS_SITE = "expect(outcomes(setup)&.first(3)).to eq("
REAL_FAILS_SITE = "expect(outcomes(setup)&.first(2)).to eq("
GOES_ON_SITE = "Failure/Error: expect([status.termsig, status.exitstatus]).to eq([nil, 1]), stderr(setup)"
FATAL_BOOM = 'expected: "[\\"fatal\\",\\"boom\\"]"'


def panic_perturbations() -> list[Perturbation]:
    """Each spec builds the panic probe itself (PanicProbe.build! in before(:context)): the run
    compiles the perturbed probe, and the next run, at the latest the greens, the restored one."""
    inside = "a binding panic inside an example"
    return [
        Perturbation(
            PANIC_CLAIM, "RAISES (panic=abort)", (ABORT,), clause_run(PANIC_CLAIM, "RAISES"), (FATAL_BOOM, "got: nil")
        ),
        Perturbation(
            PANIC_CLAIM,
            "RAISES (swallowed)",
            (SWALLOW,),
            clause_run(PANIC_CLAIM, "RAISES"),
            (FATAL_BOOM, 'got: "\\"returned\\""'),
        ),
        Perturbation(
            PANIC_CLAIM,
            "RAISES (RuntimeError)",
            (RUNTIME,),
            clause_run(PANIC_CLAIM, "RAISES"),
            (FATAL_BOOM, 'got: "[\\"RuntimeError\\",\\"boom\\"]"'),
        ),
        Perturbation(
            PANIC_CLAIM,
            "UNRESCUED (RuntimeError)",
            (RUNTIME,),
            clause_run(PANIC_CLAIM, "UNRESCUED"),
            ('expected: ["", 1, 1]', "rescued RuntimeError"),
        ),
        Perturbation(
            PANIC_CLAIM,
            "LIVES (panic=abort)",
            (ABORT,),
            clause_run(PANIC_CLAIM, "LIVES"),
            ('expected: [nil, 0, "alive"]', "got: [6, nil"),
        ),
        Perturbation(
            EXAMPLE_CLAIM,
            "FAILS (swallowed)",
            (SWALLOW,),
            rspec(EXAMPLE_CLAIM, f"{inside} fails the"),
            ('expected: ["failed", "fatal", "boom"]', 'got: ["passed", nil, nil]'),
        ),
        Perturbation(
            EXAMPLE_CLAIM,
            "FAILS (RuntimeError)",
            (RUNTIME,),
            rspec(EXAMPLE_CLAIM, f"{inside} fails the"),
            ('expected: ["failed", "fatal", "boom"]', 'got: ["failed", "RuntimeError", "boom"]'),
        ),
        Perturbation(
            EXAMPLE_CLAIM,
            "GOES_ON (panic=abort)",
            (ABORT,),
            rspec(EXAMPLE_CLAIM, f"{inside} runs the"),
            ("expected: [nil, 1]", "got: [6, nil]"),
        ),
        Perturbation(
            EXAMPLE_CLAIM,
            "PATH_FAILS (swallowed)",
            (SWALLOW,),
            clause_run(EXAMPLE_CLAIM, "PATH_FAILS"),
            (PATH_FAILS_SITE, '"clause_panics nmax_fast", "passed", nil, nil]', BOTH),
        ),
        Perturbation(
            EXAMPLE_CLAIM,
            "PATH_FAILS (RuntimeError)",
            (RUNTIME,),
            clause_run(EXAMPLE_CLAIM, "PATH_FAILS"),
            (PATH_FAILS_SITE, '"clause_panics nmax_fast", "failed", "Nmax::Red"', BOTH),
        ),
        Perturbation(
            EXAMPLE_CLAIM,
            "PATH_GOES_ON (panic=abort)",
            (ABORT,),
            clause_run(EXAMPLE_CLAIM, "PATH_GOES_ON"),
            (GOES_ON_SITE, BOTH),
        ),
        Perturbation(
            EXAMPLE_CLAIM,
            "SKIPS_RESCUE (RuntimeError)",
            (RUNTIME,),
            clause_run(EXAMPLE_CLAIM, "SKIPS_RESCUE"),
            ('expected: {"clause"=>false, "judge"=>true}', 'got: {"clause"=>true', BOTH),
        ),
        Perturbation(
            REAL_PANIC_CLAIM,
            "REAL_FAILS (swallowed)",
            (SWALLOW,),
            clause_run(REAL_PANIC_CLAIM, "REAL_FAILS"),
            (REAL_FAILS_SITE, '"body_panics nmax_real", "passed", nil, nil]', BOTH),
        ),
        Perturbation(
            REAL_PANIC_CLAIM,
            "REAL_FAILS (RuntimeError)",
            (RUNTIME,),
            clause_run(REAL_PANIC_CLAIM, "REAL_FAILS"),
            (REAL_FAILS_SITE, '"body_panics nmax_real", "failed", "Nmax::Red"', BOTH),
        ),
        Perturbation(
            REAL_PANIC_CLAIM,
            "REAL_GOES_ON (panic=abort)",
            (ABORT,),
            clause_run(REAL_PANIC_CLAIM, "REAL_GOES_ON"),
            (GOES_ON_SITE, BOTH),
        ),
        Perturbation(
            REAL_PANIC_CLAIM,
            "REAL_UNCLOSED (RuntimeError)",
            (RUNTIME,),
            clause_run(REAL_PANIC_CLAIM, "REAL_UNCLOSED"),
            ('expected: {"body_panics"=>false, "ordinary"=>true, "probe_panics"=>false}', 'got: {"body_panics"=>true'),
        ),
        Perturbation(
            REAL_PANIC_CLAIM,
            "WEBMOCK_CLOSES (strict mode without ensure)",
            NO_ENSURE,
            clause_run(REAL_PANIC_CLAIM, "WEBMOCK_CLOSES"),
            ('expected: {"body_panics"=>true, "ordinary"=>true, "probe_panics"=>true}', 'got: {"body_panics"=>false'),
        ),
    ]


RUST_TEST = ROOT / "tests/claim_rust_toolchain.rs"


def rust_perturbations(binary: Path, shim_path: str) -> list[Perturbation]:
    """Each run is the prebuilt test binary, so a perturbed rust-toolchain.toml or PATH reaches
    only the test's own rustup calls, not cargo; a test-source edit rebuilds it first."""
    direct = Cmd(ROOT, (str(binary),))
    return [
        Perturbation(
            RUST_CLAIM,
            "(1) names the pinned toolchain",
            (Edit(ROOT / "rust-toolchain.toml", 'channel = "1.99.1"', f'channel = "{OTHER_TOOLCHAIN}"'),),
            direct,
            (f"the active toolchain is {OTHER_TOOLCHAIN}-", "not 1.99.1"),
        ),
        Perturbation(
            RUST_CLAIM,
            "(2) the file is the reason (RUSTUP_TOOLCHAIN left set)",
            (
                Edit(
                    RUST_TEST,
                    '        .current_dir(dir)\n        .env_remove("RUSTUP_TOOLCHAIN");\n',
                    "        .current_dir(dir);\n",
                ),
            ),
            Cmd(ROOT, (str(binary),), env=(("RUSTUP_TOOLCHAIN", "1.99.1"),)),
            ("the reason isn't the root's rust-toolchain.toml", "overridden by environment variable"),
            build=BUILD_RUST_TEST,
        ),
        # Outside the repo rustup falls back to its default toolchain, so this needs one set.
        Perturbation(
            RUST_CLAIM,
            "(3) found from bindings/ruby/ (run outside the repo)",
            (
                Edit(
                    RUST_TEST,
                    'active(&root().join("bindings/ruby"), "active-rb")',
                    'active(&std::env::temp_dir(), "active-rb")',
                ),
            ),
            direct,
            ("from bindings/ruby/, rustup doesn't find the root's file", "(default)"),
            build=BUILD_RUST_TEST,
        ),
        Perturbation(
            RUST_CLAIM,
            f"(4) the proxy runs it (RUSTUP_TOOLCHAIN={OTHER_TOOLCHAIN} to the proxy alone)",
            (
                Edit(
                    RUST_TEST,
                    '        .current_dir(root())\n        .env_remove("RUSTUP_TOOLCHAIN");\n',
                    f'        .current_dir(root())\n        .env("RUSTUP_TOOLCHAIN", "{OTHER_TOOLCHAIN}");\n',
                ),
            ),
            direct,
            (f"the proxy ran rustc {OTHER_TOOLCHAIN}", "not rustc 1.99.1"),
            build=BUILD_RUST_TEST,
        ),
        # The header's control world: a shim dir first on PATH, `rustup` and `rustc` links to one
        # file that isn't rustup (as mise's shims are), which runs the real rustup.
        Perturbation(
            RUST_CLAIM,
            "control (rustup and rustc linked to one non-rustup file, first on PATH)",
            (),
            Cmd(ROOT, (str(binary),), env=(("PATH", shim_path),)),
            (", not rustup",),
        ),
    ]


def rust_test_binary() -> Path:
    """The claim's test executable, built now with the unperturbed tree."""
    code, out = run(Cmd(ROOT, (*BUILD_RUST_TEST.argv, "--message-format=json")))
    found = re.findall(r'"executable":"([^"]+claim_rust_toolchain[^"]*)"', out)
    if code != 0 or not found:
        raise RuntimeError(f"building the Rust claim test failed:\n{tail(out)}")
    return Path(found[-1])


def rustup_shims(into: Path) -> str:
    """`into` holding `rustup` and `rustc` as links to `shim`, a script running the real rustup;
    returns the PATH with `into` first."""
    real = shutil.which("rustup")
    if real is None:
        raise RuntimeError("no rustup on PATH")
    shim = into / "shim"
    _ = shim.write_text(f'#!/bin/sh\nexec "{real}" "$@"\n')
    shim.chmod(0o755)
    _ = [(into / name).symlink_to(shim) for name in ("rustup", "rustc")]
    return f"{into}{os.pathsep}{os.environ.get('PATH', '')}"


def ensure_other_toolchain() -> None:
    """CI installs only the pinned channel; the image's rustup may hold others."""
    code, out = run(Cmd(ROOT, ("rustup", "toolchain", "list")))
    print(f"rustup toolchains here: {', '.join(out.strip().splitlines())}", flush=True)
    if code == 0 and any(line.startswith(f"{OTHER_TOOLCHAIN}-") for line in out.splitlines()):
        return
    # With the file's components too, so the only difference from the pinned toolchain is the channel.
    install = (
        "rustup",
        "toolchain",
        "install",
        OTHER_TOOLCHAIN,
        "--profile",
        "minimal",
        "--component",
        "rustfmt,clippy",
    )
    print(f"installing {OTHER_TOOLCHAIN} for the Rust claim's wrong worlds: {' '.join(install)}", flush=True)
    code, out = run(Cmd(Path(tempfile.gettempdir()), install))
    if code != 0:
        raise RuntimeError(f"installing {OTHER_TOOLCHAIN} failed:\n{tail(out)}")


# --- greens -------------------------------------------------------------------------------


def greens() -> list[tuple[str, Cmd]]:
    ruby = (RB_EXT_CLAIM, GVL_CLAIM, PANIC_CLAIM, EXAMPLE_CLAIM, REAL_PANIC_CLAIM)
    return [
        (f"{TS_CLAIM} (Node)", vitest_node()),
        (f"{TS_CLAIM} (Bun)", vitest_bun()),
        (PY_EXT_CLAIM, pytest(PY_EXT_CLAIM)),
        (PY_SIGNAL_CLAIM, pytest(PY_SIGNAL_CLAIM)),
        *[(claim, rspec(claim)) for claim in ruby],
        (RUST_CLAIM, Cmd(ROOT, ("cargo", "test", "--test", "claim_rust_toolchain"))),
    ]


def green(name: str, cmd: Cmd) -> tuple[bool, str]:
    code, out = run(cmd)
    return (True, f"GREEN {name}") if code == 0 else (False, f"NOT GREEN {name}: exit {code}\n{tail(out)}")


# --- main ---------------------------------------------------------------------------------


def report(result: tuple[bool, str]) -> bool:
    print(result[1], flush=True)
    return result[0]


def selected(perturbations: list[Perturbation], filters: list[str]) -> list[Perturbation]:
    return [p for p in perturbations if not filters or any(f in p.name for f in filters)]


def all_perturbations(shims: Path) -> list[Perturbation]:
    return [
        *ts_perturbations(),
        *py_perturbations(),
        *rb_extension_perturbations(),
        *gvl_perturbations(),
        *panic_perturbations(),
        *rust_perturbations(rust_test_binary(), rustup_shims(shims)),
    ]


def main(filters: list[str]) -> int:
    start = time.monotonic()
    print(f"linux-reds on {platform.platform()}", flush=True)
    ensure_other_toolchain()
    with tempfile.TemporaryDirectory(prefix="linux-reds-shims-") as shims:
        reds = [report(perturb(p)) for p in selected(all_perturbations(Path(shims)), filters)]
    greened = [] if filters else [report(green(name, cmd)) for name, cmd in greens()]
    took = time.monotonic() - start
    print(f"linux-reds: {sum(reds)}/{len(reds)} red, {sum(greened)}/{len(greened)} green unperturbed, {took:.0f} s")
    return 0 if all(reds) and all(greened) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
