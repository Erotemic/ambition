"""Read an authored RON file without a compiled dependency."""
from __future__ import annotations

import json
import re

# RON subset used by the authored move files: structs, tuples, arrays, maps,
# strings, numbers, named enum variants, Some/None, and nested comments. Fail
# explicitly on unsupported syntax instead of guessing at strike windows.
TOKEN = re.compile(r'\s+|//[^\n]*|/\*|"(?:\\.|[^"\\])*"|[-+]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][-+]?\d+)?|r#[A-Za-z_][A-Za-z_0-9]*|[A-Za-z_][A-Za-z_0-9]*|[()\[\]{},:]')


def lex(text):
    pos = 0
    out = []
    while pos < len(text):
        m = TOKEN.match(text, pos)
        if not m:
            raise ValueError(f'Unsupported RON syntax at {pos}: {text[pos:pos+50]!r}')
        s = m.group(); pos = m.end()
        if s == '/*':
            depth = 1
            while depth:
                n = re.search(r'/\*|\*/', text[pos:])
                if not n:
                    raise ValueError('Unterminated RON block comment')
                depth += 1 if n.group() == '/*' else -1
                pos += n.end()
        elif not s.isspace() and not s.startswith('//'):
            out.append(s)
    return out


class Ron:
    def __init__(self, text):
        self.tokens = lex(text); self.i = 0

    def peek(self, ahead=0):
        i = self.i + ahead
        return self.tokens[i] if i < len(self.tokens) else None

    def take(self, expected=None):
        s = self.peek()
        if s is None or (expected is not None and s != expected):
            raise ValueError(f'Expected {expected!r}, got {s!r} at token {self.i}')
        self.i += 1
        return s

    def group(self, close, fields=False):
        out = {} if fields else []
        while self.peek() != close:
            if fields:
                k = self.take(); self.take(':')
                if k.startswith('"'):
                    k = json.loads(k)
                if k in out:
                    raise ValueError(f'Duplicate RON field: {k}')
                out[k] = self.value()
            else:
                out.append(self.value())
            if self.peek() != close:
                self.take(',')
        self.take(close)
        return out

    def value(self):
        s = self.take()
        if s == '(':
            return self.group(')', self.peek(1) == ':')
        if s == '[':
            return self.group(']')
        if s == '{':
            return self.group('}', True)
        if s.startswith('"'):
            return json.loads(s)
        if s[0] in '-+.0123456789':
            return float(s) if any(c in s for c in '.eE') else int(s)
        if s.startswith('r#'):
            return s[2:]
        if s in ('true', 'false', 'None'):
            return {'true': True, 'false': False, 'None': None}[s]
        if self.peek() == '(':
            self.take('(')
            value = self.group(')', self.peek(1) == ':')
            if s == 'Some':
                if not isinstance(value, list) or len(value) != 1:
                    raise ValueError('Malformed Some(...)')
                return value[0]
            return {'variant': s, 'value': value}
        return s

    def parse(self):
        value = self.value()
        if self.peek() is not None:
            raise ValueError(f'Trailing RON tokens at {self.i}')
        return value
