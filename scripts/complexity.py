#!/usr/bin/env python3
"""Fails when a function or a file is too hard to follow, in Rust, Swift, C# and TypeScript.

    scripts/complexity.py [path...]     (scripts/complexity.sh installs lizard, which it needs)

Convention: docs/code-style.md. The limits are the same for all the languages, and so is what
counts: a `match` or `switch` is one decision however many cases it has, because the compiler
checks that none is missing, and passing an error on (`?` in Rust) is none, like an exception.
"""

import sys
from pathlib import Path

import lizard
from lizard_languages import csharp, rust

ROOT = Path(__file__).resolve().parent.parent
SOURCES = [
    "src",
    "tests",
    "macos/Sources",
    "macos/Tests",
    "windows",
    "server/src",
    "server/test",
]
LANGUAGES = {".rs", ".swift", ".cs", ".ts"}
# It only has lines to count.
MARKUP = {".xaml"}
# What a build writes, and the examples of the tests.
SKIPPED = {"Generated", "XatCore", "xat_coreFFI", "obj", "bin", "testdata"}

MAX_CYCLOMATIC = 10
MAX_COGNITIVE = 15
MAX_FUNCTION_LINES = 60
MAX_PARAMETERS = 5
MAX_FILE_LINES = 400
# In Rust the unit tests go at the end of the file that they test.
UNIT_TESTS = "\n#[cfg(test)]\nmod tests {\n"


class MatchIsOneDecision(rust.RustStates):
    """lizard counts every arm after the first one."""

    def _state_global(self, token):
        if token == "=>" and self._in_match_arms:
            if not self._seen_match_arm:
                self.context.add_condition()
            self._seen_match_arm = True
            return
        super()._state_global(token)


def count_the_same_in_every_language():
    # `where` only says what a generic type has to be.
    rust.RustReader._control_flow_keywords = {"if", "for", "while", "loop"}
    rust.RustReader._ternary_operators = set()
    rust.RustStates = MatchIsOneDecision
    # A default value is not counted in Rust or Swift either.
    csharp.CSharpReader._ternary_operators = {"?"}


def sources(paths):
    for path in paths:
        files = [path] if path.is_file() else sorted(path.rglob("*"))
        for file in files:
            if file.suffix in LANGUAGES | MARKUP and not SKIPPED.intersection(file.parts):
                yield file


def problems(analyze, file):
    text = file.read_text(encoding="utf-8-sig")
    code, _, tests = text.partition(UNIT_TESTS)
    for part, content in [("the file", code), ("its unit tests", tests)]:
        lines = len(content.splitlines())
        if lines > MAX_FILE_LINES:
            yield 1, f"{part}: {lines} lines (at most {MAX_FILE_LINES}), split it by subject"
    if file.suffix in MARKUP:
        return
    for function in analyze.analyze_source_code(str(file), text).function_list:
        measures = [
            ("cyclomatic complexity", function.cyclomatic_complexity, MAX_CYCLOMATIC),
            ("cognitive complexity", function.cognitive_complexity, MAX_COGNITIVE),
            ("lines", function.length, MAX_FUNCTION_LINES),
            ("parameters", parameters(function), MAX_PARAMETERS),
        ]
        for name, value, limit in measures:
            if value > limit:
                yield function.start_line, f"{function.name} has {value} {name} (at most {limit})"


def parameters(function):
    names = [name for name in function.parameters if name not in ("self", "mut")]
    return len(names)


def main():
    count_the_same_in_every_language()
    chosen = [Path(path).resolve() for path in sys.argv[1:]]
    paths = chosen or [ROOT / source for source in SOURCES]
    analyze = lizard.FileAnalyzer(lizard.get_extensions(["cognitive", "modified"]))
    found = 0
    for file in sources(paths):
        name = file.relative_to(ROOT) if file.is_relative_to(ROOT) else file
        for line, problem in problems(analyze, file):
            print(f"{name}:{line}: {problem}. Convention: docs/code-style.md")
            found += 1
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
