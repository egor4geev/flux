/// A question raised by the agent on the board, mirrored in the chat progress strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoardQuestion {
    pub id: String,
    pub board_id: Option<String>,
    pub question: String,
    pub choices: Vec<String>,
}
