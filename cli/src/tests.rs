use crate::{
    ui::{nearest_matches, EXIT_REFUSED},
    workspace::{guard_holdout_subject, is_holdout_subject, StudioWorkspace},
};

#[test]
fn holdouts_are_strictly_sealed() {
    for sealed in [
        "sanaa",
        "Sanaa",
        "lev",
        "LEV",
        "holdout_unseen_a",
        "holdout_unseen_b",
        "cohort_holdout_01_ananya",
        "test-holdout-subject",
    ] {
        assert!(is_holdout_subject(sealed), "{sealed} must be recognized as holdout");
        let err = guard_holdout_subject(sealed).expect_err("holdout must be refused");
        assert_eq!(err.code, "holdout-sealed");
        assert_eq!(err.exit_code, EXIT_REFUSED);
    }

    for dev in ["mara", "ciara", "cohort_akiko", "cohort_henrik"] {
        assert!(!is_holdout_subject(dev), "{dev} is a dev subject");
        assert!(guard_holdout_subject(dev).is_ok());
    }
}

#[test]
fn fuzzy_typo_suggestions_rank_closest_commands() {
    let cmds = &["studio", "status", "doctor", "setup", "assets", "world", "craft"];
    assert_eq!(nearest_matches("stduio", cmds, 2).first().copied(), Some("studio"));
    assert_eq!(nearest_matches("doctr", cmds, 2).first().copied(), Some("doctor"));
    assert_eq!(nearest_matches("aset", cmds, 2).first().copied(), Some("assets"));
}

#[test]
fn discovers_workspace_and_filters_holdouts_from_completions() {
    if let Some(ws) = StudioWorkspace::discover() {
        let chars = ws.list_dev_characters();
        for ch in &chars {
            assert!(!is_holdout_subject(ch), "completion leaked holdout {ch}");
            assert!(!ch.starts_with('_'), "completion leaked internal dir {ch}");
        }
        let assets = ws.list_assets();
        assert!(!assets.is_empty(), "expected verified kits from assets/index.json");
    }
}
