use super::*;

#[test]
fn diff_marks_changed_lines() {
    let got = diff_lines("a\nb", "a\nc");
    assert_eq!(
        got,
        [(' ', "a".into()), ('-', "b".into()), ('+', "c".into())]
    );
    let got: String = diff_lines("a\nb\nc\nd", "a\nc\nx\nd")
        .iter()
        .map(|l| l.0)
        .collect();
    assert_eq!(got, " - + ");
    assert_eq!(diff_lines("", "a"), [('+', "a".into())]);
}
