# Q7: how widely nmax's own docs describe a subject

Problem: [when-to-use-nmax.md](../../when-to-use-nmax.md) recommends claims only for a
[hosted subject](../../glossary.md#hosted-subject), and ordinary tests for libraries, local programs and the OS. The
[README](../../../README.md) ("an API, a CLI, a library, the OS"), [product.md](../../product.md) §2 and the glossary's
[subject](../../glossary.md#subject) still present all of those as what claims are for, and nmax's own claims
(product.md §7) include some about git and Cargo, which run locally.

Options:

- a) keep them as they are: nmax can claim any subject, and the guide says when that is worth it
- b) narrow the README's and product.md's framing to hosted subjects, keeping the glossary's broad subject
- c) narrow the glossary's subject too, and move nmax's own claims about local programs to ordinary tests

Recommended: b. A first-time reader meets the README before the guide, and its list of examples points at the cases
the guide steers away from; the tool itself still accepts any subject, which its own claims rely on.

## Outcome

Answer: b, from the director, relaying the user's global rule, 2026-12-18. Claims are for hosted services we can't
run ourselves; a library, a local program, our own other repository or Docker on localhost gets ordinary tests, and
build and CI infrastructure counts as "works in CI". The glossary's [subject](../../glossary.md#subject) stays broad.

What changed:

- The [README](../../../README.md)'s opening line names hosted services you can't run yourself instead of "an API, a
  CLI, a library, the OS", and a new sentence before its link to the guide sends what you can run yourself to
  ordinary tests and build and CI infrastructure to "works in CI".
- [product.md](../../product.md): §1's opening names a hosted service instead of "an API, an SDK, a CLI, a
  database"; §2 keeps the subject's definition and adds that nmax accepts any subject but claims are for a hosted
  subject, linking the guide; §2's triage applies to facts worth a claim; §7 adds a note on why nmax keeps its own
  claims about git, Cargo and the wrappers' runners and libraries.
- The shipped package READMEs (the six crates' and the three bindings') open with the same hosted-service framing as
  the README.
- nmax's own claims and the glossary are unchanged.
