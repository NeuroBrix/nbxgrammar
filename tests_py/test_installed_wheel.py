"""The installed wheel's smoke test (CI runs it on every platform's wheel): the library loads from the package, a JSON
schema and a description compile, and a byte vocabulary walks a valid output to its end; a construct the engine
cannot enforce is refused by name."""
import json

import numpy as np
import pytest

import nbxgrammar as G

EOS = 256


def _vocab():
    return G.Vocab([bytes([b]) for b in range(256)] + [None], [EOS])


def _walk(grammar, text):
    v, m = _vocab(), G.Matcher(grammar)
    for b in text.encode():
        w = m.mask(v).view(np.uint32)
        assert (w[b >> 5] >> (b & 31)) & 1, (text, b)
        m.advance(v, b)
    return bool((m.mask(v).view(np.uint32)[EOS >> 5] >> (EOS & 31)) & 1)


def test_a_schema_walks_to_its_end():
    g = G.Grammar.json_schema(json.dumps({"type": "object", "properties": {"city": {"type": "string"},
                                          "n": {"type": "integer"}}, "required": ["city", "n"]}))
    assert _walk(g, '{"city": "Paris", "n": 3}')


def test_a_description_with_a_literal_and_a_schema():
    g = G.Grammar.description(json.dumps({"seq": [{"lit": "<a>"}, {"schema": {"enum": ["x", "y"]}}]}))
    assert _walk(g, '<a>"y"')


def test_an_unenforceable_construct_is_refused_by_name():
    with pytest.raises(ValueError, match="pattern"):
        G.Grammar.json_schema(json.dumps({"type": "string", "pattern": "a+"}))


def test_the_library_carries_no_path_of_the_machine_that_built_it():
    """The wheel is published: its library names no build path (macOS wrote the absolute build path as the install name
    by default, which also made two builds of one tree differ): setup.py remaps the crate's root and sets @rpath."""
    from pathlib import Path
    lib = next(p for p in Path(G.__file__).parent.iterdir() if p.suffix in (".dylib", ".so", ".dll"))
    data = lib.read_bytes()
    forbidden_paths = (b"/" + b"Users/", b"/" + b"home/", b"C:\\" + b"Users\\")
    assert all(needle not in data for needle in forbidden_paths)


def _steps(grammar, steps):
    """Each step (a byte as a 1-char str, a token id as an int) allowed by the mask and advanced, then the end: True when
    the end of sequence is allowed. The two markers are tokens without bytes after the end of sequence (257, 258)."""
    v, m = G.Vocab([bytes([b]) for b in range(256)] + [None, None, None], [EOS]), G.Matcher(grammar)
    allowed = lambda t: bool((m.mask(v).view(np.uint32)[t >> 5] >> (t & 31)) & 1)
    for s in steps:
        for t in ([ord(c) for c in s] if isinstance(s, str) else [s]):
            if not allowed(t):
                return False
            m.advance(v, t)
    return allowed(EOS)


def test_a_node_that_may_be_empty_ends_without_a_byte():
    """An optional part ends unstarted: the output may end before it, and a marker that follows it is allowed (an
    envelope's calls each followed by an optional newline, 0.1.3)."""
    assert _steps(G.Grammar.description(json.dumps({"repeat": {"lit": "b"}, "min": 0, "max": 1})), [])
    assert _steps(G.Grammar.description(json.dumps({"seq": [{"lit": "a"}, {"repeat": {"lit": "b"}, "min": 0, "max": 1}]})), ["a"])
    env = G.Grammar.description(json.dumps({"repeat": {"seq": [{"token": 257}, {"lit": "{}"}, {"token": 258},
                                            {"repeat": {"lit": "\n"}, "min": 0, "max": 1}]}, "min": 1}))
    call = [257, "{}", 258]
    assert _steps(env, call) and _steps(env, call + ["\n"]) and _steps(env, call + call) and _steps(env, call + ["\n"] + call)
    assert not _steps(env, call + ["\n", "\n"]) and not _steps(env, [257, "{}"])
