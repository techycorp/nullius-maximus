# expect-at: 15:15
# expect-rule: reportArgumentType
# expect-text: Argument of type "list[Perturbation[Geo]]" cannot be assigned to parameter "faithful"
import nmax
from negative.support import GEO, Geo, flipped, known, zero


@nmax.claim(
    GEO,
    statement="s",
    scope="a toy",
    version="any",
    control=known,
    fails_if=[zero],
    faithful=[flipped],
)
def c(_geo: Geo, _t: nmax.Run) -> None:
    pass
