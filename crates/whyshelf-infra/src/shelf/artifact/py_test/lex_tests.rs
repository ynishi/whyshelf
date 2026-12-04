//! Tests of the lexer of the space `py-test`.

use super::*;

/// The kinds and the texts of the tokens of `src`.
fn tokens(src: &str) -> Vec<(Tk, String)> {
    let lexed = lex(src).unwrap();
    (0..lexed.len())
        .map(|i| (lexed.kind(i).unwrap(), lexed.text(i).to_owned()))
        .collect()
}

/// The texts of the tokens of `src` that are not structure.
fn words(src: &str) -> Vec<String> {
    tokens(src)
        .into_iter()
        .filter(|(k, _)| !matches!(k, Tk::Newline | Tk::Indent | Tk::Dedent))
        .map(|(_, t)| t)
        .collect()
}

fn kinds(src: &str) -> Vec<Tk> {
    tokens(src).into_iter().map(|(k, _)| k).collect()
}

fn fault(src: &str) -> LexFault {
    lex(src).unwrap_err()
}

#[test]
fn the_lexer_reads_each_kind_of_token() {
    assert_eq!(
        tokens("x = 1.5e-3 + f(a)  # a comment\n"),
        vec![
            (Tk::Name, "x".to_owned()),
            (Tk::Op, "=".to_owned()),
            (Tk::Number, "1.5e-3".to_owned()),
            (Tk::Op, "+".to_owned()),
            (Tk::Name, "f".to_owned()),
            (Tk::Op, "(".to_owned()),
            (Tk::Name, "a".to_owned()),
            (Tk::Op, ")".to_owned()),
            (Tk::Newline, String::new()),
        ]
    );
    assert_eq!(
        words("a **= b // c -> d := e ... f"),
        ["a", "**=", "b", "//", "c", "->", "d", ":=", "e", "...", "f"]
    );
    assert_eq!(words("x = 0xE+1"), ["x", "=", "0xE", "+", "1"]);
}

#[test]
fn blocks_are_indents_and_dedents_and_blank_and_comment_lines_have_none() {
    let src = "if a:\n    b\n\n    # note\n    if c:\n        d\ne\n";
    assert_eq!(
        kinds(src),
        vec![
            Tk::Name,
            Tk::Name,
            Tk::Op,
            Tk::Newline,
            Tk::Indent,
            Tk::Name,
            Tk::Newline,
            Tk::Name,
            Tk::Name,
            Tk::Op,
            Tk::Newline,
            Tk::Indent,
            Tk::Name,
            Tk::Newline,
            Tk::Dedent,
            Tk::Dedent,
            Tk::Name,
            Tk::Newline,
        ]
    );
    // The last line has no end, and the blocks still close.
    assert_eq!(kinds("if a:\n    b"), kinds("if a:\n    b\n"));
}

#[test]
fn a_tab_goes_to_the_next_multiple_of_eight_and_a_mix_that_disagrees_is_a_fault() {
    assert_eq!(
        kinds("if a:\n\tb\n\tc\n"),
        kinds("if a:\n        b\n        c\n")
    );
    // A tab and eight spaces are one column to the eye and two to the lexer: a file
    // that mixes them to one block is a fault, as CPython's `TabError`.
    assert!(matches!(
        fault("if a:\n\tb\n        c\n").kind,
        FaultKind::Indentation(_)
    ));
    assert!(matches!(
        fault("if a:\n        b\n\tc\n").kind,
        FaultKind::Indentation(_)
    ));
    assert!(matches!(
        fault("if a:\n        b\n    c\n").kind,
        FaultKind::Indentation(_)
    ));
}

#[test]
fn line_ends_continuations_and_brackets_join_lines() {
    for end in ["\n", "\r\n", "\r"] {
        let src = format!("x = (1,{end}     2){end}y = 1 + \\{end}    2{end}");
        assert_eq!(
            words(&src),
            ["x", "=", "(", "1", ",", "2", ")", "y", "=", "1", "+", "2"],
            "{end:?}"
        );
        assert_eq!(
            tokens(&src)
                .iter()
                .filter(|(k, _)| *k == Tk::Newline)
                .count(),
            2
        );
    }
    assert!(matches!(fault("x = 1 \\ \n").kind, FaultKind::Backslash));
}

