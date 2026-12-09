use kubelint_source::TextRange;

use super::touches;

#[test]
fn an_edit_touches_an_anchor_it_changes() {
    let anchored = TextRange::new(10.into(), 20.into());
    let cases = [
        ((15, 25), true),
        ((0, 30), true),
        ((12, 12), true),
        ((10, 10), true),
        ((20, 20), true),
        ((5, 10), false),
        ((20, 25), false),
        ((9, 9), false),
        ((21, 21), false),
    ];
    for ((start, end), expected) in cases {
        let edit = TextRange::new(start.into(), end.into());
        assert_eq!(touches(edit, anchored), expected, "{edit:?}");
    }
}
