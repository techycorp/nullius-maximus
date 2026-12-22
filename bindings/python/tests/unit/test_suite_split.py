"""The suite's split: `just py-check`, the fast loop, deselects the `child` marker, and
`just slow-python` runs every test under the coverage gate. A test module that starts a child
process (it imports `subprocess`, `multiprocessing` or the suite's `children` helper,
tests/children.py, which wraps `subprocess`, at any depth; or it names `os.system`,
`os.popen`, `os.fork*`, `os.exec*` or `os.spawn*`) carries `pytestmark = pytest.mark.child`,
and one that starts none doesn't, so neither loop loses a test to a missing or a needless
mark."""

import ast
from pathlib import Path

import pytest

TESTS = Path(__file__).resolve().parents[1]

CHILD_MODULES = frozenset({"subprocess", "multiprocessing", "children"})
OS_SPAWNERS = ("system", "popen", "fork", "exec", "spawn")


def modules() -> list[Path]:
    """The suite's test modules."""
    found = sorted(TESTS.rglob("test_*.py"))
    assert len(found) > 20, found
    return found


def spawns(node: ast.AST) -> bool:
    """Whether `node` imports a module that starts children, or names one of `os`'s spawners."""
    match node:
        case ast.Import(names=aliases):
            return any(a.name.split(".")[0] in CHILD_MODULES for a in aliases)
        case ast.ImportFrom(module=str(module)):
            return module.split(".")[0] in CHILD_MODULES
        case ast.Attribute(value=ast.Name(id="os"), attr=attr):
            return attr.startswith(OS_SPAWNERS)
        case _:
            return False


def starts_a_child(tree: ast.Module) -> bool:
    return any(spawns(node) for node in ast.walk(tree))


def marked_child(tree: ast.Module) -> bool:
    return any(
        isinstance(node, ast.Assign)
        and [ast.unparse(t) for t in node.targets] == ["pytestmark"]
        and ast.unparse(node.value) == "pytest.mark.child"
        for node in tree.body
    )


@pytest.mark.parametrize("path", [pytest.param(p, id=p.name) for p in modules()])
def test_a_module_must_be_marked_child_exactly_when_it_starts_a_child_process(path: Path) -> None:
    tree = ast.parse(path.read_text())
    assert (path.name, marked_child(tree)) == (path.name, starts_a_child(tree))


def test_the_suite_must_hold_both_child_modules_and_in_process_modules() -> None:
    trees = [ast.parse(p.read_text()) for p in modules()]
    children = [t for t in trees if starts_a_child(t)]
    assert 0 < len(children) < len(trees)
