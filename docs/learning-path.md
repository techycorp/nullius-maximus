# Learning path: why a real-tier test is a proof

nullius-maximus's rules (soundness, positive controls, "a test never seen to
fail is unverified") aren't invented here. They are old ideas from logic,
philosophy of science, statistics and experimental design, applied to tests.
This page maps those fields, shows where each rule comes from, and gives a
reading order.

The descriptions of sources below are summaries, not checked against the
full texts. Every link was checked to load on 2026-12-19.

A [subject](glossary.md#subject) is the outside system a claim is about; a
[real-tier test](glossary.md#real-tier-test) is a claim's test run against
the real one. Older text calls them the vendor and the vendor test.

## The one question

Every field below answers part of the same question:

> **Would this observation have come out differently if the claim were false?**

If not, a pass tells you nothing. A test that passes whether or not its
claim holds is a measurement that reads the same in every world, and it
carries zero information.

## Two intuitions to hold onto

**The metal detector.** A detector that beeps over metal proves nothing on
its own: one that always beeps does the same. You also have to wave it over
wood and hear silence. And a detector that never beeps passes the wood test,
so you need both checks:

| Detector | Over metal | Over wood | Broken how |
|---|---|---|---|
| Always beeps | beep ✓ | beep ✗ | passes when the claim is false (unsound) |
| Dead | silent ✗ | silent ✓ | fails when the claim is true (incomplete) |
| Working | beep ✓ | silent ✓ | neither |

In testing, a dead test turns CI red and gets fixed. A test that always
passes stays green forever. So the check that needs a rule is the silent
one: run the test in a world where the claim is false, and see it fail.

**The action that already happened.** Claim: "`docker run X` leaves X
running". A test that only checks "X is running" afterwards passes even
when `docker run` does nothing, if X was already running. A claim about an
action is a claim about a change: assert the state before (not running)
and after (running).

## The map

### 1. Logic: what a claim is

- **Contraposition.** "Pass ⇒ C" means the same as "¬C ⇒ fail". The second
  form is the one you can test: build a world where C is false and run the
  test there.
- **Soundness and completeness.** Sound: everything the test passes is
  true. Complete: everything true, the test passes.
- **Possible worlds.** A claim is the set of worlds where it holds. A test
  is sound when every world where it passes is inside that set.
- **Hoare logic.** `{pre} action {post}`: a claim about an action holds
  only from states where `pre` is true. When `pre` is false, the triple is
  vacuously true, which is the docker example above.

#### Modal logic, simply

Modal logic adds "necessarily" and "possibly" to logic: "necessarily P"
means P holds in every possible world, "possibly P" that it holds in at
least one. With "today" as the worlds, every way today could have turned
out:

- **Possibly raining:** it rains in at least one of those worlds. True.
- **Necessarily raining:** it rains in all of them. False: some are sunny.
- **Necessarily, if it's raining the ground is wet:** in every world where
  it rains, the ground is wet. True, assuming nothing covers the ground.

Why it matters for tests: it separates "true here" from "true everywhere",
which tests blur.

- A test run sees one world, the one it ran in. A pass shows the claim held
  there: *possibly* true.
- Code relies on the claim in every world it will meet: other machines,
  other states, other days. That's a *necessarily* claim.
- Soundness is a *necessarily* statement about the test: in every world
  where the test passes, the claim holds. One run can't show that. You have
  to think about other worlds, above all the ones where the claim is false,
  and check the test fails there. A ¬C world is a possible world visited on
  purpose.

#### What a world is

A world has two parts:

1. **How the subject behaves:** whether the claim is true. Under C,
   `docker run X` starts X. Under ¬C it doesn't, for example because it
   does nothing.
2. **The starting state:** X already running or not, the daemon up or
   down, the image pulled or not.

Each combination is a world. The test must fail in every ¬C world, from
any starting state, and pass in every C world it will actually meet.

| World | Subject | Starting state | Test that only checks "X is running" after | Test that asserts "not running" first |
|---|---|---|---|---|
| Normal | C | X stopped | passes ✓ | passes ✓ |
| Broken | ¬C (`run` does nothing) | X stopped | fails ✓ | fails ✓ |
| Broken, dirty start | ¬C | X already running | **passes ✗** (vacuous) | fails ✓ |
| Daemon down | either | daemon not running | fails, loudly | fails, loudly |

The third row is the dangerous one: the claim is false and the test stays
green. The fourth isn't a soundness problem. An assumption the test
depends on didn't hold (Duhem–Quine, below), and it shows up as red, so
nobody is fooled. The worlds to look for are the ones where a test stays
green when it shouldn't.

Read: [Hoare logic](https://en.wikipedia.org/wiki/Hoare_logic);
[Possible worlds (SEP)](https://plato.stanford.edu/entries/possible-worlds/);
[Modal logic (SEP)](https://plato.stanford.edu/entries/logic-modal/);
[Design by contract](https://en.wikipedia.org/wiki/Design_by_contract)
(pre- and postconditions in programming).

### 2. Philosophy of science: when an observation is evidence

- **Falsifiability (Popper).** A claim is worth something only if some
  observation could refute it.
- **Severe testing (Mayo).** A claim passes a severe test only if the test
  would very probably have failed were the claim false. This is our
  soundness rule, almost word for word, and the closest single framework
  to nullius-maximus.
- **Duhem–Quine.** A test never checks one claim alone. It also checks its
  assumptions: the probe works, the network is up, the starting state is
  what you think. A failure, or a pass, can come from any of them. Positive
  controls and asserted preconditions pin those assumptions down.

Read: [Falsifiability](https://en.wikipedia.org/wiki/Falsifiability);
[Karl Popper (SEP)](https://plato.stanford.edu/entries/popper/);
[Duhem–Quine thesis](https://en.wikipedia.org/wiki/Duhem%E2%80%93Quine_thesis);
[Underdetermination of scientific theory (SEP)](https://plato.stanford.edu/entries/scientific-underdetermination/);
[Scientific method (SEP)](https://plato.stanford.edu/entries/scientific-method/).

### 3. Statistics and information: how much a result tells you

- **Likelihood ratio.** How much a pass should move your belief in C is
  P(pass | C) / P(pass | ¬C). A test that passes in both worlds has a ratio
  of 1: no evidence. Normal runs only show the top half; seeing the test
  fail under ¬C shows the bottom half, which is the half that decides.
- **Sensitivity and specificity.** Treat the test as a classifier for C.
  Passing when C is false is a false positive; failing when C is true is a
  false negative (flakiness).
- **Hypothesis testing.** Type I and II errors, and power: how likely the
  test is to catch a false claim.

Read: [Likelihood ratios in diagnostic testing](https://en.wikipedia.org/wiki/Likelihood_ratios_in_diagnostic_testing);
[Sensitivity and specificity](https://en.wikipedia.org/wiki/Sensitivity_and_specificity);
[Philosophy of statistics (SEP)](https://plato.stanford.edu/entries/statistics/);
[Bayesian epistemology (SEP)](https://plato.stanford.edu/entries/epistemology-bayesian/).

### 4. Experimental design: how to build the test

- **Controls.** A positive control shows the probe can see the effect; a
  negative control shows it stays silent when there's nothing to see.
  Essential for a claim that something is refused: a broken probe also
  "sees no access".
- **Confounders.** Something other than the thing under test that changes
  the outcome. An X already running is a confounder of "`docker run` starts
  X".
- **Before/after measurement.** Measure the change, not just the end state.

Read: [Scientific control](https://en.wikipedia.org/wiki/Scientific_control);
[Confounding](https://en.wikipedia.org/wiki/Confounding).

### 5. Causal inference: what "would have been different" means

- **Counterfactuals.** "If C were false, the test would fail" is a
  counterfactual statement.
- **Interventions.** You learn what causes what by changing one thing on
  purpose and holding the rest fixed. A ¬C switch (an environment variable,
  a shim or a fake mode that makes C false) is an intervention: it moves a
  test from "it passed" to "it passes because C holds".

Read: [Counterfactuals (SEP)](https://plato.stanford.edu/entries/counterfactuals/);
[Causal models (SEP)](https://plato.stanford.edu/entries/causal-models/).

### 6. Software testing: the same ideas, engineered

- **Mutation testing.** Make many small deliberate bugs in the code
  (flip a `<` to `<=`, delete a line), run the tests against each one, and
  flag every mutant no test fails on as a gap in the tests. The ¬C switch
  is a mutation of the subject.
  The *coupling effect* is the assumption that catching nearby wrong worlds
  also catches far ones; it's why we test the nearest wrong model.
- **The test oracle problem.** How a test knows the right answer.
- **Property-based testing.** Run the test over many generated inputs or
  starting states, not one: the answer to "one starting state isn't all of
  them".
- **Contract tests.** One test body run against both the fake and the real
  system, so the fake can't drift from what the assertions check.

Read: [Mutation testing](https://en.wikipedia.org/wiki/Mutation_testing);
[Test oracle](https://en.wikipedia.org/wiki/Test_oracle);
[QuickCheck](https://en.wikipedia.org/wiki/QuickCheck) (the original
property-based testing tool).

#### The TDD parallel

Test-driven development's red-green cycle is the same logic:

- **Red:** before the code exists, the claim "the code does X" is false.
  Watching the test fail there is checking ¬C ⇒ fail.
- **Green:** after the code is written, the test passes: C ⇒ pass.

TDD's "never trust a test you haven't seen fail" is nullius-maximus's "a
test never seen to fail is unverified". The logic is the same, though TDD
wasn't, as far as we know, explicitly derived from Popper or Mayo.

Where real-tier tests differ:

1. **TDD gets the ¬C world for free.** Unwritten code is a world where the
   claim is false. You can't un-implement a subject's API, so a real-tier test's ¬C
   world has to be built on purpose: the ¬C switch.
2. **TDD's red is the farthest wrong model, not the nearest.** "Nothing
   implemented" fails almost any test. It doesn't show the test rejects a
   nearly-right implementation (an off-by-one, a no-op on an
   already-running container). That's what mutation testing and rule 2
   (discrimination) cover.
3. **"Fails for the right reason"** is a TDD rule, and it's rule 3 here. A
   red from a compile error or a missing method isn't the red you wanted;
   the test must fail on its own assertion, as a refusal test must assert
   the refusal's own message.
4. **Red happens once.** Later refactors or subject changes can quietly make
   the test unable to fail. Recording when a test was last seen to fail
   addresses that.

Read: [Test-driven development](https://en.wikipedia.org/wiki/Test-driven_development).

## Where each rule comes from

| nullius-maximus rule | Comes from |
|---|---|
| 1. Soundness: ¬C ⇒ the test fails | contraposition; Popper; Mayo's severity |
| 2. Discrimination: fails under the nearest wrong model | likelihood ratio; power; mutation testing's coupling effect |
| 3. Positive control for a refusal | experimental controls; Duhem–Quine |
| 4. Definedness before properties | Duhem–Quine (a missing value is an unchecked assumption) |
| 5. Equivalence: the assertion states exactly the claim | measurement validity |
| 6. Totality: every test backs a claim | bookkeeping, not science: the manifest |
| 7. Initial state: test an action as a change | Hoare preconditions; confounders; before/after measurement |
| The ¬C switch and "seen to fail" | causal intervention; mutation testing |
| The [claim header](glossary.md#claim-header) (`Claim:`, `Fails if:`, `Control:`) | writing ¬C down, so a reviewer can check it |

## Properties of a good real-tier test

Soundness and completeness are properties of the test across all worlds.
Soundness can only break in a world where the claim is false, so that's
where you check it; completeness can only break where the claim is true.

| Property | Means | Checked in |
|---|---|---|
| Sound | never passes when the claim is false: Pass ⇒ C | ¬C worlds |
| Complete | never fails when the claim is true: C ⇒ Pass | C worlds |

**1. The core: is the test a proof?**

- **Sound:** it never passes when the claim is false (¬C ⇒ fail). Mayo's
  severity.
- **Complete:** it never fails when the claim is true (C ⇒ pass). In
  practice: not flaky.

**2. What makes soundness hold in practice**

- **Discriminating:** it fails under the nearest wrong model, not just a
  far-off broken one (rule 2).
- **Controlled:** a claim that something is refused also shows the allowed
  case succeeds in the same test (rule 3).
- **Fails for the right reason:** it asserts the subject's own signature (an
  error code, a message, a terminal state), never just "it failed"
  (rule 3).
- **Defined first:** it asserts a value exists before asserting a property
  of it (rule 4).
- **Equivalent:** the assertion states exactly the claim, no weaker and no
  stronger (rule 5).
- **Independent of the starting state:** a claim about an action is tested
  as a change, from any state the test might start in (rule 7).

**3. Evidence it works**

- **Seen to fail:** observed failing in a ¬C world.
- **Recently passed:** a recorded pass against the real system, not years
  old and not on an older subject version.

**4. Where it fits**

- **Relevant:** it backs a claim some fake or code relies on (rule 6), or is
  declared as a measurement.
- **Readable:** its header states the claim, the ¬C world and the control,
  so a reviewer can judge its soundness without running it.

**General hygiene, for any test:** deterministic, with no fixed sleeps;
failure messages that show the observed value; cleans up what it creates;
cheap to run; never logs secrets.

## Reading order

1. **Start (an hour):**
   [Deborah Mayo, "Severe Testing", LSE Philosophy talk (video)](https://www.youtube.com/watch?v=OPKIvn0n_Xc),
   then [Falsifiability](https://en.wikipedia.org/wiki/Falsifiability) and
   [Scientific control](https://en.wikipedia.org/wiki/Scientific_control).
2. **The core idea in writing:**
   [Mayo & Spanos, "Severe testing as a basic concept in a Neyman–Pearson philosophy of induction" (2006, PDF)](https://errorstatistics.com/wp-content/uploads/2013/12/2006mayo_spanos_severe_testing.pdf).
   Assumes some statistics (type I/II errors, p-values).
3. **The same, from the statistics side:**
   [Mayo & Cox, "Frequentist statistics as a theory of inductive inference" (2006, arXiv)](https://arxiv.org/abs/math/0610846).
4. **The rest of the map:** the SEP entries listed under each field above.
   Rigorous and free.
5. **The software side:** [Mutation testing](https://en.wikipedia.org/wiki/Mutation_testing),
   [Test oracle](https://en.wikipedia.org/wiki/Test_oracle),
   [Hoare logic](https://en.wikipedia.org/wiki/Hoare_logic).
6. **Going deeper:** Mayo's book, *Statistical Inference as Severe Testing:
   How to Get Beyond the Statistics Wars* (Cambridge University Press,
   2018; [publisher's page](https://www.cambridge.org/core/books/statistical-inference-as-severe-testing/D9DF409EF568090F3F60407FF2B973B2),
   not free). For a free map of the book:
   [chapter abstracts (PDF)](https://errorstatistics.com/wp-content/uploads/2023/01/abstracts-and-keywords-sist-1.pdf),
   and [Mayo's blog](https://errorstatistics.com/).
