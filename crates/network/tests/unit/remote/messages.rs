use super::*;

#[test]
fn remotes_sign_in_pair_and_ask_for_actions_in_json() {
    let pair: Request =
        serde_json::from_str(r#"{"type":"pair","password":"amen","name":"Phone"}"#).expect("reads");
    assert_eq!(
        pair,
        Request::Pair {
            password: "amen".into(),
            name: "Phone".into()
        }
    );
    let bare: Request = serde_json::from_str(r#"{"type":"pair"}"#).expect("reads");
    assert!(
        matches!(bare, Request::Pair { name, password } if name.is_empty() && password.is_empty())
    );
    let sign_in: Request =
        serde_json::from_str(r#"{"type":"sign_in","secret":"abc"}"#).expect("reads");
    assert_eq!(
        sign_in,
        Request::SignIn {
            secret: "abc".into()
        }
    );
    let actions: Vec<Option<RemoteAction>> = ["next", "previous", "black", "clear", "forget"]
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
            Some(RemoteAction::Clear),
            None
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
    let options = serde_json::to_value(Reply::Options {
        controller: true,
        new_devices: false,
        password: true,
    })
    .expect("writes");
    assert_eq!(options["type"], "options");
    assert_eq!(options["new_devices"], false);
    let paired = serde_json::to_value(Reply::Paired {
        secret: "s".into(),
        name: "Phone".into(),
    })
    .expect("writes");
    assert_eq!(paired["secret"], "s");
    assert_eq!(paired["name"], "Phone");
}
