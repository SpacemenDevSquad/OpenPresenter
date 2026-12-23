use super::*;

#[test]
fn remotes_pair_sign_in_and_ask_for_actions_in_json() {
    let pair: Request =
        serde_json::from_str(r#"{"type":"pair","password":"amen","name":"Phone"}"#).expect("reads");
    assert_eq!(
        pair,
        Request::Pair {
            password: "amen".into(),
            name: "Phone".into()
        }
    );
    let nameless: Request =
        serde_json::from_str(r#"{"type":"pair","password":"amen"}"#).expect("reads");
    assert!(matches!(nameless, Request::Pair { name, .. } if name.is_empty()));
    let actions: Vec<Option<RemoteAction>> = ["next", "previous", "black", "clear"]
        .iter()
        .map(|kind| {
            serde_json::from_str::<Request>(&format!(r#"{{"type":"{kind}"}}"#))
                .expect("reads")
                .action()
        })
        .collect();
    assert_eq!(
        actions,
        [
            Some(RemoteAction::Next),
            Some(RemoteAction::Previous),
            Some(RemoteAction::Black),
            Some(RemoteAction::Clear)
        ]
    );
    assert!(serde_json::from_str::<Request>(r#"{"type":"jump"}"#).is_err());
}

#[test]
fn replies_say_what_happened_and_why() {
    let refused = serde_json::to_value(Reply::Refused {
        reason: Refusal::WrongPassword,
    })
    .expect("writes");
    assert_eq!(refused["type"], "refused");
    assert_eq!(refused["reason"], "wrong_password");
    let paired = serde_json::to_value(Reply::Paired { key: "k".into() }).expect("writes");
    assert_eq!(paired["key"], "k");
}
