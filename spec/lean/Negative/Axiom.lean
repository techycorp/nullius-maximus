-- expect: Negative.Axiom.negAxiom uses Negative.Axiom.negBad
namespace Negative.Axiom

axiom negBad : False

theorem negAxiom : 1 = 2 := negBad.elim

end Negative.Axiom
