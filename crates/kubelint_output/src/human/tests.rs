use kubelint_source::TextSize;

use super::*;

/// A file of `count` lines with different indents, widths and blank lines.
fn file_of(count: usize) -> SourceFile {
    let line = |i: usize| match i % 7 {
        3 => String::new(),
        n => format!("{}é{i}: ü", "  ".repeat(n % 4)),
    };
    let lines: Vec<_> = (1..=count).map(line).collect();
    SourceFile::new("deploy/é.yaml", lines.join("\n"))
}

/// The range from the third byte of the first line, or its end, to the end of the last line.
fn lines(file: &SourceFile, first: u32, last: u32) -> TextRange {
    let range = |line| {
        let range = file.line_index().line_range(file.text(), line);
        range.expect("the file has the line")
    };
    let start = range(first).start() + TextSize::new(2).min(range(first).len());
    TextRange::new(start, range(last).end().max(start))
}

/// Asserts that `context` does not change the rendering of labels at `ranges`, whichever
/// of them is the primary one.
fn assert_same_as_whole(file: SourceFile, ranges: &[TextRange]) {
    let files = [file];
    for primary in 0..ranges.len() {
        let label = |i: usize| Label::new(FileId(0), ranges[i]).with_message(format!("label {i}"));
        let mut diagnostic = Diagnostic::new(
            "KL1004",
            Severity::Error,
            "two lines\n12 | of title",
            label(primary),
        )
        .with_help("two lines\n12 | of help");
        for i in (0..ranges.len()).filter(|&i| i != primary) {
            diagnostic = diagnostic.with_secondary(label(i));
        }
        for renderer in [Renderer::plain(), Renderer::styled()] {
            let render = |context| finding(&renderer, &files, &diagnostic, Some("rule"), context);
            assert_eq!(render(CONTEXT), render(u32::MAX), "{ranges:?}");
        }
    }
}

#[test]
fn two_labels_at_any_distance_render_as_with_every_line_between_them() {
    for last in 2..=115 {
        for (first_len, last_len) in [(0, 0), (1, 0), (0, 3), (30, 0)] {
            let file = file_of(120);
            let ranges = [
                lines(&file, 2, 2 + first_len),
                lines(&file, last, last + last_len),
            ];
            assert_same_as_whole(file, &ranges);
        }
    }
}

#[test]
fn labels_with_several_gaps_render_as_with_every_line_between_them() {
    for middle in (3..=1100).step_by(61) {
        let file = file_of(1200);
        let ranges = [
            lines(&file, 1, 1),
            lines(&file, middle, middle),
            lines(&file, middle + 7, middle + 60),
            lines(&file, 1200, 1200),
        ];
        assert_same_as_whole(file, &ranges);
    }
}

#[test]
fn a_path_with_colons_digits_or_a_line_break_keeps_them() {
    for path in ["a:12:3.yaml", "12", "a\n111 x.yaml", "111 |\n111 |"] {
        for (first, last) in [(2, 112), (100, 120)] {
            let file = SourceFile::new(path, file_of(120).text());
            let ranges = [lines(&file, first, first), lines(&file, last, last)];
            assert_same_as_whole(file, &ranges);
        }
    }
}

#[test]
fn a_label_that_ends_with_a_line_break_renders_as_with_every_line_before_it() {
    for last in 20..=110 {
        let file = file_of(120);
        let with_break = |range: TextRange| range.cover_offset(range.end() + TextSize::new(1));
        let ranges = [
            with_break(lines(&file, 4, 4)),
            with_break(lines(&file, last - 1, last)),
        ];
        assert_same_as_whole(file, &ranges);
    }
}

#[test]
fn a_label_at_the_end_of_the_file_renders_as_with_every_line_before_it() {
    let file = SourceFile::new("eof.yaml", format!("{}\n", file_of(120).text()));
    let end = TextRange::empty(TextSize::of(file.text()));
    let ranges = [lines(&file, 4, 4), end];
    assert_same_as_whole(file, &ranges);
}
