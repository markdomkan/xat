"""Each limit of complexity.py fails with an example that breaks it, in every language."""

import tempfile
import unittest
from pathlib import Path

import lizard

import complexity

SIGNATURES = {
    ".rs": ("fn long({}) {{", "a{0}: u8"),
    ".swift": ("func long({}) {{", "a{0}: Int"),
    ".cs": ("class Long {{ void Run({}) {{", "int a{0}"),
    ".ts": ("function long({}) {{", "a{0}: number"),
}
ENDS = {".rs": "}", ".swift": "}", ".cs": "}}", ".ts": "}"}


class Example:
    """A file with only one function."""

    def __init__(self, suffix, body, parameters=1):
        self.suffix = suffix
        signature, parameter = SIGNATURES[suffix]
        names = ", ".join(parameter.format(i) for i in range(parameters))
        self.text = "\n".join([signature.format(names), *body, ENDS[suffix]])

    def read_text(self, encoding):
        return self.text

    def __str__(self):
        return f"Long{self.suffix}"


def condition(suffix, inside):
    test = "if (a0 > 1)" if suffix in (".cs", ".ts") else "if a0 > 1"
    return [f"{test} {{", *inside, "}"]


def nested(suffix, depth):
    body = ["run();" if suffix != ".swift" else "run()"]
    for _ in range(depth):
        body = condition(suffix, body)
    return body


class ComplexityTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        complexity.count_the_same_in_every_language()
        cls.analyze = lizard.FileAnalyzer(lizard.get_extensions(["cognitive", "modified"]))

    def check(self, body_of, expected, parameters=1):
        for suffix in complexity.LANGUAGES:
            with self.subTest(suffix):
                example = Example(suffix, body_of(suffix), parameters)
                found = [problem for _, problem in complexity.problems(self.analyze, example)]
                self.assertEqual(len(found), 1 if expected else 0, found)
                if expected:
                    self.assertIn(expected, found[0])

    def test_many_branches(self):
        self.check(lambda suffix: condition(suffix, []) * 10, "11 cyclomatic complexity")
        self.check(lambda suffix: condition(suffix, []) * 9, None)

    def test_deep_branches(self):
        self.check(lambda suffix: nested(suffix, 6), "21 cognitive complexity")
        self.check(lambda suffix: nested(suffix, 5), None)

    def test_long_function(self):
        self.check(lambda _: ["run();"] * 60, "62 lines")
        self.check(lambda _: ["run();"] * 58, None)

    def test_many_parameters(self):
        self.check(lambda _: [], "6 parameters", parameters=6)
        self.check(lambda _: [], None, parameters=5)

    def test_long_file(self):
        self.check(lambda _: ["}", *["// Text."] * 400], "the file: 403 lines")

    def test_unit_tests_are_counted_apart(self):
        def body(tests):
            return ["}", *["// Text."] * 300, "#[cfg(test)]", "mod tests {", *["// Text."] * tests]

        self.check(lambda _: body(300), None)
        self.check(lambda _: body(400), "its unit tests: 401 lines")

    def test_a_match_is_one_decision(self):
        arms = {
            ".rs": ("match a0 {", "{} => {{}}"),
            ".swift": ("switch a0 {", "case {}: break"),
            ".cs": ("switch (a0) {", "case {}: break;"),
            ".ts": ("switch (a0) {", "case {}: break;"),
        }

        def body(suffix):
            start, arm = arms[suffix]
            return [start, *[arm.format(i) for i in range(20)], "}"]

        self.check(body, None)

    def test_what_a_build_writes_is_skipped(self):
        with tempfile.TemporaryDirectory() as folder:
            written = [Path(folder, name, "Code.swift") for name in ("Xat", "XatCore", "Generated")]
            for file in written:
                file.parent.mkdir()
                file.touch()
            self.assertEqual(list(complexity.sources([Path(folder)])), written[:1])


if __name__ == "__main__":
    unittest.main()
