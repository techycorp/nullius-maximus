# expect-at: 15:15
# expect-rule: reportArgumentType
# expect-text: Argument of type "list[StandIn[Clock]]" cannot be assigned to parameter "faithful"
import nmax
from negative.support import GEO, Geo, frozen, known, zero


@nmax.claim(
    GEO,
    statement="s",
    scope="a toy",
    version="any",
    control=known,
    fails_if=[zero],
    faithful=[frozen],
)
def c(_geo: Geo, _t: nmax.Run) -> None:
    pass
