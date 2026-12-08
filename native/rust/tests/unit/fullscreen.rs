use super::*;

#[test]
fn state_tokens_parse_and_garbage_is_ignored() {
    assert_eq!(parse_state("on"), Some(true));
    assert_eq!(parse_state(" TRUE "), Some(true));
    assert_eq!(parse_state("off"), Some(false));
    assert_eq!(parse_state("0"), Some(false));
    assert_eq!(parse_state(""), None);
    assert_eq!(parse_state("maybe"), None);
}

#[test]
fn starts_off_and_only_the_host_report_changes_it() {
    let fullscreen = Fullscreen::default();
    assert!(!fullscreen.active());
    assert!(!fullscreen.report("off"), "no change");
    assert!(!fullscreen.report("garbage"));
    assert!(fullscreen.report("on"));
    assert!(fullscreen.active());
    assert!(!fullscreen.report("on"));
    // The system left full screen by itself (floating window, gesture): the mirror follows.
    assert!(fullscreen.report("off"));
    assert!(!fullscreen.active());
}