#[test]
fn a_byte_order_mark_is_skipped() {
    assert_eq!(words("\u{feff}x = 1\n"), ["x", "=", "1"]);
    // It takes no column, in a place or a fault.
    let lexed = lex("\u{feff}x = 1\n").unwrap();
    assert_eq!(lexed.place(0), (1, 1));
    let at = fault("\u{feff}x = $\n");
    assert_eq!((at.line, at.column), (1, 5));
}

#[test]
fn strings_have_prefixes_and_are_single_or_triple_quoted() {
    let src = "a = 'x' \"y\" r'\\n' b'z' rb\"w\" u'v' '''l1\nl2''' \"\"\"q\"\"\" '' \"\"\n";
    let toks = tokens(src);
    let strings: Vec<(Tk, &str)> = toks
        .iter()
        .filter(|(k, _)| matches!(k, Tk::Str | Tk::Bytes))
        .map(|(k, t)| (*k, t.as_str()))
        .collect();
    assert_eq!(
        strings,
        vec![
            (Tk::Str, "'x'"),
            (Tk::Str, "\"y\""),
            (Tk::Str, "r'\\n'"),
            (Tk::Bytes, "b'z'"),
            (Tk::Bytes, "rb\"w\""),
            (Tk::Str, "u'v'"),
            (Tk::Str, "'''l1\nl2'''"),
            (Tk::Str, "\"\"\"q\"\"\""),
            (Tk::Str, "''"),
            (Tk::Str, "\"\""),
        ]
    );
    // An escaped quote and an escaped line end stay in the string.
    assert_eq!(
        words("x = 'it\\'s' 'a\\\nb'\n"),
        ["x", "=", "'it\\'s'", "'a\\\nb'"]
    );
    // A backslash escapes the quote even in a raw string.
    assert!(matches!(
        fault("x = r'\\'\n").kind,
        FaultKind::UnterminatedString
    ));
    assert!(matches!(
        fault("x = 'open\n").kind,
        FaultKind::UnterminatedString
    ));
    assert!(matches!(
        fault("x = '''open\n").kind,
        FaultKind::UnterminatedString
    ));
}

#[test]
fn an_f_string_is_one_token_whatever_it_holds() {
    for src in [
        "f'a{x}b'",
        "f\"{x!r}\"",
        "f\"{x:>{width}.{prec}f}\"",
        "f\"{{literal}} {x}\"",
        "f\"{a['k']}\"",
        // PEP 701: the same quote inside a field, nested f-strings, a comment and
        // line ends in a field.
        "f\"{a[\"k\"]}\"",
        "f\"{f\"{f'{x}'}\"}\"",
        "f\"{x # comment\n}\"",
        "f'''{\nx\n}\nmore'''",
        "f\"{x=}\"",
        "f\"{x!r:^20}\"",
        "f\"{ {'a': 1}['a'] }\"",
        "f\"{lambda_ if y else 'z'}\"",
        "rf\"\\{x}\\d\"",
        "f\"\\N{DASH} {x}\"",
        "t\"hello {name}\"",
        "f\"{x:{'>'}{10}}\"",
        "f\"{(lambda: 1)()}\"",
        "f\"{ x != y }\"",
        "f\"{x:%Y-%m-%d}\"",
    ] {
        let src = format!("v = {src}\nw = 1\n");
        let toks = tokens(&src);
        let templates: Vec<&str> = toks
            .iter()
            .filter(|(k, _)| *k == Tk::Template)
            .map(|(_, t)| t.as_str())
            .collect();
        assert_eq!(templates.len(), 1, "{src}: {toks:?}");
        assert_eq!(
            src.strip_prefix("v = ")
                .and_then(|s| s.strip_suffix("\nw = 1\n")),
            Some(templates[0]),
            "{src}"
        );
        // What follows the string is read as code again.
        assert_eq!(
            words(&src).last().map(String::as_str),
            Some("1"),
            "{src}: {toks:?}"
        );
        assert_eq!(
            words(&src)[3..].first().map(String::as_str),
            Some("w"),
            "{src}"
        );
    }
}

