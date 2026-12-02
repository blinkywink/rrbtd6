"""Cheap static checks over every tools/ script, so a typo or a shadowed name fails here instead of
in a player's setup (0.817: export_map_mechanics.py rebound the name of a dict its nested
convert() read to a bool later in the same function, and setup crashed at map_mechanics).

    python -I tools/tests/test_tools_lint.py

- Every tools/**/*.py compiles.
- No function rebinds a name (plain assignment, loop, with) after defining a nested function that
  reads it and then still uses that function (it sees the new value: the 0.817 crash). A
  deliberate one carries "# lint: rebinds closure" on the rebinding line.
- No name a function reads is defined nowhere: not local, not in an enclosing function, not at
  module level, not a builtin (pyflakes' undefined name; modules with a star import are skipped).
"""
import ast
import builtins
import sys
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
SKIP_PARTS = {".venv", "__pycache__", "node_modules"}
MARK = "lint: rebinds closure"


def sources():
    """The repository's tools/*.py (git ls-files; without git, every file but tools/external, the
    third-party trees that aren't ours)."""
    import subprocess
    try:
        listed = subprocess.run(["git", "ls-files", "-z", "--", "*.py"], cwd=TOOLS, capture_output=True, check=True).stdout
        paths = [TOOLS / p for p in listed.decode("utf-8").split(chr(0)) if p]
    except (OSError, subprocess.CalledProcessError):
        paths = [p for p in TOOLS.rglob("*.py") if "external" not in p.relative_to(TOOLS).parts[:1]]
    for path in sorted(paths):
        if path.is_file() and not SKIP_PARTS & set(path.relative_to(TOOLS).parts):
            yield path


def bound_names(node):
    """Names a function body binds itself (not inside nested functions / classes / lambdas):
    {name: [line, ...]}."""
    out = {}
    augmented = set()

    def add(name, line):
        out.setdefault(name, []).append(line)

    def targets(t, line):
        if isinstance(t, ast.Name):
            add(t.id, line)
        elif isinstance(t, (ast.Tuple, ast.List)):
            for e in t.elts:
                targets(e, line)
        elif isinstance(t, ast.Starred):
            targets(t.value, line)

    def walk(n):
        for child in ast.iter_child_nodes(n):
            if isinstance(child, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                add(child.name, child.lineno)
                if isinstance(child, ast.ClassDef):
                    continue
                for d in child.decorator_list:
                    walk(d)
                continue
            if isinstance(child, (ast.Lambda, ast.ListComp, ast.SetComp, ast.DictComp, ast.GeneratorExp)):
                continue
            if isinstance(child, ast.Assign):
                for t in child.targets:
                    targets(t, child.lineno)
            elif isinstance(child, ast.AnnAssign) and child.target is not None:
                targets(child.target, child.lineno)
            elif isinstance(child, ast.AugAssign):
                # (x += ...: the same object for a list / set, a counter the closure means to read.)
                augmented.add((child.target.id if isinstance(child.target, ast.Name) else None, child.lineno))
            elif isinstance(child, (ast.For, ast.AsyncFor)):
                targets(child.target, child.lineno)
            elif isinstance(child, (ast.With, ast.AsyncWith)):
                for item in child.items:
                    if item.optional_vars is not None:
                        targets(item.optional_vars, child.lineno)
            elif isinstance(child, ast.ExceptHandler) and child.name:
                add(child.name, child.lineno)
            elif isinstance(child, (ast.Import, ast.ImportFrom)):
                for a in child.names:
                    add((a.asname or a.name).split(".")[0], child.lineno)
            elif isinstance(child, ast.NamedExpr):
                targets(child.target, child.lineno)
            walk(child)
    walk(node)
    for name, line in augmented:
        if name and name not in out:
            out[name] = []  # (bound here, for the undefined-name check; not a rebinding)
    if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda)):
        a = node.args
        for arg in a.posonlyargs + a.args + a.kwonlyargs + [x for x in (a.vararg, a.kwarg) if x]:
            add(arg.arg, node.lineno)
    return out


def loaded_names(node):
    """Names read anywhere inside node (nested scopes included), and the names it can't be reading
    from outside: nonlocal / global ones and any a scope inside it binds (comprehension and loop
    variables, lambda and nested functions' parameters and locals; conservative)."""
    loads, declared = set(), set()
    for n in ast.walk(node):
        if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load):
            loads.add(n.id)
        elif isinstance(n, (ast.Nonlocal, ast.Global)):
            declared.update(n.names)
        elif isinstance(n, ast.comprehension):
            declared.update(t.id for t in ast.walk(n.target) if isinstance(t, ast.Name))
        elif isinstance(n, (ast.Lambda, ast.FunctionDef, ast.AsyncFunctionDef)) and n is not node:
            declared.update(bound_names(n))
    return loads, declared


