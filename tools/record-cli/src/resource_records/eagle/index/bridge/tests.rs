use super::reject_trial;

#[test]
fn obsolete_trial_binding_never_selects_a_transport() {
    assert!(reject_trial(false).is_ok());
    assert!(
        reject_trial(true)
            .unwrap_err()
            .contains("no longer a transport")
    );
}
