use super::*;

#[test]
fn the_size_of_an_excerpt_does_not_depend_on_the_distance_between_labels() {
    let file = SourceFile::new("a.yaml", "é: 1\n".repeat(100_000));
    let size = |distance| {
        let last = distance * "é: 1\n".len();
        excerpt(&file, &[0..1, last..last + 1], CONTEXT).0.len()
    };
    assert_eq!(size(100), size(90_000));
}
