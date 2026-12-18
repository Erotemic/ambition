//! `run_game.sh --no-build` (or `--lenient`) plays content NEWER than the
//! binary: a field the binary does not know is a warning, not a refusal.

#[test]
fn a_lenient_compile_ignores_an_added_field_and_says_so() {
    let root = tempfile::tempdir().expect("a temporary pack root");
    ambition_content::pack::export_sources_to(root.path()).expect("the pack exports");
    let rules = root.path().join("data/ambition_rules.ron");
    let text = std::fs::read_to_string(&rules).expect("the rules exist");
    let anchor = "\n    boss_idle_bark: (";
    assert!(text.contains(anchor), "the premise: the rules open with boss_idle_bark");
    let added = text.replacen(anchor, "\n    a_field_from_the_future: [(id: \"x\", minutes: Some(5))],\n    boss_idle_bark: (", 1);
    std::fs::write(&rules, added).expect("the newer rules are written");

    // Control: the default compile still refuses the field.
    if !ambition_content_pack::lenient_unknown_fields() {
        assert!(ambition_content::pack::compile_pack_from(root.path()).is_err(), "strict by default");
    }

    let pack = ambition_content_pack::with_lenient_unknown_fields(|| {
        ambition_content::pack::compile_pack_from(root.path())
    })
    .expect("a lenient compile plays content that only added a field");
    let ignored: Vec<_> = pack
        .diagnostics
        .iter()
        .filter(|d| d.code == ambition_content_pack::DiagnosticCode::UnknownField)
        .collect();
    assert_eq!(ignored.len(), 1, "{ignored:?}");
    assert!(!ignored[0].is_error());
    assert_eq!(ignored[0].field.as_deref(), Some("a_field_from_the_future"));
}
