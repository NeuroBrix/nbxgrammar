//! A node that may match the empty output (a repetition with min 0, a sequence whose parts all are such) ends without
//! a byte or a token step, in every question the matcher answers: the output may end there (`accepting`, the end of
//! sequence in the mask), a token step of its parent is allowed there (`token_steps`), and a byte or a token step
//! after it opens what follows it (`starts`, the token steps that open a node). Each test names the mutant of
//! src/matcher.rs it kills (run by hand when this file was written: each mutant turns its tests red).
//! Every step goes through the vocabulary (`mask` then `advance`), the path the engine and the C ABI take.
use nbxgrammar::json::parse;
use nbxgrammar::matcher::Matcher;
use nbxgrammar::schema::{compile_description, Schema};
use nbxgrammar::vocab::Vocab;

/// The envelope's markers, as token steps without bytes, and the end of sequence.
const OPEN: u32 = 1000;
const CLOSE: u32 = 1001;
const EOS: u32 = 1003;

#[derive(Clone, Copy)]
enum S { B(&'static [u8]), T(u32) }
use S::{B, T};

/// 256 byte tokens, then tokens without bytes up to the markers, then the end of sequence.
fn vocab() -> Vocab {
    let mut toks: Vec<Option<Vec<u8>>> = (0u16..256).map(|b| Some(vec![b as u8])).collect();
    toks.resize(EOS as usize, None);
    toks.push(None);
    Vocab::new(toks, vec![EOS])
}

fn grammar(d: &str) -> Schema {
    compile_description(&parse(d).unwrap()).unwrap()
}

/// The steps then the end of sequence, each one allowed by the mask AND taken by `advance` (the two must agree).
fn takes(v: &Vocab, g: &Schema, steps: &[S]) -> bool {
    let mut m = Matcher::new(g);
    let ids = steps.iter().flat_map(|s| match s { B(b) => b.iter().map(|&x| x as u32).collect(), T(t) => vec![*t] });
    for t in ids.chain([EOS]) {
        let mut mask = vec![0u32; v.words()];
        v.mask(&m, &mut mask);
        let allowed = mask[(t >> 5) as usize] >> (t & 31) & 1 == 1;
        let taken = v.advance(&mut m, t).is_ok();
        assert_eq!(allowed, taken, "the mask and advance disagree on token {t}");
        if !taken { return false; }
    }
    true
}

/// Kills: `settle` not popping an unstarted Value frame whose node may be empty (an optional root ends empty).
#[test]
fn an_optional_root_may_end_empty() {
    let (v, g) = (vocab(), grammar(r#"{"repeat": {"lit": "b"}, "min": 0, "max": 1}"#));
    assert!(takes(&v, &g, &[]));
    assert!(takes(&v, &g, &[B(b"b")]));
    assert!(!takes(&v, &g, &[B(b"bb")]) && !takes(&v, &g, &[B(b"c")]));
}

/// Kills: `settle` popping a sequence frame only past its last part (not when its remaining parts all may be empty).
#[test]
fn a_sequence_ends_before_an_optional_last_part() {
    let (v, g) = (vocab(), grammar(r#"{"seq": [{"lit": "a"}, {"repeat": {"lit": "b"}, "min": 0, "max": 1}]}"#));
    assert!(takes(&v, &g, &[B(b"a")]));
    assert!(takes(&v, &g, &[B(b"ab")]));
    assert!(!takes(&v, &g, &[]) && !takes(&v, &g, &[B(b"abb")]) && !takes(&v, &g, &[B(b"b")]));
}

/// Kills: a sequence never counted as possibly empty (a last part that is a sequence of optional parts).
#[test]
fn a_sequence_of_optional_parts_may_be_empty() {
    let v = vocab();
    let g = grammar(r#"{"seq": [{"lit": "a"}, {"seq": [{"repeat": {"lit": "b"}, "min": 0, "max": 1},
        {"repeat": {"lit": "c"}, "min": 0, "max": 1}]}]}"#);
    assert!(takes(&v, &g, &[B(b"a")]) && takes(&v, &g, &[B(b"ab")]) && takes(&v, &g, &[B(b"ac")]) && takes(&v, &g, &[B(b"abc")]));
    assert!(!takes(&v, &g, &[B(b"acb")]) && !takes(&v, &g, &[]));
}

/// The engine's tool-call envelope: calls between two markers, each followed by an optional newline.
/// Kills: `settle` stopping at the item's sequence frame (call + end refused); `token_steps` returning at that frame
/// without going on to the repetition (the next call's opening marker refused right after a call).
#[test]
fn an_envelope_whose_calls_end_with_an_optional_newline() {
    let env = |max: &str| grammar(&format!(r#"{{"repeat": {{"seq": [{{"token": {OPEN}}}, {{"lit": "{{\"x\":1}}"}}, {{"token": {CLOSE}}},
        {{"repeat": {{"lit": "\n"}}, "min": 0, "max": 1}}]}}, "min": 1{max}}}"#));
    let call = [T(OPEN), B(b"{\"x\":1}"), T(CLOSE)];
    let calls = |n: &[&[S]]| -> Vec<S> { n.concat() };
    let nl: &[S] = &[B(b"\n")];
    let v = vocab();
    let many = env("");
    assert!(takes(&v, &many, &calls(&[&call])));
    assert!(takes(&v, &many, &calls(&[&call, nl])));
    assert!(takes(&v, &many, &calls(&[&call, nl, &call])));
    assert!(takes(&v, &many, &calls(&[&call, nl, &call, nl])));
    assert!(takes(&v, &many, &calls(&[&call, &call])));
    assert!(!takes(&v, &many, &[]) && !takes(&v, &many, &calls(&[&call, nl, nl])));
    assert!(!takes(&v, &many, &[T(OPEN), B(b"{\"x\":1}")]) && !takes(&v, &many, &[T(OPEN)]));
    let one = env(r#", "max": 1"#);
    assert!(takes(&v, &one, &calls(&[&call])));
    assert!(takes(&v, &one, &calls(&[&call, nl])));
    assert!(!takes(&v, &one, &calls(&[&call, &call])) && !takes(&v, &one, &calls(&[&call, nl, &call])));
}

/// Kills: `token_steps` returning at an unstarted Value frame whose node may be empty instead of going on to its
/// parent (a choice's continuation that may be empty, then the sequence's token step).
#[test]
fn a_token_step_after_an_empty_choice_continuation() {
    let v = vocab();
    let g = grammar(&format!(r#"{{"seq": [{{"choice": [{{"lit": "a", "then": {{"repeat": {{"lit": "c"}}, "min": 0}}}}]}},
        {{"token": {OPEN}}}]}}"#));
    assert!(takes(&v, &g, &[B(b"a"), T(OPEN)]));
    assert!(takes(&v, &g, &[B(b"acc"), T(OPEN)]));
    assert!(!takes(&v, &g, &[B(b"a")]));
}

