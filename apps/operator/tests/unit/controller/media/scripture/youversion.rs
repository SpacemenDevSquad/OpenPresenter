use crate::controller::media::scripture::youversion::{
    NO_KEY, YOUVERSION_KEY_PAGE, youversion_message,
};
use scripture::ScriptureError;

#[test]
fn the_pop_up_says_why_there_is_no_list() {
    assert!(NO_KEY.starts_with("No YouVersion API key."));
    let refused = youversion_message(&ScriptureError::BadKey);
    assert!(refused.starts_with("The YouVersion API key isn't valid."));
    let offline = youversion_message(&ScriptureError::YouVersion("no route".into()));
    assert_eq!(
        offline,
        "Couldn't get the list: couldn't reach YouVersion: no route"
    );
}

#[test]
fn get_a_key_goes_to_youversions_apps_page() {
    assert_eq!(
        YOUVERSION_KEY_PAGE,
        "https://platform.youversion.com/platform/apps"
    );
}