#[test]
fn a_template_that_is_wrong_is_a_fault() {
    for src in [
        "f'{x'",
        "f'x}'",
        "f'{x'\n",
        "f\"{\"",
        "f'abc\n'",
        "f\"{x:\"}\"",
        "f\"\\N{DASH\"",
    ] {
        assert!(lex(&format!("{src}\n")).is_err(), "{src:?}");
    }
}

#[test]
fn a_bracket_that_closes_nothing_or_another_kind_is_a_fault() {
    assert!(matches!(fault("x = (1\n").kind, FaultKind::Unclosed('(')));
    assert!(matches!(fault("x = 1)\n").kind, FaultKind::Unmatched(')')));
    assert!(matches!(fault("x = (1]\n").kind, FaultKind::Unmatched(']')));
    assert!(matches!(fault("x = [1}\n").kind, FaultKind::Unmatched('}')));
    assert!(matches!(fault("x = $\n").kind, FaultKind::Unexpected('$')));
    assert!(matches!(
        fault("x = a ? b\n").kind,
        FaultKind::Unexpected('?')
    ));
}

#[test]
fn a_fault_says_where_in_lines_and_characters() {
    let at = fault("é = 1\ny = 'é' $\n");
    assert_eq!((at.line, at.column), (2, 9));
    let at = fault("x = 1\n  y = $\n");
    assert_eq!(at.kind, FaultKind::Unexpected('$'));
    assert_eq!((at.line, at.column), (2, 7));
}

#[test]
fn brackets_indents_and_fields_nest_to_the_depth_and_no_deeper() {
    let deep = |n: usize| format!("x = {}{}\n", "(".repeat(n), ")".repeat(n));
    assert!(lex(&deep(MAX_DEPTH)).is_ok());
    assert_eq!(fault(&deep(MAX_DEPTH + 1)).kind, FaultKind::TooDeep);
    let blocks = |n: usize| {
        (0..n)
            .map(|i| format!("{}if x:\n", " ".repeat(i)))
            .collect::<String>()
            + &format!("{}y\n", " ".repeat(n))
    };
    assert!(lex(&blocks(MAX_DEPTH)).is_ok());
    assert_eq!(fault(&blocks(MAX_DEPTH + 1)).kind, FaultKind::TooDeep);
    let fields = |n: usize| format!("x = {}1{}\n", "f'{".repeat(n), "}'".repeat(n));
    assert!(lex(&fields(40)).is_ok());
    assert_eq!(fault(&fields(MAX_DEPTH)).kind, FaultKind::TooDeep);
}

#[test]
fn a_hostile_input_is_answered_without_a_crash() {
    for src in [
        "'",
        "\"\"\"",
        "f\"",
        "f\"{",
        "(",
        "\\",
        "\n\n\n",
        "\t",
        "    ",
        "\u{feff}",
        "if x:\n",
        "if x:\n    ",
        "x = \u{0}",
        "x = 1\u{c}\n",
        "😀 = 1",
    ] {
        let _ = lex(src);
    }
    // A very long line of one token each is lexed in one loop.
    let long = "f();".repeat(50_000);
    assert!(lex(&long).is_ok());
}

#[test]
fn a_token_knows_its_place() {
    let lexed = lex("a = 1\n  \nb = é + c\n").unwrap();
    let c = (0..lexed.len()).find(|&i| lexed.text(i) == "c").unwrap();
    assert_eq!(lexed.place(0), (1, 1));
    assert_eq!(lexed.place(c), (3, 9));
}

#[test]
fn an_identifier_is_read_leniently() {
    assert!(ident_start('a') && ident_start('_') && ident_start('é') && ident_start('名'));
    assert!(
        !ident_start('1') && !ident_start('$') && !ident_start(' ') && !ident_start('\u{feff}')
    );
    assert!(ident_part('1') && ident_part('a') && !ident_part('-'));
    assert_eq!(words("名前 = 1"), ["名前", "=", "1"]);
}
