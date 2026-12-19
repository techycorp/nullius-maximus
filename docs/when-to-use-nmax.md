# When to use nmax, and when not to

nmax can declare a [claim](glossary.md#claim) about any [subject](glossary.md#subject): a hosted API, a library, a
CLI, the OS ([product.md](product.md), §2). This guide is about when a claim is worth writing at all, and what to
write instead when it isn't. It is for someone deciding whether to adopt nmax, or which of a project's beliefs about
outside systems should become claims.

The rules below are the user's decisions of 2026-12-13, made on two pieces of evidence: outpunch's move onto nmax and
back off it, and a review of the legacy tests and claims of 14 repositories ("Evidence", below). How nmax checks a claim, once
you write one, is in [product.md](product.md); the ideas behind its checks are in [learning-path.md](learning-path.md).

In short: product code is what has to be thoroughly tested. A claim is for a fact that product code relies on about a
[hosted subject](glossary.md#hosted-subject), a system we can only reach as someone else's hosted service, when a
break would hurt the product. Everything else gets an ordinary test, "works in CI", or a written
[assumption](glossary.md#assumption).

## Contents

1. [The decision tree](#the-decision-tree)
2. [Rules of thumb](#rules-of-thumb)
3. [What makes a claim good or bad](#what-makes-a-claim-good-or-bad)
4. [Tests that tested nothing](#tests-that-tested-nothing)
5. [The worked example: Stripe](#the-worked-example-stripe)
6. [Where common technologies land](#where-common-technologies-land)
7. [Evidence](#evidence)
8. [Known limits](#known-limits)

## The decision tree

The deciding question is control, not "is it third-party?". tokio and Postgres are third-party, but we run our own
instance (in-process, or in Docker on localhost), set its state and get deterministic results, so ordinary tests on
the real thing cover them, in CI. A test against Stripe is also against the real thing, and that is the problem: the
real thing is all there is, someone else hosts it, and we can't set its state or make it misbehave.

```
Does product code rely on this fact about something outside the repo?
├─ no ──────────────────────────────────> no test
└─ yes
   Can we run our own instance, under our control, deterministically?
   (in-process, a local program, our own other repo, Docker on localhost)
   ├─ yes ──────────────────────────────> ordinary unit, integration or system test, in CI
   └─ no: only someone else's hosted service
      Is it build or CI infrastructure?
      ├─ yes ───────────────────────────> "works in CI": fix it when it breaks;
      │                                    a one-off local check at most
      └─ no
         Would a break hurt the product?
         (Loud or silent doesn't matter: rule 13.)
         ├─ no ─────────────────────────> assumption
         └─ yes
            Is a test against the real service affordable?
            ├─ yes ─────────────────────> tested claim: stand-ins, wrong worlds, real tier
            └─ no ──────────────────────> source claim, if the service's own docs state
                                           the fact; else assumption
```

What each leaf means in nmax:

- **Tested claim**: a [tested claim](glossary.md#tested-claim), with its [wrong worlds](glossary.md#wrong-world) in
  the [fast tier](glossary.md#fast-tier) and the [real tier](glossary.md#real-tier) on demand.
- **Source claim**: a [source claim](glossary.md#source-claim), whose [quotes](glossary.md#quote) nmax checks in the
  real tier. In a repo not on nmax, a comment at the [relying code](glossary.md#relying-code) citing the doc's URL.
- **Assumption**: an [assumption](glossary.md#assumption) declared in test code and counted by the
  [ratchet](glossary.md#ratchet) ([product.md](product.md), §4a). In a repo not on nmax, a written note in the repo's
  docs: what was seen, where, the version and the date.

The order of evidence (a test, else the subject's own words, else an assumption) is nmax's triage
([product.md](product.md), §2). The tree adds the questions before it: whether the fact needs a claim at all.

Cost counts, including the cost of adopting nmax: a repo that would take on nmax for one or two claims may keep them
as source claims or assumptions instead. A [claims harness](glossary.md#claims-harness) keeps nmax out of the
product's own build, which lowers that cost.

## Rules of thumb

The user's, 2026-12-13.

1. **Product code is what has to be thoroughly tested.** Claims are only for facts the product code relies on.
2. **In-process libraries get ordinary tests, not claims.** tokio, axum, ws, PyO3, the Ruby VM, Puma,
   websocket-driver: our tests already run on the real library and nothing stands in for it, so the ordinary test
   runner (unit, integration or system tier, by need) is the real test. A claim there only adds canned
   [stand-ins](glossary.md#stand-in) nothing else uses, and moves the real check out of CI into the local real tier.
3. **Claims are for subjects our tests replace with a stand-in**, or that the product reaches across a process or
   network boundary. The claim checks that the stand-in matches reality, which protects every test built on it.
   Narrowed the same day by the decision tree: what crosses a boundary but runs under our control, such as a local
   program or Postgres in Docker, gets ordinary tests.
4. **Build and CI infrastructure: "it works in CI" is good enough.** If it breaks and the fix is quick, fix it. No
   claim.
5. **Cheap offline but expensive in CI** may be worth a check, but often a one-off local command is all that was
   needed, and a claim is still too much.
6. **Ask first: is this worth testing at all?** Then: what exactly does the product rely on, and what is the cheapest
   sufficient evidence (nothing, a one-off command, a doc quote, CI itself, an ordinary test, a claim)?
7. **Test only the part specific to the subject.** Re-testing our own code "on Heroku" proves what we already know;
   only the router's behaviour is Heroku's. If that part must be tested, isolate it with a test app we control.
8. **Wrong worlds come from what would break the product**, not from what makes the assertion fail. A wrong world the
   product survives proves nothing.
9. **Claim no more than is relied on.** [Clauses](glossary.md#clause) nothing depends on are cost without value.
10. **A test with no target, or one that passes when it doesn't run, is worthless.** Delete it or fix it.
11. **A claim a simple system or integration test can settle is not a good claim.** Write the ordinary test instead;
    it runs in CI on the real thing. Example: outpunch's Node write-stall chain (kernel back-pressure, Node's write
    callback, ws's callback) is proven end to end by one integration test, so a Node doc quote and a back-pressure
    assumption were redundant.
12. **An assessment of existing claims asks "worth testing?" before "fix or rewrite?"** outpunch's first assessment
    sorted claims only by fix or rewrite, so claims of no value survived into its migration.
13. **Loud or silent is not a reason to skip a claim.** This reverses an earlier rule of the same day, that a break
    which fails loudly needs only an assumption. A hosted fact that product code relies on is a candidate whether a
    break would raise a clear error (an OpenAI sign-in returning no token) or go wrong silently (a Stripe invoice field
    moving, so payment-failed events drop), unless the claim is expensive to run. Nor is "the docs state it" a reason
    to skip a tested claim of a hosted fact: only cost settles for a source claim.
14. **Name the code that relies on the fact before keeping a claim.** Valuable-sounding claims often have none:
    "Stripe refuses a card update on a canceled subscription" is moot when the product only updates live
    subscriptions. A good test with no reliance is deleted. nmax has no field for the
    [relying code](glossary.md#relying-code) today; the [claim header](glossary.md#claim-header)'s `Relied on by:` line or a comment carries it
    ([migrating-from-vendor-claims.md](migrating-from-vendor-claims.md), §4), and backlog item 1 in
    [product.md](product.md), §10, would make it a required field.

Two more, from the 14-repo review:

- **A [faithful stand-in](glossary.md#faithful-stand-in) only where a product test uses it.** A claim with no product
  test behind it gets its wrong worlds and real tier but no faithful stand-in: one written only for the claim proves
  the test, not the subject.
- **When a tested claim goes red in the real tier,** the subject changed or we misunderstood it: read its changelog,
  then update the claim, its stand-ins and the tests built on them together, and only then the product code.

## What makes a claim good or bad

Ask of every claim, or every test of an outside system:

1. **Does it exercise the subject itself,** or mostly re-test our own code, or a stand-in written only for itself?
2. **Can it pass for the wrong reason?** Vacuous assertions, early returns, skips counted as passes, timing windows, a
   wrong world that can't happen in the setup, a negative with no [positive control](glossary.md#positive-control), no
   target. ("Tests that tested nothing", below, has a case of each.)
3. **Is the reliance real?** Would the product break if the fact were false? The relying code must be product code,
   not a test fixture, or a model that tolerates either answer.
4. **Is it worth testing at all?** The decision tree.

- **Good:** an obscure or loosely documented fact the product depends on, that nothing else exercises, with positive
  evidence and controls.
- **Weak:** sound but of low value: an existing test already proves it through our own code; its clauses are wider
  than the reliance; or, for a library we run ourselves, its docs say it verbatim.
- **Bad:** nothing relies on it; it tests a setup the product never uses (a UNIX socket for a TCP path); it is
  timing-based; it is test-setup trivia; or it has no target and passes when not run.

## Tests that tested nothing

Found on 2026-12-13 during outpunch's claims work. Every one was green, and none of them was evidence. All were found
by people reading the tests; no tool flagged any of them.

### The cases

| Test | Why it tested nothing |
|---|---|
| Heroku ping and pong | No target: the URL came from an environment variable that was never set, and the only app it ever ran against was gone. With the variable unset it printed "skipped" and returned, so it passed; the real-tier recipe printed "NOT RUN" and exited 0. Even a real pass couldn't tell whether Heroku's router or our dyno answered the ping. |
| ruby-builder headers spec | Skipped when curl, tar or clang was missing, and a skip counted as a pass. |
| Puma "server writes nothing after hijack" | Vacuous: the app closed the socket before returning, so a Puma that wrote its own response would still pass. |
| tokio oneshot | Hung instead of failing when the fact was false, and never reached the receiver-already-waiting case the code relies on. |
| TLS 1.0 and 1.1 refused | The wrong world can't happen: rustls implements neither version, so no setup could make the test fail as described. |
| TLS 1.2 accepted | Never asserted "only 1.2", so a server that also speaks 1.3 passed. |
| TLS bad-certificate rejections | Asserted only the error category, against public hosts whose other defects it couldn't rule out. |
| Node stall test, first assertion | "Every status is 504 or 502" holds with or without the write timeout, so it proved nothing; only the later "502 after the disconnect" check told the two apart. |
| Python SIGINT "no interrupt" (first draft) | A child process exiting early looked like "no interrupt", so it could pass for the wrong reason. Fixed before merge. |
| Python cancel test (first draft) | An unbounded wait: a regression would hang CI for 6 hours instead of failing. Fixed with a bound. |
| Fast tier for in-process subjects (tokio, Ruby IO, PyO3, ws) | The stand-ins were canned answers written only for the claim (return `Ok("inner")`, return `:wait_writable`); no product test used them. The fast tier proved only that the assertion accepts one value and rejects another: nothing about the library or our code. |
| ws ping echo, with a pong carrying another payload as the wrong world | The product ignores the payload, so that wrong world breaks nothing; the world that would break the product (no pong) wasn't modelled. |
| "Port 1 refuses connections" (Python, Ruby) | Its faithful stand-in was the real port, so the fast and real tiers ran the same code; and nothing in the product relied on the fact. |
| Source claims quoting pinned code | Pinned to a commit and never compared with the version the lockfile installs, so upgrading the library leaves them green; they can go red only on a fetch error. |

### Patterns, and how to spot them

What nmax does about each is from [product.md](product.md); where it does nothing, the check is the
[author's word](glossary.md#authors-word), and yours.

| Pattern | How to spot it | What nmax does about it |
|---|---|---|
| 1. No target: the test needs a URL, key or deployment that isn't there | Ask: what does it run against today? | A [real-tier test](glossary.md#real-tier-test) never skips: `real()` failing is red and names the cause (§3). But a real tier nobody runs is never judged (§8, "Accepted limits"). |
| 2. A skip or early return counts as a pass | Grep for `skip`, a `return` before the assertion, "NOT RUN", exit 0 | A run that didn't happen is red, and so is a clause [not reached](glossary.md#not-reached) (§3). The [empty-run guard](glossary.md#empty-run-guard) fails a real-tier run that ran no claim. |
| 3. Vacuous assertion: it holds for any value, or with and without the code under test | Ask: would it fail if the fix were reverted? | A wrong-world run must end in the test's own assertion failure, so an assertion that holds there is red. Only for the wrong worlds you declare; the [site note](glossary.md#site-note) points at an assertion no wrong world made fail. |
| 4. Impossible wrong world: the failure described can't happen in the setup | Ask: can I actually make this go red? | Nothing: a stand-in can model a world the real setup never produces. |
| 5. A wrong world the product survives | Ask: what would the product do in that world? | Nothing: whether a world breaks the product is your word. |
| 6. Hang instead of fail: an unbounded wait turns a regression into a CI timeout | Look for waits with no bound | Nothing: nmax has no per-run timeout (§8, "Per-language limits"). |
| 7. Can't tell who did it: the observation has two possible causes (router or dyno) | Ask: what else could produce the same result? | Nothing: the [scope](glossary.md#scope) says where the setup differs from real use, unchecked. |
| 8. Proves the test, not the subject: stand-ins written only for the claim | Ask: does any product test use this stand-in? | Nothing checks that a faithful stand-in is one product tests use (§8, "Accepted limits"). |
| 9. Evidence that can't change: a pinned quote, or a recording nobody refreshes | Ask: what would turn this red? | A quote of pinned code never detects drift (§4); a quote of a live docs page is fetched again on each real-tier run. A tested claim with a [version probe](glossary.md#version-probe) goes red when the subject's version leaves the claim's range (§3). |

### The lesson

A green test is not evidence unless you have seen it fail for its stated reason, in a world the product could
actually meet. Before trusting a test, make it go red: revert the fix, flip the setting, break the subject. If you
can't, it isn't testing anything. ([learning-path.md](learning-path.md) traces this rule to its sources.)

## The worked example: Stripe

Stripe is the case nmax is built for (the user, 2026-12-13). A Stripe integration relies on a system we can only reach
as Stripe's hosted service. Tests about it:

1. are not about our code;
2. assert truth about a third-party system;
3. can't be broken to make them fail, because we can't make Stripe misbehave.

That is what nmax is for:

- **[Wrong-world stand-ins](glossary.md#wrong-world-stand-in) answer point 3.** Each is a fake Stripe behaving in the
  nearest wrong way, such as a declined card answered with 200 and an error field. The claim's test runs against
  each and must fail on its own assertion, so a pass against real Stripe means something.
- **The faithful stand-in is the Stripe fake the product's tests already use.** The claim ties that fake to reality:
  the real tier, against Stripe's test mode (which the claim's `scope` says), shows Stripe behaves as claimed; the
  fast tier shows the fake does too.
- **Drift is caught.** When Stripe changes, the claim's real tier goes red. The claim's `faithful` list names the fake
  that is now out of date, and the product tests built on that fake are the ones to recheck.
- **Inventory.** The claims, in test code, are the list of exactly what we rely on Stripe for.

Through the tree: product code relies on it (payments); we can't run our own Stripe; it isn't infrastructure; a break
hurts, since money goes wrong; and Stripe's test mode makes the real tier affordable. So: a tested claim.

## Where common technologies land

Where each technology the 14-repo review met lands in the tree. For hosted services the outcome is what the tree
gives, not a finished review of each repo.

### Ordinary tests: we run our own instance

| Technology | Why |
|---|---|
| tokio, axum, tokio-tungstenite | in-process; our tests already run the real library |
| ws, Node's runtime (`net`, TLS) | in-process |
| PyO3, pyo3-async-runtimes, CPython | in-process |
| The Ruby VM and C API, Ruby IO and fork | in-process |
| Puma, websocket-driver | in-process (Puma boots in the test) |
| rustls and the OS certificate verifier | in-process plus the local OS; public-CA cases are a fixture problem (badssl.com), not a subject |
| OS loopback networking | the local OS |
| Postgres, Redis | locally or in Docker on localhost |
| git, cargo, mise | local CLIs, deterministic |
| A CLI's local behaviour (its flags and config) | a local program we run and configure |
| Apple's Virtualization framework, a Linux guest VM | a local OS framework and a local VM: slow and host-specific, still ours to run |
| Our own other repository | runnable locally |

### "Works in CI": build and CI infrastructure

| Technology | Why |
|---|---|
| ruby-builder (prebuilt Ruby tarballs) | CI's gem build is the evidence; a comment at the workaround says why it is there |
| rb-sys-dock (cross-build images) | the release build is the evidence |

### Hosted services: candidates, then "worth testing?"

| Technology | Expected outcome |
|---|---|
| Stripe | **tested claim** (the worked example) |
| S3 | ordinary tests against a local emulator for our code; an emulator is a stand-in, so claims for the S3 behaviours we rely on where emulators may differ (error codes, edge cases) |
| Cloudflare Turnstile | **claim candidate**: sign-up depends on the siteverify response, and test keys make the real tier cheap ("Use dummy sitekeys and secret keys to test your Turnstile implementation", [Cloudflare's testing page](https://developers.cloudflare.com/turnstile/troubleshooting/testing/), read 2026-12-18) |
| Resend | **claim candidate** if we read its error or rate-limit responses |
| The Anthropic and OpenAI APIs | **claim candidate** for the response and error shapes we parse; model output itself is not a claim |
| Public data feeds the product parses (NOAA, GHCN, HRRR, CoCoRaHS) and Google's APIs | **claim candidates**: formats that drift over time, the classic real-tier case |
| Other SaaS APIs whose responses the product reads | claim candidates |
| Pwned Passwords (Have I Been Pwned's range API) | a candidate whose real tier is cheap ("The Pwned Passwords API is freely accessible without the need for a subscription and API key", [HIBP's API docs](https://haveibeenpwned.com/API/v3), read 2026-12-18); its docs state the format plainly, so a source claim if even that is too much |
| healthchecks.io, Pushover | a broken alert path fails silently, so ask "worth testing?" honestly; in the review, one `curl` line relied on healthchecks.io, and nmax there would have been a new dependency for 2 claims, so they stayed source-claim notes |
| Heroku's router | **assumption**: the heartbeat is our code, already tested; only the router is Heroku's, and a production observation already backs its facts ("Evidence", below) |
| The Hacker News API | claim candidate (item times rise with the id, which the code relies on) |
| badssl.com | not a subject: a test fixture serving broken certificates |

## Evidence

### outpunch, 2026-12-13

outpunch, a public networking library, moved 38 legacy claims onto nmax. An independent reassessment
([outpunch's record](https://github.com/techycorp/outpunch/blob/1ab8fedbae86c91bc28610a3bf55a1a2ef7f1d5a/docs/research/2026-12-13-claims-reassessment.md))
rated them 13 good, 15 weak and 10 bad, all passing both tiers: the verdicts were about value. Every subject but one
was something outpunch runs itself, so nmax was the wrong tool. A final pass kept four ordinary tests, deleted the rest
and removed nmax and the legacy manifest (outpunch's ADRs
[0003](https://github.com/techycorp/outpunch/blob/1ab8fedbae86c91bc28610a3bf55a1a2ef7f1d5a/docs/decisions/0003-in-process-libraries-get-ordinary-tests.md)
and
[0004](https://github.com/techycorp/outpunch/blob/1ab8fedbae86c91bc28610a3bf55a1a2ef7f1d5a/docs/decisions/0004-no-claims-today.md)).
Three facts remain, as written assumptions.

Rated good, then checked again against "real value to real product code, not already covered"; these four survived
as ordinary tests:

- **Cancelling the async `run_connection` closes the connection:** how users stop a tunnel; positive evidence (the
  server sees EOF).
- **`run()` releases the GIL:** nothing else catches a regression in where our own code detaches.
- **Rack writes the pong for a client ping, and the Node server does under `autoPong: false`:** the only tests of
  those writes.

Rated good but dropped on the second look, which is itself a lesson:

- **tokio's Mutex, a cancelled lock:** a real, undocumented race, but reachable only with two writers on one
  connection, and every shipped adapter uses one. Now an assumption.
- **axum's ping delivery and pong:** already covered end to end by the adapter's own heartbeat tests.
- **ws's send-callback timing:** covered deterministically by the write-stall integration test.

Bad, deleted:

- **"Port 1 refuses connections":** nothing in the product relies on it; test-setup trivia.
- **Ruby's `fork` calls `Process._fork`:** documented, already covered by a CI test, and nothing uses `Process.fork`.
- **`wait_writable` times out:** tested on a UNIX socket the product never uses.
- **The VM's timer interrupt:** nothing relies on it, and it is timing-based.
- **tokio's runtime shutdown drops tasks:** no shipped setup ever drops its runtime.

Not worth testing: **Heroku's router (the heartbeat).** The test had no target, passed when not run, and even a real
pass couldn't tell the router from the dyno. The heartbeat itself is our code, tested locally. The only
Heroku-specific facts are the router's: it forwards pings, passes pongs back, and closes an idle connection. A test
app could isolate them, but a production observation already backs them, so they stay assumptions. Heroku's docs
state the idle rule (read 2026-12-18): "The normal Heroku HTTP routing timeout rules apply to WebSocket connections"
([WebSockets](https://devcenter.heroku.com/articles/websockets)), and "each byte sent (either from the client or from
your app process) resets a rolling 55 second window"
([HTTP routing, Timeouts](https://devcenter.heroku.com/articles/http-routing#timeouts)).

A simple system test beats claims: **the Node write stall.** Three claims (kernel back-pressure, Node's write
callback, ws's callback) were replaced by one integration test that stalls a real client and asserts the server
disconnects it.

Infrastructure: the **ruby-builder and rb-sys-dock** claims only explained why the gem build carries a workaround. CI
building the gem is the evidence.

### The 14-repo review, 2026-12-13

Two blind reviews of every legacy test and claim in 14 repositories disagreed on 226 rows. Grouping those rows by the
one reason that settles each gave the segments below, each decided by the user. Use them as a checklist.

| Verdict | Reason | Rows | Example |
|---|---|---|---|
| delete | the product works either way: its own check or fallback handles both answers | 55 | Stripe "a canceled subscription refuses a card update": the product only updates live subscriptions |
| delete | already exercised by an existing test through our code | 39 | a Raspberry Pi tool's limit tests, covered by its integration test on a real Pi |
| delete | no product code uses the feature (never built, a removed design, or only another component) | 33 | a command guard's git tests for rules never written; a product that never sets Stripe's `cancel_at` |
| delete | only the test harness, a stand-in or dev tooling relies on it | 20 | `sudo` facts used only by a VM test harness |
| ordinary test | a local subject we can run, and our code relies on it | 17 | `mise exec` applies the repo's Rust pin |
| delete, source-claim note | the docs state it plainly | 13 | Google's `ZERO_RESULTS` (later moved to nmax, below) |
| delete, code comment | only explains a design choice; the product never takes that path | 12 | journald facts that explain moving the journal to the data disk |
| delete | a duplicate of another row | 8 | a claim copied for a second fake |
| delete, source-claim note | a core, stable guarantee the docs state | 7 | `rename` is atomic; a DOM `once` listener is removed after it runs |
| ordinary test | really our own code, config, image or data | 6 | a product's own VM image's certificate blocklist |
| nmax | hosted and relied on, even though a break fails loudly | 9 | OpenAI's sign-in reply fields; CoCoRaHS's export formats |
| nmax | hosted, relied on, a silent break, and the docs don't pin it | 4 | a Stripe invoice's subscription link: if it moves, payment events drop silently |
| delete | tests nothing as written | 3 | a Prefect version check that skips, and passes, when no server is set |

Then the user moved 17 more rows to nmax: hosted facts the product relies on that had been deleted only because a
break would be loud or the docs state them (Stripe's period end on the subscription item, Stripe's idempotency,
anonymous access to NOAA's GHCN bucket). That is rule 13. Cost still counts: the healthchecks.io exit-code pings went
back to source-claim notes, because one `curl` line relies on them and nmax there would be a new dependency for 2
claims.

The lesson: a claim can sound valuable and still have no product code relying on it, because the product already
guards against both outcomes. Check the relying code before keeping a claim (rule 14).

## Known limits

- **For a subject in our own process,** nmax runs the real code only in the real tier, which is opt-in; the fast
  tier, the one an ordinary test run includes, sees only stand-ins. So in CI a claim checks less than a plain test on
  the real library would: another reason such subjects get ordinary tests (rule 2).
- **A source claim quoting code** is pinned to a commit, and nothing compares that commit with the version the
  lockfile installs ([product.md](product.md), §4), so upgrading the library leaves it green. One quoting a live docs
  page goes red when the quoted words change or disappear.
