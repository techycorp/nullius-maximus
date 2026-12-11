# expect-at: 8:71
# expect-rule: reportArgumentType
# expect-text: Argument of type "Assumption" cannot be assigned to parameter "control"
import nmax
from negative.support import GEO, Geo, stateless, zero


@nmax.claim(GEO, statement="s", scope="a toy", version="any", control=stateless, fails_if=[zero])
def c(_geo: Geo, _t: nmax.Run) -> None:
    pass
