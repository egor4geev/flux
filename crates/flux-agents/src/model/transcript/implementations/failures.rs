/// Whether a failed request says that the network is gone, by the words the agents' CLIs use: none
/// of them has a kind of its own for it.
pub(crate) fn lost_connection(text: &str) -> bool {
    const SIGNS: [&str; 10] = [
        "unable to connect",
        "connection error",
        "connection refused",
        "network error",
        "error sending request",
        "fetch failed",
        "econnrefused",
        "econnreset",
        "enotfound",
        "etimedout",
    ];
    let text = text.to_lowercase();
    SIGNS.iter().any(|sign| text.contains(sign))
}

#[test]
fn a_lost_connection_is_told_from_other_failures() {
    assert!(lost_connection(
        "API Error: Unable to connect to API (ConnectionRefused)"
    ));
    assert!(lost_connection("API Error: Connection error."));
    assert!(lost_connection(
        "stream disconnected before completion: error sending request for url"
    ));
    assert!(!lost_connection("API Error: 529 overloaded_error"));
    assert!(!lost_connection("The file connection.rs has an error"));
    assert!(!lost_connection(""));
}
