"""Find RON field boundaries without reformatting the document."""

from __future__ import annotations

import bisect
import json
import re

_TOKEN = re.compile(
    r'\s+|//[^\n]*|/\*|r(?P<hashes>#{0,255})".*?"(?P=hashes)|"(?:\\.|[^"\\])*"'
    r"|'(?:\\.|[^'\\])*'|[A-Za-z_][A-Za-z0-9_]*|[^\s]",
    re.S,
)
_COMMENT = re.compile(r"/\*|\*/")
_CLOSE = {"(": ")", "{": "}", "[": "]"}
_QUOTE_ESCAPE = re.compile(r"(?<!\\)((?:\\\\)*)\\'")


class Document:
    def __init__(self, text):
        self.text = text
        self.tokens = []
        self.ends = {}
        openings = []
        position = 0
        while position < len(text):
            match = _TOKEN.match(text, position)
            token = match[0]
            position = match.end()
            if token == "/*":
                depth = 1
                for comment in _COMMENT.finditer(text, position):
                    depth += 1 if comment[0] == "/*" else -1
                    if depth == 0:
                        position = comment.end()
                        break
                if depth:
                    raise ValueError("A RON comment is incomplete.")
                continue
            if token.isspace() or token.startswith("//"):
                continue
            index = len(self.tokens)
            self.tokens.append(match)
            if token in _CLOSE:
                openings.append(index)
            elif token in _CLOSE.values():
                if not openings or _CLOSE[self[openings[-1]]] != token:
                    raise ValueError("The RON delimiters do not match.")
                self.ends[openings.pop()] = index
        if openings:
            raise ValueError("A RON value is incomplete.")

    def __getitem__(self, at):
        return self.tokens[at][0]

    def root(self):
        for index in self.children(0, len(self.tokens)):
            if self[index] == "(":
                return index
        raise ValueError("The RON document has no root record.")

    def children(self, start, end):
        while start < end:
            yield start
            start = self.ends.get(start, start) + 1

    def entries(self, opening):
        """Return the keys and the first and last tokens of their values."""
        end = self.ends.get(opening)
        if end is None:
            raise ValueError("Expected a RON record or map.")
        entries = {}
        start = opening + 1
        for at in [*self.children(start, end), end]:
            if at != end and self[at] != ",":
                continue
            if start < at:
                if at - start < 3 or self[start + 1] != ":":
                    raise ValueError("Expected a named RON field.")
                name = self[start] if self[start].isidentifier() else self.string(start)
                if name in entries:
                    raise ValueError(f"The RON field {name!r} occurs more than once.")
                entries[name] = (start + 2, at - 1)
            start = at + 1
        return entries

    def string(self, at):
        match = self.tokens[at]
        hashes = match.group("hashes")
        if hashes is not None:
            return match[0][len(hashes) + 2:-(len(hashes) + 1)]
        if match[0].startswith('"'):
            # RON also escapes a single quote, which JSON does not.
            return json.loads(_QUOTE_ESCAPE.sub(r"\1'", match[0]))
        raise ValueError("Expected a RON string.")

    def line(self, at):
        """The 1-based source line of token `at`."""
        if not hasattr(self, "_newlines"):
            self._newlines = [match.start() for match in re.finditer("\n", self.text)]
        return bisect.bisect_left(self._newlines, self.tokens[at].start()) + 1

    def document_value(self):
        """The value of the whole document, whatever its root."""
        if not self.tokens:
            raise ValueError("The RON document is empty.")
        return self.value(0)

    def value(self, start):
        """The plain value of the RON value starting at token `start`. Records and maps become dicts, lists and
        tuples lists, `Some(x)` its `x`, a unit variant its name, and a variant
        with data `{name: data}`. It reads; it does not check a schema."""
        token = self[start]
        if token in _CLOSE:
            close = self.ends[start]
            groups, current = [], []
            for at in self.children(start + 1, close):
                if self[at] == ",":
                    groups.append(current)
                    current = []
                else:
                    current.append(at)
            groups = [group for group in [*groups, current] if group]
            if token == "{" or (token == "(" and groups and len(groups[0]) > 1 and self[groups[0][1]] == ":"):
                return {name: self.value(span[0]) for name, span in self.entries(start).items()}
            return [self.value(group[0]) for group in groups]
        if token[0] == '"' or (token[0] == "r" and token[1:2] in ('"', "#")):
            return self.string(start)
        if token[0].isdigit() or token in ("-", "+"):
            number = self.text[self.tokens[start].start():self.tokens[self._number_end(start)].end()]
            if number.lower().startswith(("0x", "-0x", "0b", "0o")):
                return int(number, 0)
            return float(number) if any(c in number for c in ".eE") else int(number)
        if token[0].isalpha() or token[0] == "_":
            follows = start + 1 < len(self.tokens) and self[start + 1] == "("
            if token in ("true", "false"):
                return token == "true"
            if token == "None":
                return None
            if token == "Some" and follows:
                return self.value(start + 2)
            if follows:
                return {token: self.value(start + 1)}
            return token
        raise ValueError(f"Unexpected RON token {token!r}.")

    def _number_end(self, start):
        at = start
        while at + 1 < len(self.tokens) and self[at + 1] not in (",", ")", "]", "}", ":") and self.tokens[at + 1].start() == self.tokens[at].end():
            at += 1
        return at
