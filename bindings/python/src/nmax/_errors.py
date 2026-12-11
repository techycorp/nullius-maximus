"""nmax's own exceptions."""


class DeclarationError(Exception):
    """A declaration nmax refuses: the core's checks' refusals, one per line, or a registration
    rule's."""


class RunError(Exception):
    """A call the run handle refused: its cause is in the claim's report, or the run had ended."""


class NmaxRed(Exception):
    """A red claim: its message is the header, the reasons and the block of runs (writer's call
    14). The plugin shows the message alone."""


class StrictModeError(Exception):
    """Strict mode's refusal (S1 c, Decision 44): a stub registered through a hooked mocking
    library outside a stand-in's factory. Not an `AssertionError`, so inside a clause it errors
    the run; not an `ImportError`, so `pytest.importorskip` never turns it into a skip."""
