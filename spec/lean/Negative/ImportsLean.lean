import Lean
-- expect: is loaded, but only Init and Negative.ImportsLean may be
namespace Negative.ImportsLean

theorem negTrivial : 1 = 1 := rfl

end Negative.ImportsLean
