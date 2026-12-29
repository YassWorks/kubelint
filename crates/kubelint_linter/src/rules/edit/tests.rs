use super::set_field;

const PATH: &[&str] = &["securityContext", "allowPrivilegeEscalation"];

/// Each input with the text after setting `PATH` to `false` in its first mapping, or
/// `None` when no edit is offered.
const CASES: &[(&str, Option<&str>)] = &[
    (
        "name: a\nimage: x\n",
        Some("name: a\nimage: x\nsecurityContext:\n  allowPrivilegeEscalation: false\n"),
    ),
    (
        "- name: a\n  image: x # pinned\n- name: b\n",
        Some(
            "- name: a\n  image: x # pinned\n  securityContext:\n    allowPrivilegeEscalation: false\n- name: b\n",
        ),
    ),
    (
        "name: a\nimage: x",
        Some("name: a\nimage: x\nsecurityContext:\n  allowPrivilegeEscalation: false"),
    ),
    (
        "name: a\nsecurityContext:\n  runAsNonRoot: true\n\n  # last\n",
        Some(
            "name: a\nsecurityContext:\n  runAsNonRoot: true\n  allowPrivilegeEscalation: false\n\n  # last\n",
        ),
    ),
    (
        "name: a\nsecurityContext:\n  capabilities:\n    add: [NET_ADMIN]\n",
        Some(
            "name: a\nsecurityContext:\n  capabilities:\n    add: [NET_ADMIN]\n  allowPrivilegeEscalation: false\n",
        ),
    ),
    (
        "name: a\nimage:\n",
        Some("name: a\nimage:\nsecurityContext:\n  allowPrivilegeEscalation: false\n"),
    ),
    (
        "name: a\nimage: !!str\n",
        Some("name: a\nimage: !!str\nsecurityContext:\n  allowPrivilegeEscalation: false\n"),
    ),
    (
        "securityContext:\n  allowPrivilegeEscalation: true\n",
        Some("securityContext:\n  allowPrivilegeEscalation: false\n"),
    ),
    (
        "securityContext:\n  allowPrivilegeEscalation:\n",
        Some("securityContext:\n  allowPrivilegeEscalation: false\n"),
    ),
    (
        "securityContext:\n  allowPrivilegeEscalation : # unset\n",
        Some("securityContext:\n  allowPrivilegeEscalation : false # unset\n"),
    ),
    (
        "securityContext:\n  allowPrivilegeEscalation: ~\n",
        Some("securityContext:\n  allowPrivilegeEscalation: false\n"),
    ),
    (
        "securityContext:\nname: a\n",
        Some("securityContext: {allowPrivilegeEscalation: false}\nname: a\n"),
    ),
    (
        "securityContext: null\n",
        Some("securityContext: {allowPrivilegeEscalation: false}\n"),
    ),
    (
        "{name: a, image: x}",
        Some("{name: a, image: x, securityContext: {allowPrivilegeEscalation: false}}"),
    ),
    (
        "{name: a, image: x, }",
        Some("{name: a, image: x, securityContext: {allowPrivilegeEscalation: false}, }"),
    ),
    (
        "{name: a, securityContext: {}}",
        Some("{name: a, securityContext: {allowPrivilegeEscalation: false}}"),
    ),
    (
        "{name: a, securityContext: {runAsNonRoot: true}}",
        Some("{name: a, securityContext: {runAsNonRoot: true, allowPrivilegeEscalation: false}}"),
    ),
    (
        "{name: a, securityContext: {allowPrivilegeEscalation: yes}}",
        Some("{name: a, securityContext: {allowPrivilegeEscalation: false}}"),
    ),
    // A key written twice, a value of another type, with a tag or after an anchor.
    ("securityContext: {}\nsecurityContext: {}\n", None),
    ("securityContext: [a]\n", None),
    ("securityContext: off\n", None),
    ("securityContext: \"~\"\n", None),
    (
        "securityContext: {allowPrivilegeEscalation: !!bool true}\n",
        None,
    ),
    (
        "securityContext: {allowPrivilegeEscalation: \"true\"}\n",
        None,
    ),
    // A flow mapping whose last value is missing or an empty tagged string, a block
    // mapping that ends in a block scalar or does not start its line.
    ("{name: a, image: }", None),
    ("{name: a, image: !!str }", None),
    ("{name: a, stdin}", None),
    ("{name: a, securityContext: {runAsNonRoot}}", None),
    ("name: a\nargs: |\n  run\n", None),
    ("? name\n: a\n", None),
];

#[test]
fn sets_a_field() {
    for &(input, expected) in CASES {
        let parse = kubelint_yaml::parse(input);
        let root = parse.documents[0]
            .root
            .as_ref()
            .expect("every case has a root");
        let mapping = root.items().next().unwrap_or(root);
        let fixed = set_field(input, mapping, PATH, "false", "\n").map(|edit| {
            let mut text = input.to_owned();
            text.replace_range(
                std::ops::Range::<usize>::from(edit.range),
                &edit.replacement,
            );
            text
        });
        assert_eq!(fixed.as_deref(), expected, "{input:?}");
    }
}

#[test]
fn writes_the_given_line_ending() {
    let input = "name: a\r\nimage: x\r\n";
    let parse = kubelint_yaml::parse(input);
    let root = parse.documents[0].root.as_ref().expect("a root");
    let edit = set_field(input, root, PATH, "false", "\r\n").expect("an edit");
    assert_eq!(
        edit.replacement,
        "\r\nsecurityContext:\r\n  allowPrivilegeEscalation: false"
    );
}

#[test]
fn skips_a_mapping_with_merged_entries() {
    let input = "base: &b {securityContext: {}}\nc:\n  <<: *b\n  name: a\n";
    let parse = kubelint_yaml::parse(input);
    let root = parse.documents[0].root.as_ref().expect("a root");
    let merged = root.get("c").expect("`c` is there");
    assert_eq!(set_field(input, merged, PATH, "false", "\n"), None);
}
