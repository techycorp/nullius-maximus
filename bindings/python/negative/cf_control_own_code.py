# expect-at: 8:71
# expect-rule: reportArgumentType
# expect-text: Argument of type "OwnCodeStandIn[Geo]" cannot be assigned to parameter "control"
import nmax
from negative.support import GEO, Geo, own, zero


@nmax.claim(GEO, statement="s", scope="a toy", version="any", control=own, fails_if=[zero])
def c(_geo: Geo, _t: nmax.Run) -> None:
    pass