/// Kills: the token steps that open a repetition counted only when its min is above 0 (an optional root of token
/// steps), and only from a sequence's first part (a token step after an optional first part, in `token_steps` and
/// in `feed_token` opening a repetition's item).
#[test]
fn the_token_steps_that_open_a_node_look_past_its_empty_parts() {
    let v = vocab();
    let root = grammar(&format!(r#"{{"repeat": {{"token": {OPEN}}}, "min": 0, "max": 2}}"#));
    assert!(takes(&v, &root, &[]) && takes(&v, &root, &[T(OPEN)]) && takes(&v, &root, &[T(OPEN), T(OPEN)]));
    assert!(!takes(&v, &root, &[T(OPEN), T(OPEN), T(OPEN)]));
    let items = grammar(&format!(r#"{{"repeat": {{"seq": [{{"repeat": {{"token": {OPEN}}}, "min": 0, "max": 1}}, {{"token": {CLOSE}}}]}}, "min": 1}}"#));
    assert!(takes(&v, &items, &[T(CLOSE)]) && takes(&v, &items, &[T(OPEN), T(CLOSE)]));
    assert!(takes(&v, &items, &[T(CLOSE), T(OPEN), T(CLOSE)]) && takes(&v, &items, &[T(CLOSE), T(CLOSE)]));
    assert!(!takes(&v, &items, &[T(OPEN)]) && !takes(&v, &items, &[T(OPEN), T(OPEN), T(CLOSE)]));
}

/// Kills: `starts` refusing a repetition with min 0 (an item opening with its optional newline), and looking only at a
/// sequence's first part (an item whose optional first part is skipped).
#[test]
fn the_bytes_that_open_a_node_look_past_its_empty_parts() {
    let v = vocab();
    let g = grammar(r#"{"repeat": {"seq": [{"repeat": {"lit": "\n"}, "min": 0, "max": 1}, {"lit": "y"}]}, "min": 1}"#);
    assert!(takes(&v, &g, &[B(b"y")]) && takes(&v, &g, &[B(b"\ny")]));
    assert!(takes(&v, &g, &[B(b"yy")]) && takes(&v, &g, &[B(b"y\ny")]));
    assert!(!takes(&v, &g, &[B(b"\n")]) && !takes(&v, &g, &[B(b"\n\ny")]) && !takes(&v, &g, &[]));
}
