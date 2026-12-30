#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberRole {
    Nda,
    Founder,
    Pioneer,
    PioneerFriend,
    Resident,
    Member,
}
