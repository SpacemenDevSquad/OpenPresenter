use super::*;

#[test]
fn plain_http_is_refused_before_any_connection() {
    let refused = agent(None).get("http://127.0.0.1:9/").call();
    assert!(matches!(refused, Err(ureq::Error::RequireHttpsOnly(_))));
}