def nested_functions(node):
    """Function definitions directly in node's body (not inside a deeper function)."""
    out = []

    def walk(n):
        for child in ast.iter_child_nodes(n):
            if isinstance(child, (ast.FunctionDef, ast.AsyncFunctionDef)):
                out.append(child)
            elif not isinstance(child, (ast.ClassDef, ast.Lambda)):
                walk(child)
    walk(node)
    return out


def closure_rebinds(tree, lines):
    problems = []
    for fn in ast.walk(tree):
        if not isinstance(fn, (ast.FunctionDef, ast.AsyncFunctionDef)):
            continue
        outer = bound_names(fn)
        for inner in nested_functions(fn):
            loads, declared = loaded_names(inner)
            own = bound_names(inner)
            end = getattr(inner, "end_lineno", inner.lineno)
            for name in sorted(loads - set(own) - declared):
                if name == inner.name:
                    continue
                later = [line for line in outer.get(name, ()) if line > end and MARK not in lines[line - 1]]
                earlier = [line for line in outer.get(name, ()) if line < inner.lineno]
                # ... and the function is used after that (called, or passed on, below the
                # rebinding: then it sees the new value).
                uses = [n.lineno for n in ast.walk(fn) if isinstance(n, ast.Name) and n.id == inner.name
                        and isinstance(n.ctx, ast.Load)]
                if later and earlier and any(u > later[0] for u in uses):
                    problems.append(f"line {later[0]}: '{name}' rebound after {inner.name}() (line {inner.lineno}) reads it, "
                                    f"which runs after (line {max(uses)})")
    return problems


def undefined_names(tree):
    if any(isinstance(n, ast.ImportFrom) and any(a.name == "*" for a in n.names) for n in ast.walk(tree)):
        return []
    module = set(bound_names(tree)) | set(dir(builtins)) | {"__file__", "__name__", "__doc__", "__spec__",
                                                            "__builtins__", "__loader__", "__package__"}
    # Names any scope declares global: assigned to the module from inside a function.
    for n in ast.walk(tree):
        if isinstance(n, ast.Global):
            module.update(n.names)
    problems = []

    def check(fn, enclosing):
        scope = enclosing | set(bound_names(fn))
        for n in ast.walk(fn):
            # Comprehension and lambda variables, class bodies: bound where they're used.
            if isinstance(n, (ast.comprehension,)):
                for t in ast.walk(n.target):
                    if isinstance(t, ast.Name):
                        scope.add(t.id)
            elif isinstance(n, ast.Lambda):
                scope.update(bound_names(n))
            elif isinstance(n, ast.ClassDef):
                scope.update(bound_names(n))
        for inner in nested_functions(fn):
            check(inner, scope)
        own_loads = set()
        stack = list(ast.iter_child_nodes(fn))
        while stack:
            n = stack.pop()
            if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)):
                continue  # (checked on its own, with its own names)
            if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load):
                own_loads.add((n.id, n.lineno))
            stack.extend(ast.iter_child_nodes(n))
        for name, line in sorted(own_loads):
            if name not in scope and name not in module:
                problems.append(f"line {line}: undefined name '{name}'")

    for fn in nested_functions(tree):
        check(fn, set())
    return sorted(set(problems))


class ToolsLint(unittest.TestCase):
    def test_every_script_compiles_without_rebound_closures_or_undefined_names(self):
        failures = []
        for path in sources():
            text = path.read_text(encoding="utf-8")
            rel = path.relative_to(TOOLS)
            try:
                tree = ast.parse(text, filename=str(path))
                compile(text, str(path), "exec")
            except SyntaxError as e:
                failures.append(f"{rel}: {e}")
                continue
            lines = text.splitlines()
            failures += [f"{rel} {p}" for p in closure_rebinds(tree, lines)]
            failures += [f"{rel} {p}" for p in undefined_names(tree)]
        self.assertEqual(failures, [], "\n" + "\n".join(failures))

    def test_the_0817_crash_is_caught(self):
        source = ("def export(objs):\n"
                  "    shared = {1: 2}\n"
                  "    def convert(ref):\n"
                  "        return shared.get(ref)\n"
                  "    for o in objs:\n"
                  "        shared = o in objs\n"
                  "    return convert(1)\n")
        tree = ast.parse(source)
        self.assertTrue(closure_rebinds(tree, source.splitlines()))
        self.assertTrue(undefined_names(ast.parse("def f():\n    return missing_name\n")))
        self.assertFalse(undefined_names(ast.parse("import os\ndef f(a):\n    return [x for x in a] + [os.sep]\n")))


if __name__ == "__main__":
    unittest.main(argv=[sys.argv[0]])
