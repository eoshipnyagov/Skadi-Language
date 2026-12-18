import json
from pathlib import Path
import re
import unittest

from pygments.token import Keyword, Name, Operator, String
from skadi_docs_lexer import SkadiLexer


ROOT = Path(__file__).resolve().parent.parent
GRAMMAR = json.loads(
    (ROOT / "tools/vscode-skadi-syntax/syntaxes/skadi.tmLanguage.json").read_text(
        encoding="utf-8"
    )
)


def grammar_pattern(name: str) -> str:
    return GRAMMAR["repository"][name]["patterns"][0]["match"]


def docs_tokens(source: str) -> list[tuple[object, str]]:
    return [(token, value) for _, token, value in SkadiLexer().get_tokens_unprocessed(source)]


class SyntaxHighlightingTests(unittest.TestCase):
    def test_named_error_handler_types_do_not_reserve_the_binding_name(self) -> None:
        for name in ("ErrorInfo", "ErrorReason"):
            self.assertIsNotNone(re.fullmatch(grammar_pattern("types"), name))
            self.assertIn((Name.Builtin, name), docs_tokens(name))
        self.assertIn((Name, "failure"), docs_tokens("on error failure { output(failure) }"))

    def test_memory_reset_is_distinct_from_ordinary_clear(self) -> None:
        special = grammar_pattern("member-call")
        self.assertIsNotNone(re.search(special, "scratch.reset()"))
        self.assertIsNone(re.search(special, "counter.clear()"))
        ordinary = GRAMMAR["repository"]["member-call"]["patterns"][1]["match"]
        self.assertIsNotNone(re.search(ordinary, "counter.clear()"))
        self.assertIsNotNone(re.search(ordinary, "canvas.clear(color)"))

    def test_removed_drop_policy_is_not_a_keyword(self) -> None:
        self.assertIn((Name, "drop"), docs_tokens("new Int drop = 1\n"))
        self.assertIsNone(re.fullmatch(grammar_pattern("modifiers"), "drop"))
        for group in GRAMMAR["repository"].values():
            for pattern in group.get("patterns", []):
                if "match" in pattern and "keyword" in pattern.get("name", ""):
                    self.assertIsNone(re.fullmatch(pattern["match"], "drop"))

    def test_unicode_scalar_surface_is_highlighted(self) -> None:
        self.assertIsNotNone(re.fullmatch(grammar_pattern("types"), "Symbol"))
        self.assertIsNotNone(re.search(grammar_pattern("builtins"), "byte_len(text)"))
        tokens = docs_tokens('new Symbol item = text[0]\noutput(byte_len(text))\n')
        self.assertIn((Name.Builtin, "Symbol"), tokens)
        self.assertIn((Name.Builtin, "byte_len"), tokens)
        self.assertIsNotNone(re.search(grammar_pattern("builtins"), 'split(text, ",")'))
        self.assertIn((Name.Builtin, "split"), docs_tokens('split(text, ",")'))
        for name in ("replace", "text_bytes", "text_from_utf8", "join", "symbol_text", "symbol_code", "symbol_from_text", "symbol_from_code", "rotate", "angle_delta", "lerp_angle", "as_degrees", "duration_from_seconds", "to_text", "range"):
            with self.subTest(builtin=name):
                self.assertIsNotNone(re.search(grammar_pattern("builtins"), f"{name}(value)"))
                self.assertIn((Name.Builtin, name), docs_tokens(f"{name}(value)"))

    def test_vscode_covers_current_lexical_forms(self) -> None:
        char = grammar_pattern("char-literals")
        self.assertIsNotNone(re.fullmatch(char, "'a'"))
        self.assertIsNotNone(re.fullmatch(char, r"'\n'"))
        self.assertIsNone(re.fullmatch(char, "'ab'"))
        self.assertIsNotNone(re.search(grammar_pattern("imports"), 'import "./math.skd"'))

        operators = grammar_pattern("operators")
        for symbol in ("&&", "||", "!", "&", "|", "xor", "div", "mod"):
            with self.subTest(symbol=symbol):
                self.assertIsNotNone(re.fullmatch(operators, symbol))
        self.assertIsNone(re.fullmatch(operators, "%"))

        self.assertIsNone(re.fullmatch(grammar_pattern("constants"), "null"))

    def test_docs_lexer_covers_same_forms_without_phantom_builtins(self) -> None:
        tokens = docs_tokens("import \"./math.skd\"\nChar c = '\\n'\n")
        self.assertIn((Keyword, "import"), tokens)
        self.assertIn((String.Char, r"'\n'"), tokens)

        tokens = docs_tokens("a += b + c && !d || e xor f\n")
        for symbol in ("+=", "&&", "!", "||", "xor"):
            with self.subTest(symbol=symbol):
                self.assertIn((Operator, symbol), tokens)

        tokens = docs_tokens("print() null fs.read()\n")
        self.assertIn((Name, "print"), tokens)
        self.assertIn((Name, "null"), tokens)
        self.assertNotIn((Name.Builtin.Pseudo, "fs.read"), tokens)


if __name__ == "__main__":
    unittest.main()
