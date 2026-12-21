# Migrating from `vendor-claims.toml` to nmax

This guide moves a consumer repository from the legacy [manifest](glossary.md#manifest), `vendor-claims.toml`, to
[claims](glossary.md#claim) declared in code. The manifest is checked by `nmax check`, formerly
`vending-machine check`; section 8 has the facts about it this guide relies on.

**Status (2026-12-14):** every known repository has moved off `vendor-claims.toml`; none uses it. This guide is the
record of how, and for any repository found later.

The worked examples come from outpunch (`techycorp/outpunch`), the first real consumer. It is public, runs CI on
Linux, macOS and Windows, and ships packages on crates.io, npm, PyPI and RubyGems, in Rust, TypeScript, Python and
Ruby. Its three [consumer checks](glossary.md#consumer-check) and the M7 replay pilot are the examples below.
outpunch's own facts here, such as its files, its manifest's entries and its CI, come from its migration assessment,
an uncommitted report read against outpunch `4306206` (2026-12-10). They don't come from runs in this
repository.

How each wrapper works is in the language guides, [Rust](rust.md), [TypeScript](typescript.md), [Python](python.md)
and [Ruby](ruby.md), and in [product.md](product.md).

When a statement below rests on a tool's behaviour that no nmax doc or test records, it says **assumption**.

## 1. What maps to what

### Keys

| `vendor-claims.toml` | nmax |
|---|---|
| `fake_globs` | Nothing. nmax doesn't find [stand-ins](glossary.md#stand-in) by path: a stand-in counts because a claim names it in `faithful` or [`fails_if`](glossary.md#fails_if) (Decision 27: no registry). The nearest check is [strict mode](glossary.md#strict-mode) (Python on `responses`, Ruby on webmock): a stub installed outside a declared stand-in's factory is refused. Rust and TypeScript have none (product.md §2). |
| `[[fake]]`, `path` | A stand-in declared in code beside the claims that name it: Rust `#[nmax::stand_in(I)]`, TypeScript `standIn(S, "name", factory)`, Python `@nmax.stand_in(S)`, Ruby `Nmax.stand_in(S, :name) { … }`. Its factory returns a value of the [subject](glossary.md#subject)'s type. |
| `[[fake]]`, `vendor` | [`about`](glossary.md#about) on the subject (Rust `nmax::interface!`, the others `subject(…)`), by an unchecked convention: `ecosystem:name` for a package (`cargo:rustls`, `gem:puma`), `system:part` otherwise (`os:tcp-loopback`). Every `about` with a [tested claim](glossary.md#tested-claim) needs one [unreachable stand-in](glossary.md#unreachable-stand-in) (rules 1c, 10). |
| `vendor = "none"` | Python and Ruby: an [own-code stand-in](glossary.md#own-code-stand-in) (`@nmax.own_code_stand_in`, `Nmax.own_stand_in`), needed only where strict mode would refuse its stubs. Rust and TypeScript: nothing; a double of our own code needs no declaration. |
| `[[fake.claim]]`, `behaviour` | The claim's [`statement`](glossary.md#statement), or named [clauses](glossary.md#clause), each with its own [wrong world](glossary.md#wrong-world). Every claim also needs [`scope`](glossary.md#scope) and `version` ([subject version](glossary.md#subject-version)). |
| `verified_by` | A [tested claim](glossary.md#tested-claim): the named test becomes the claim's body. It gains what the manifest never asked for: a wrong world per clause, a [control](glossary.md#control) or `control = none`, and the [real tier](glossary.md#real-tier). Section 5 shows the conversion. |
| `observed` | An [assumption](glossary.md#assumption), with what was seen, where, when and the subject's version in its `context`, unless a test or a quote can now be found (product.md §4a, "Converting an old `observed` entry"). There is no `observed` evidence (product.md §2, triage). |
| `unverified` | A [source claim](glossary.md#source-claim) where the subject's own docs or pinned code state the fact ([quotes](glossary.md#quote), checked in the real tier); else an assumption, with the reason in `context`. |

Each fact is triaged in this order (Decision 32, product.md §2): a test, making a tested claim; else a subject
source, making a source claim; else an assumption. Only facts some code, stand-in or setup relies on are triaged
(Q63 a); the rest stay history.

### Words

The old CLI keeps its own vocabulary. The glossary's [`vendor`](glossary.md#vendor) and
[`fake`](glossary.md#fake) entries map every old name; the ones a migration meets:

| Old | nmax |
|---|---|
| vendor | [subject](glossary.md#subject), named by `about` |
| fake (any stand-in for a vendor) | [stand-in](glossary.md#stand-in): [faithful](glossary.md#faithful-stand-in) or [wrong-world](glossary.md#wrong-world-stand-in) per claim |
| vendor test (any test against the real system) | a tested claim's test; its run against the real subject is the generated [real-tier test](glossary.md#real-tier-test), `nmax_real` |
| vendor tier, `just test-vendor`, `#[ignore = "vendor test"]`, rspec's `:vendor` tag, `tests/vendor/` | the real tier: Rust's `real` cargo feature, `NMAX_REAL=1` elsewhere, run under an [empty-run guard](glossary.md#empty-run-guard) (section 3) |
| `// Claim:` header with no manifest entry | a [header-only claim](glossary.md#header-only-claim): triaged like any other |

### No counterpart

- **The manifest itself, and its counts.** The tests are the inventory (Decision 8): no claim
  listing, no export, no claims CLI. The only count nmax keeps is the [ratchet](glossary.md#ratchet)'s, of
  assumptions.
- **A registry of stand-ins** (Decision 27). Each claim's test builds and validates its own
  [neighbourhood](glossary.md#neighbourhood).
- **`fake_globs` coverage.** nmax checks a stand-in only through the claims that name it (Decisions 15 and 27), so
  a hand-written fake no claim names is invisible to it; review catches that. Strict mode, where it exists, refuses
  an undeclared library stub.
- **What relies on a claim.** No field (Decision 2 dropped `relied_on_by`); section 4.

## 2. Both checkers in one repo

A repo migrates one language, or one claim, at a time, so `nmax check` and nmax run side by side for a while.

- **One checker per claim.** A claim's `[[fake.claim]]` entry leaves the manifest in the change that declares it in
  nmax. Two records of one claim drift: the manifest's `behaviour` and the nmax statement get edited apart, and
  either can name evidence the other has lost.
- **Never point `verified_by` at an nmax claim.** The old checker only finds a test by its name (section 8): `fn name(` or `fn name<` in Rust and `def name(` in Python (`src/test_id.rs`) also match a claim's
  function, so it accepts `verified_by` naming one, whether or not that claim's real tier has ever run or is green.
  The manifest's evidence for such an entry proves nothing (replay pilot, "nmax friction and bugs found", item 12:
  the archive's replay-pilot notes). The C06 pilot's first commit repointed `verified_by` that way
  (the archive's replay-pilot-outpunch patch); don't copy it: delete the entry.
- **`fake_globs` still demands a `[[fake]]` for every matching file**, and a `[[fake]]` whose `vendor` isn't
  `"none"` must have at least one claim (section 8). So when a stand-in file's last claim moves to
  nmax, its entry can't stay and the glob still matches it. Per language, as it migrates: narrow the glob to the
  files still listed, or move the migrated stand-ins out of the glob's reach. Don't relabel a subject's stand-in
  `vendor = "none"`: that says it stands in for our own code.
- **Production files and models filed as `[[fake]]`** only to record reliance (outpunch files
  `bindings/node/js/server.ts`, `extconf.rb` and its `.tla` models that way): when their claims move, delete the
  entries; section 4 says where the reliance goes.
- **Two installs of one binary.** `nmax check` comes from the global install (section 8); Rust's
  `nmax ratchet` from an install pinned to the nmax version, or git rev, the consumer's `Cargo.lock` pins
  ([rust.md](rust.md), "The assumption ratchet"). The pinned
  install also runs `check`: use it for both, or name in each gate line which `nmax` it runs.

## 3. Retiring the manifest

Once no `[[fake.claim]]` is left (only `vendor = "none"` entries, if any), delete `vendor-claims.toml`, the
`vendor-claims` recipe and its line in the gate. What takes its place in the gate, per language (exact forms in
the language guides, [rust.md](rust.md), [typescript.md](typescript.md), [python.md](python.md) and [ruby.md](ruby.md);
details: product.md §3, §4a and §5):

| Language | [Fast tier](glossary.md#fast-tier) (in the gate) | Assumption ratchet (in the gate) | Real tier (on demand, never in the gate) |
|---|---|---|---|
| Rust | `cargo test`: each claim's `<claim>::nmax_fast` | `nmax ratchet [--file F] [cargo test args…]` with the gate's features (`nmax ratchet --features real`), from `nmax` installed at the version `Cargo.lock` pins: `cli="$(just nmax-cli)" && "$cli" ratchet …` | `cargo test --features real -- ::nmax_real` behind a listing guard; Rust has no guard binary, the recipe is product.md §5, "The empty-run guard" (the crate declares `[features] real = []`) |
| TypeScript | `vitest run --project fast`: `<name> > nmax_fast` | `nmax-ratchet [--file F] [--] [vitest list args]` | `nmax-real-guard -- --project real` (the `real` project sets `NMAX_REAL: "1"` in `test.env`, `allowOnly: false`) |
| Python | `uv run pytest` (nmax's plugin registers `nmax_fast` items) | `uv run nmax-ratchet [--file F] [pytest args]` | `uv run nmax-real-guard [pytest args]` |
| Ruby | `bundle exec rspec`, with `require "nmax/rspec"` in `spec_helper` | `bundle exec nmax-ratchet [--file F] [-- rspec args]` | `bundle exec nmax-real-guard [-- rspec args]` |

- Each ratchet's [count file](glossary.md#count-file) is `nmax-assumptions` at the Cargo workspace root, or beside
  `package.json`, `pyproject.toml` or `Gemfile`; a directory shared by two languages gives one of them its own
  `--file` ([typescript.md](typescript.md), "Assumptions and the ratchet").
- The guard fails when no real-tier test is listed or one that was listed didn't run (Rust's recipe checks only that
  one is listed), so a stale filter or a missing feature can't pass as green ([real tier](glossary.md#real-tier):
  real-tier tests never skip, Q48).
- A TypeScript fast project that doesn't include the claim files leaves their `nmax_fast` out of the gate: T10's
  `fast` project excluded `tests/vendor/`, so the claim's fast tier ran only with its real tier
  (the archive's ts-pilot notes, friction 6).
- Where those steps run, and on which platforms: section 6.

## 4. Reliance that isn't a test

The manifest filed production files and TLA+ models as `[[fake]]` to record that they rely on a claim. nmax has no
field for this. Decision 2 dropped `relied_on_by`: it can't be kept in sync, and checking it would put nmax
annotations into production code, which is ruled out. Decision 8 removed the manifest; claims live on their tests,
and an assumption is declared in test code next to what relies on it (product.md §4a).

What nmax offers today:

- **The claim's own words.** `statement` (or clauses) and `scope` say what the claim covers and where its setup
  differs from the use that relies on it. Uncovered real use is another claim or an assumption, named in
  [`depends_on`](glossary.md#depends_on).
- **The claim header on the claim's test.** By the [claim header](glossary.md#claim-header) convention, its `Relied on by:` line names the
  production file, the model or the code path. PY12's claim carries it (`test_claim_run_connection.py`,
  the archive's py-pilot-outpunch patch); C06's says it in its module doc.
- **A comment at the reliance** naming the claim's test (`path::name`), in the production file or the model: a
  plain comment, which nmax doesn't read.
- **Nothing checks either.** Both are the [author's word](glossary.md#authors-word): a renamed claim, a new reliance or
  a reliance that ended goes unnoticed, which is Decision 2's reason for not keeping the field.

**A TLA+ model** encodes the subject's semantics (outpunch's `spec/Tunnel.tla`, `AxumBridge.tla` and `RubyGvl.tla`
model tokio, the Ruby VM and a router). Each behaviour of the subject the model assumes is a claim, a source
claim or an assumption, declared in a test file; the model isn't a stand-in nmax can run (S5's forms are decided
per wrapper, and every built one is a value stand-in, product.md §2; TLA+ is not scheduled, product.md §10). The
model's comments name the claims it assumes; a behaviour it assumes that no claim states is an
[unclaimed reliance](glossary.md#unclaimed-reliance).

**Reliances no manifest listed.** Migration is the time to find them: tests that rely on a subject's behaviour with
no `Claim:` header and no manifest entry. outpunch's two:

- `bindings/python/tests/test_run.py:9`: `127.0.0.1:1` refuses a connect. PY12 made it a tested claim (section 5,
  Python).
- `bindings/ruby/spec/run_spec.rb:8`: `127.0.0.1:19999` is unused.

Each becomes a tested claim, a source claim or an assumption by the triage order (section 1).

## 5. From a pass-only test to a claim

The old checker asked only that a named test exists, not whether it can actually fail (section 8). A test that asserts too little passes against the real subject and against a subject for which the
claim is false. Porting it to nmax shows that at once: the claim's wrong worlds pass, or a clause is
[not reached](glossary.md#not-reached), and the claim is red. The way out is the same in every language:

1. Port the test as it stands: the body unchanged, the statement split into the clauses the code relies on, one
   wrong world per clause (a stand-in, or a [perturbation](glossary.md#perturbation) of the real subject).
2. Run it and keep the red: it names the clause and the mechanism.
3. Assert each clause, run again, and see each wrong world fail its own clause's assertion with every other clause
   passing (isolation; a clause that reads another's result declares it in [`needs`](glossary.md#needs)).

nmax has no per-run timeout in Rust, Python or Ruby (product.md §3, §8): bound every wait in the body or the
subject's value, as PY12's `asyncio.wait_for(…, 30)` and RB11's 30 s limit do.

The snippets are abridged (`…`). Each says what it follows and what it was checked against. In new snippets
`about` follows that convention; where the pilot wrote another value, the snippet says so.

### Rust: outpunch C06 (TLS 1.2 only)

Record: the archive's replay-pilot notes, "outpunch C06 (F8)"; patch
the archive's replay-pilot-outpunch patch.

**The old test** (`crates/outpunch-client/tests/vendor_rustls.rs`, outpunch `67f291d`):

```rust
// Claim:    a TLS 1.2 only server is accepted
// Fails if: rustls refused TLS 1.2: the connect ends in a TLS alert, not at the HTTP upgrade
#[tokio::test]
#[ignore = "vendor test: needs network access to badssl.com"]
async fn rustls_must_accept_a_tls_1_2_only_server() {
    assert_tls_handshake_passed(&connection_error("wss://tls-v1-2.badssl.com:1012/").await);
}
```

It passes for the wrong reason: "only" is never asserted (defect row F8). A server that also speaks TLS 1.3
gets through the handshake too, and the test passes.

**Red.** Ported with the audit's two clauses and the body unchanged, so only the first clause is asserted. The
pilot's recorded text, fast and real tier alike:

```text
wrong-world fake also_tls13_server, clause REFUSES_13: needs an assertion failure, got an error (not reached)
```

Today's nmax says `wrong-world stand-in` (Decision 45) and `got not reached` (pilot fixes). The pilot's second
step asserted the audit's first fix (a TLS 1.3-only handshake ends in the server's protocol_version alert): fast
green, real red, because the server answers that handshake with a TLS 1.2 ServerHello and sends no alert. The real
tier caught a false statement; the clause became "ends on TLS 1.2".

**Green**, both tiers. Two clauses, the second needing the first (ending on TLS 1.2 presupposes a TLS 1.2
handshake: the first try was red by isolation in `no_tls12_server`'s world). Both wrong worlds are stand-ins: the
client builds its TLS connector inside the crate, so no perturbation behind the injection point can change it, and
the claim rebuilds a copy of the crate-private connector config (`src/tls.rs`) and says so in its scope.

```rust
use nmax::{claim, clause, stand_in};
// Tls12Port, RT, client_connect, negotiated_version, assert_tls_handshake_passed: as in the patch

nmax::interface! {
    BADSSL_TLS12: Tls12Port,
    about = "cargo:rustls",
    real = || Ok(Tls12Port::Badssl),
    unreachable = || Tls12Port::Canned {
        connect: "IO error: Connection refused (os error 61)",
        negotiated: Err("Connection refused (os error 61)"),
    },
    block_on = |f| RT.block_on(f),
}

/// The connect ends in a TLS alert.
#[stand_in(BADSSL_TLS12)]
fn no_tls12_server() -> Tls12Port {
    Tls12Port::Canned {
        connect: "TLS error: received fatal alert: ProtocolVersion",
        negotiated: Err("received fatal alert: ProtocolVersion"),
    }
}

/// Speaks TLS 1.2 and 1.3: the handshake ends on 1.3.
#[stand_in(BADSSL_TLS12)]
fn also_tls13_server() -> Tls12Port {
    Tls12Port::Canned { connect: "HTTP error: 200 OK", negotiated: Ok(ProtocolVersion::TLSv1_3) }
}

#[claim(BADSSL_TLS12,
    clauses = [SPEAKS_12 = "the server completes a TLS 1.2 handshake",
               ONLY_12 = "and a client offering TLS 1.2 and 1.3 ends on TLS 1.2"],
    scope = "badssl.com's tls-v1-2 host, port 1012, stands in for a TLS 1.2 only server; SPEAKS_12 through \
             the client's own connection path …; ONLY_12 through a rebuilt copy of the production connector's \
             rustls config, not the client",
    version = ">=0.23, <0.24",
    needs = [ONLY_12: [SPEAKS_12]],
    control = none,
    fails_if = [SPEAKS_12: [no_tls12_server], ONLY_12: [also_tls13_server]])]
async fn rustls_must_accept_a_tls_1_2_only_server(port: &Tls12Port) {
    let error = port.client_connect().await;
    let negotiated = port.negotiated_version().await;
    clause(SPEAKS_12, || assert_tls_handshake_passed(&error));
    clause(ONLY_12, || assert_eq!(negotiated.as_ref().ok(), Some(&ProtocolVersion::TLSv1_2)));
}
```

Follows the patch's third commit (`50dee89`), renamed to today's API: `#[fake]` → `#[stand_in]`, `dead` →
`unreachable` (Decision 45), and `about` from the pilot's `rustls:badssl-tls12-only` to `cargo:rustls` (the
package whose range `version` records). The names and shapes are checked against nmax's own tests: async claims
with named clauses, with and without a faithful stand-in, on an interface with `block_on`
(`crates/nmax/tests/async_bodies.rs`, module `declared`), `needs` (`crates/nmax/tests/claims.rs`), declarations at
a test file's top level (`crates/nmax/tests/git.rs`). The review (2026-12-10) compiled it against today's nmax
and ran `cargo test`, fast and with `--features real`, with stubs for the pilot's types; it didn't reach badssl.com.
The interface has no `version_probe`, so, as in the pilot, the real tier prints `version not checked` and doesn't
check the range.

### TypeScript: an invented example (`TOOL_CONFIG_DIR`)

An invented example with the shape of the TypeScript pilot's finding (T10, whose record stays in the private archive's
history). The subject is a made-up CLI, `tool`, that reads its user config from `$TOOL_CONFIG_DIR` and, by default,
from `$HOME/.tool`.

**The old test** set `TOOL_CONFIG_DIR` to `$HOME/.tool`, put a marker there, and asserted that `tool run` used the
marker. It passes for the wrong reason: the config dir is the default location itself, so a `tool` that ignores the
variable still finds the marker.

**Red**, real tier, mechanism a world passing: both perturbations pass.

```text
the claim's evidence doesn't hold:
  perturbation ignores_tool_config_dir in the claim's process, clause FROM_VAR: needs an assertion failure, got a pass
  perturbation also_reads_home_dot_tool in the claim's process, clause NOT_HOME: needs an assertion failure, got a pass
```

The fast tier is green: with no stand-ins, both clauses' only wrong worlds are perturbations, which run only in the
real tier (the [fast-tier note](glossary.md#fast-tier-note) says so on stderr).

**Green**, real tier, with the fix: the config dir is another directory, a decoy sits in the sandbox's `$HOME/.tool`,
and each clause asserts its own file. `ignores_tool_config_dir` runs the real `tool` with the variable removed;
`also_reads_home_dot_tool` starts it with `--also-home`. Each fails its own clause (the first fails both; `needs`
excuses `NOT_HOME`).

```ts
import { claim, perturbation, subject } from "@techycorp/nmax";

const TOOL = subject<Launcher>({
  about: "tool:cli",
  real: () => REAL_TOOL,
  unreachable: () => ({ command: "/usr/bin/false", child: {}, args: [] }),
  versionProbe: toolVersion,
});

const ignoresConfigDir = perturbation(TOOL, "ignores_tool_config_dir", (real) => ({
  command: real.command, child: { ...real.child, TOOL_CONFIG_DIR: undefined }, args: real.args,
}));
const alsoReadsHome = perturbation(TOOL, "also_reads_home_dot_tool", (real) => ({
  command: real.command, child: real.child, args: [...real.args, "--also-home"],
}));

claim(TOOL, "tool_reads_user_config_from_tool_config_dir_not_home", {
  clauses: {
    FROM_VAR: "tool run with TOOL_CONFIG_DIR set to a dir other than $HOME/.tool reads user config from that dir",
    NOT_HOME: "and not from $HOME/.tool",
  },
  scope: "tool run in a sandbox HOME, offline",
  version: ">=1.0.0",
  needs: { NOT_HOME: ["FROM_VAR"] },
  control: "none",
  failsIf: { FROM_VAR: [ignoresConfigDir], NOT_HOME: [alsoReadsHome] },
}, async (launcher, t) => {
  const used = await configsUsedBy(launcher);
  t.clause("FROM_VAR", () => expect(used).toContain(MARKER));
  t.clause("NOT_HOME", () => expect(used).not.toContain(DECOY));
});
```

`Launcher`, `REAL_TOOL`, `toolVersion`, `configsUsedBy`, `MARKER` and `DECOY` are placeholders. The declarations'
shapes (`subject` with `versionProbe`, `perturbation` returning a new value, keyed `failsIf` with perturbations,
`needs`, an async body) follow `bindings/node/ts/src/declare.ts` and
`bindings/node/ts/tests/integration/product-example.test.ts`. The example isn't compiled or run.

### Python: outpunch PY12 (`127.0.0.1:1` refuses)

Record: the archive's py-pilot notes; patch the archive's py-pilot-outpunch patch. An
unclaimed reliance (section 4): no manifest entry, no header.

**The old test** (`bindings/python/tests/test_run.py`):

```python
@pytest.mark.asyncio
async def test_run_connection_fails_when_server_unreachable():
    config = ClientConfig(server_url="ws://127.0.0.1:1/ws", …)
    with pytest.raises(RuntimeError):
        await run_connection(config)
```

It passes for the wrong reason: the binding raises `RuntimeError` for any failure, so a listener on port 1, a
malformed URL or a missing event loop pass it too (the pilot's friction 2).

**Red**, fast tier, with only the old assertion in the claim's body (the record's text):

```text
the claim's evidence doesn't hold: wrong-world stand-in test_claim_run_connection::listening_port: needs an assertion failure, got a pass; unreachable stand-in of os:tcp-loopback: needs an assertion failure or an error, got a pass
```

The unreachable value, a URL with no host, also raises `RuntimeError`, so it passed too.

**Green**, both tiers: the claim names the OS's refusal and asserts its text. The faithful stand-in is port 1 (below
the ephemeral range, so the OS never hands it out); the wrong world is a listener that accepts and closes, on an
ephemeral port it holds for the run (a non-root bind of `127.0.0.1:1` is refused, so this world never ran on port 1;
the scope says so). That the error is a `RuntimeError` is the binding's own choice, checked outside the claim.

```python
LOOPBACK = nmax.subject(about="os:tcp-loopback", real=port_one, unreachable=nowhere)  # "ws://127.0.0.1:1/ws", "ws:///ws"


@nmax.stand_in(LOOPBACK)
def closed_port() -> str:
    return "ws://127.0.0.1:1/ws"


@nmax.stand_in(LOOPBACK)
def listening_port() -> Iterator[str]:
    listener = socket.socket()
    listener.bind(("127.0.0.1", 0))
    listener.listen()
    …  # a thread accepts and closes each connection
    try:
        yield f"ws://127.0.0.1:{listener.getsockname()[1]}/ws"
    finally:
        …  # stop the thread, close the listener


@nmax.claim(
    LOOPBACK,
    statement=(
        "nothing listens on 127.0.0.1 port 1, so the OS refuses run_connection's connect there, "
        "and the error names the refusal"
    ),
    scope="macOS loopback, through the binding's run_connection awaited in a running event loop; …",
    version="any",
    control=None,
    faithful=[closed_port],
    fails_if=[listening_port],
)
def run_connection_is_refused(url: str, t: nmax.Run) -> None:
    raised = connect_error(url)  # asyncio.run(asyncio.wait_for(run_connection(…), 30)), as "<type>: <message>"
    assert raised is None or raised.startswith("RuntimeError: "), raised  # own code, outside the claim
    with t.asserting():
        assert raised is not None, "run_connection returned"
        assert "Connection refused" in raised, raised
```

Follows the patch's third commit (`8936f76`), abridged. The pilot ran nmax at `b74951c`, after the rename, so the
API is today's; the shapes (`nmax.subject`, a generator stand-in, `control=None`, `with t.asserting()`) are checked
against `bindings/python/tests/integration/test_product_example.py` and the strict-mode example, now in
[python.md](python.md). The review
(2026-12-10) ran its `nmax_fast` and `nmax_real` against today's nmax with a fake `run_connection`, not outpunch's.
nmax's Python bodies are synchronous: the claim wraps the coroutine in `asyncio.run` (friction 1).

### Ruby: outpunch RB11, C10 (a full hijack returns the client's socket)

Record: the archive's rb-pilot notes; patch the archive's rb-pilot-outpunch patch.

**The old test** (`adapters/ruby/rack/spec/vendor/puma_hijack_spec.rb`): the app writes bytes to the IO
`rack.hijack` returns and closes it; the client must receive them. It passes for the wrong reason (MISMATCH in the
2026-12-06 audit): it shows only that writes reach the client, while outpunch's connection also reads from that IO
(`readpartial`) and writes with `write_nonblock` once `wait_writable`. A write-only stream passes it.

**Red**, fast tier, as the test stood, with the audit's write-only stream as the wrong world (the patch's fourth
commit, `da3a4e2`):

```ruby
Nmax.claim(HIJACK, :full_hijack_returns_the_client_socket,
           statement: "a full hijack returns the client's socket", …,
           faithful: [CLIENT_SOCKET], fails_if: [WRITE_ONLY]) do |server, t|
  received = server.exchange
  t.asserting { expect(received).to start_with(BYTES) }
end
```

```text
the claim's evidence doesn't hold: wrong-world stand-in write_only: needs an assertion failure, got a pass
```

**Green**, both tiers (Puma 8.0.2): two clauses, the parts of a socket the connection uses, one wrong world each.
The write-only stream fails both clauses, so it can't be filed under either (isolation); two worlds replace it:
`write_end` (a pipe's write end: writes, can't read) for READ, `no_nonblock` (a stream over the socket with
`readpartial`, `write` and `close` only) for SOCKET.

```ruby
HIJACK = Nmax.subject(about: "gem:puma", real: -> { RealPuma.new }, unreachable: -> { Unreachable.new },
                      version_probe: ->(_server) { ::Puma::Const::PUMA_VERSION })
CLIENT_SOCKET = Nmax.stand_in(HIJACK, :client_socket) { Fake.new { UNIXSocket.pair } }
WRITE_END = Nmax.stand_in(HIJACK, :write_end) do
  Fake.new do
    reader, writer = IO.pipe
    [writer, PipeClient.new(reader)]
  end
end
NO_NONBLOCK = Nmax.stand_in(HIJACK, :no_nonblock) do
  Fake.new do
    app_end, client = UNIXSocket.pair
    [Stream.new(app_end), client]
  end
end

Nmax.claim(HIJACK, :full_hijack_returns_the_client_socket,
           clauses: {
             READ: "the app reads, from the IO a full hijack returns, the bytes the client sends after the hijack",
             SOCKET: "on that IO, write_nonblock once wait_writable says so reaches the client"
           },
           scope: "Puma 8.0.2 in this process on 127.0.0.1 over plain TCP, one upgrade request, the client " \
                  "sending only after the hijack",
           version: "=8.0.2", control: :none, faithful: [CLIENT_SOCKET],
           fails_if: { READ: [WRITE_END], SOCKET: [NO_NONBLOCK] }) do |server, t|
  seen = server.exchange
  t.clause(:READ) { expect(seen.read).to eq(PING) }
  t.clause(:SOCKET) { expect([seen.nonblock, seen.received]).to eq([PONG.bytesize, PONG]) }
end
```

Follows the patch's fifth commit (`7090bc4`), abridged, with `about` changed from the pilot's `puma:full-hijack` to
`gem:puma`. `CLIENT_SOCKET` wraps the fake outpunch's own specs use (`spec/support/fakes/rack_hijack.rb`). The pilot
ran `techycorp-nmax` 0.1.0, so the API is today's; the shapes (`Nmax.subject` with `version_probe:`, block stand-ins,
keyed `fails_if`, `t.clause(:K) { … }` with `expect`) are checked against `bindings/ruby/spec/support/product_example.rb`,
`bindings/ruby/spec/integration/readme_example_spec.rb` and `bindings/ruby/spec/integration/real_tier_spec.rb`. Each clause's red was
seen by swapping the two worlds' clauses (the record, "Each clause's red"). The review (2026-12-10) ran it under
rspec against today's gem with toy stand-ins, not Puma.

## 6. Where claim files live

Since 0.6.0 (2026-12-13), nmax ships Linux builds and is on the public registries (crates.io, npm, PyPI, RubyGems);
claims are kept off Windows.

**Scope: claims run on Linux and macOS.** A Windows job never reports them as passed.

### The normal suites

[Claim files](glossary.md#claim-file) sit where the consumer's other tests do, named by the claim-file convention
(Rust `tests/claim_*.rs`, TypeScript `*.claim.test.ts`, Python `test_claim_*.py`, Ruby `*_claim_spec.rb`), with nmax a
Unix-only dev dependency from the public registries ([README](../README.md#install)). The fast tier then runs in the
ordinary suite and its CI on Linux and macOS, and strict mode (Python, Ruby) covers every test in a session that
loads nmax. The pilots used this layout, each on a branch never merged.

### Before the Linux builds and public packages (0.6.0)

Before 0.6.0, the TypeScript and Ruby packages weren't on a public registry and shipped darwin-arm64 binaries only, so
a public consumer's CI couldn't install nmax. 0.6.0 from the public registries has since run on Linux in a consumer's
CI (outpunch, 2026-12-13: [python.md](python.md), [ruby.md](ruby.md), [typescript.md](typescript.md)). The routes
before 0.6.0:

| Language | Route before 0.6.0 (nmax's docs) | An install needs | Platforms |
|---|---|---|---|
| Rust | the crates by git revision over SSH ([README](../README.md#install)): `nmax = { git = "ssh://git@github.com/techycorp/nullius-maximus.git", rev = "<sha>" }` with `[net] git-fetch-with-cli = true` (the C06 patch; Cargo's side is the source claim `crates/nmax/tests/cargo.rs`) | SSH access to the repo | the repo has no CI; no platform but darwin-arm64 is tested |
| TypeScript | not on a public registry yet ([typescript.md](typescript.md), "Install") | Node 24 or later; vitest `>=5.0 <6` | darwin-arm64: the package ships one addon, `nmax.darwin-arm64.node` (`package.json`'s `files`) |
| Python | `uv add --dev "nmax @ git+ssh://…@<sha>#subdirectory=bindings/python"`, built on install ([python.md](python.md), "Install") | an SSH key with access, Rust 1.99 or later, Xcode's command-line tools, network to crates.io, PyPI and GitHub; "A CI without that SSH key can't install it" | tested on darwin-arm64 only |
| Ruby | not on a public registry yet; `just gem-build` builds the arm64-darwin gem ([ruby.md](ruby.md), "Install") | rspec-core `>= 3.13, < 4` | native extensions for Ruby 3.1 to 4.0: built on arm64 Macs; the x86_64-linux and aarch64-linux gems are built only by the release workflow |

- Before 0.6.0, adding nmax to a public consumer's dev dependencies broke every CI job that installs them: PY12's
  branch stayed local because outpunch's CI couldn't fetch the `git+ssh` dependency (the archive's py-pilot notes,
  friction 5). On 0.6.0 from PyPI, PY12 ran green in that CI (outpunch PR #10, 2026-12-13; [python.md](python.md)). **Assumptions** (no nmax doc or test records them; outpunch's migration assessment raised them):
  cargo resolves a workspace member's git dev-dependency for every `cargo test` or `cargo clippy` of the workspace;
  `npm ci` and `bundle install` fail while the packages are on no registry the job can reach, even in jobs that run no claims; GitHub gives fork pull
  requests no secrets; `cargo publish` of a crate with a git dev-dependency is affected (not tried).
- **Node:** nmax needs Node 24 or later (product.md §8), in every job that runs a TypeScript claim file; a product
  that also supports an older Node (outpunch's CI pins Node 22, by its assessment) keeps its claim files out of
  those jobs, as off Windows below. Installing it on Node 22 only warns, despite `engines` saying `node >=24`:
  observed in outpunch's CI, where `npm ci` on Node 22 installed 0.6.0 with an `EBADENGINE` warning (2026-12-13;
  [typescript.md](typescript.md), "Install"). Engine-strict hasn't been tried.
- **Fallback, meanwhile:** a [claims harness](glossary.md#claims-harness) per language. Rust's is a Cargo workspace in
  the root's `exclude`, as nmax's own `bindings/ruby/` is. Its limits: it reaches only the product's public API (the C06
  claim, in the crate's own `tests/`, had the same limit and rebuilt a copy of the crate-private TLS connector
  config); its fast tier isn't in CI; strict mode doesn't cover the product's own suite. **Assumption:** the root's
  cargo, npm, uv and Bundler commands never resolve a harness's dependencies, and each harness installs the product
  by path as it would a published package. nmax installs from the public registries since 0.6.0: move its files into
  the normal suites.

### Off Windows

Claim files are excluded from Windows builds by design: nmax is a Unix-only dev dependency, the claims aren't
compiled or collected on Windows, and nmax's gate steps (ratchet, real-tier guard) run only on Linux and macOS. A
skip is never a pass: a Windows job that collected a claim and reported it skipped would read as green for a claim
that never ran, so keep the files out of collection, not out of the run. The Windows job's green says nothing about
the claims; if the product relies on a subject's behaviour on Windows, the claim's `scope` says Windows is outside
it, and that reliance is an assumption.

How, per language. Every mechanism below is the tool's, not nmax's, and none has run in a consumer's job yet, so
each is an **assumption** until one shows it:

- **Rust:** nmax under `[target.'cfg(unix)'.dev-dependencies]`, and `#![cfg(unix)]` at the top of each
  `tests/claim_*.rs`, so the test target compiles to nothing on Windows.
- **TypeScript:** the Windows job's vitest leaves `**/*.claim.test.ts` out (a config `exclude` keyed on
  `process.platform === "win32"`, or a project the Windows job doesn't select). npm has no platform marker on a dev
  dependency, so nmax installs on Windows and only the claim files are kept out (an optional dependency with `os`
  would install for every user of the product, so it doesn't fit a dev tool). An import of `@techycorp/nmax` in a file the job collects fails
  there, which is red, not a skip.
- **Python:** nmax in the dev group with the marker `sys_platform != 'win32'`, so the Windows install leaves it out,
  and `collect_ignore_glob = ["test_claim_*.py", "**/test_claim_*.py"]` in the root `conftest.py` when `sys.platform == "win32"` (or a
  `conftest.py` beside the claim files with `["test_claim_*.py"]`).
- **Ruby:** `gem "techycorp-nmax", …, platforms: :ruby` (Bundler's platform for C Ruby off Windows), `spec_helper`
  requiring `nmax/rspec` only off Windows, and the Windows job's rspec run with
  `--exclude-pattern "**/*_claim_spec.rb"`. Claims declared in support files need the same guard as the spec files.

## 7. Per language, in order

1. List the language's manifest entries, its header-only claims and its unclaimed reliances.
2. Triage each (section 1): test, else source, else assumption.
3. Port each tested claim (section 5): red as the test stood, then green, each clause's wrong world failing its own
   assertion.
4. In the same change: delete the migrated `[[fake.claim]]` entries, narrow `fake_globs`, delete `[[fake]]` entries
   left without claims, and add the language's gate steps (section 3).
5. When the manifest has no claim left, retire it (section 3).

## 8. The old checker

`nmax check [--root DIR] [--manifest FILE]` reads `vendor-claims.toml` at the repo root. It exits 0 when the manifest
is consistent with the repo, 1 with each problem on stderr, and 2 on bad usage.

- **Fields.** Every file matching a `fake_globs` glob needs a `[[fake]]` entry (`__init__.py` is ignored; a wildcard
  never enters a directory whose name starts with `.`). A `[[fake]]`'s `path` must exist, and its `vendor` is
  required: `"none"` marks a stand-in of our own code and must have no claims; any other vendor needs at least one.
  Each `[[fake.claim]]` has a `behaviour` and exactly one of `verified_by` (`path::test name`, a test that must
  exist), `observed` (what was seen, non-empty) or `unverified` (why it can't be tested, non-empty).
- **How `verified_by` finds a test**, by the file's language: Ruby `it`, `test`, `specify`, `scenario` or `example`
  with the name, or `def name`; JavaScript and TypeScript `it("name"` or `test("name"` (`test.skip` and the like
  included); Python `def name(` or `async def name(`; Rust `fn name(` or `fn name<`. Any other file type has no test finder.
- **What it doesn't check:** whether a test can actually fail, and vendor tests that no `[[fake]]` names.
- **Install:** one global binary per machine: `cargo install --locked nullius-maximus --bin nmax` from crates.io
  (into `~/.cargo/bin`), or `just install` from a clone of this repository, which runs the whole gate first and
  copies the binary into `~/.local/bin`; a consumer's gate calls `nmax check`.
