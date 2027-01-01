//! The clock of an answer being typed out. The pace is the mock-up's: a letter each 30 ms, longer
//! after punctuation and between paragraphs. A live answer that has fallen behind hurries: what
//! waits is typed within about [`LAG`], however much of it there is.

use std::time::{Duration, Instant};

use flux_base::markdown::Block;
use unicode_segmentation::UnicodeSegmentation;

use crate::model::transcript::{
    TypedPoint, TypedText, block_text, point_at_letters, typed_end, typed_letters,
};

/// The milliseconds after a letter, at the normal pace.
const LETTER: f32 = 30.;
const COMMA: f32 = 66.;
const SENTENCE: f32 = 145.;
/// Between two blocks, and at a line break in one.
const BREAK: f32 = 115.;
/// Code and tables are looked at rather than read: they go by faster.
const CODE: f32 = 8.;
const CODE_BREAK: f32 = 24.;

/// How far behind the received text the typing falls at most, about: the milliseconds of the
/// normal pace what waits is hurried into.
const LAG: f32 = 1200.;

/// A step longer than this isn't one: the computer was busy or asleep.
const LONGEST_STEP: Duration = Duration::from_secs(1);

impl TypedText {
    pub(crate) fn point(&self) -> TypedPoint {
        self.point
    }

    pub(crate) fn is_paused(&self) -> bool {
        self.paused
    }

    /// The whole answer shows, as it comes.
    pub(crate) fn is_whole(&self) -> bool {
        self.whole
    }

    pub(crate) fn is_replay(&self) -> bool {
        self.replay
    }

    /// Something received isn't shown yet.
    pub(crate) fn is_behind(&self, blocks: &[Block]) -> bool {
        !self.whole && self.point < typed_end(blocks)
    }

    /// When it was moved on last, while it runs.
    pub(crate) fn clock(&self) -> Option<Instant> {
        self.clock
    }

    pub(crate) fn pause(&mut self) {
        self.paused = true;
        self.clock = None;
    }

    pub(crate) fn resume(&mut self) {
        self.paused = false;
    }

    /// Shows everything, and what is still to come as it comes.
    pub(crate) fn show_whole(&mut self) {
        *self = Self {
            whole: true,
            ..Self::default()
        };
    }

    /// Everything received so far shows; what comes later is typed.
    pub(crate) fn catch_up(&mut self, blocks: &[Block]) {
        self.point = typed_end(blocks);
        self.clock = None;
        self.due = 0.;
    }

    /// The finished answer is typed from its start again.
    pub(crate) fn type_again(&mut self) {
        *self = Self {
            replay: true,
            ..Self::default()
        };
    }

    /// The answer was parsed again: the place stays within it, between two letters.
    pub(crate) fn settle(&mut self, blocks: &[Block]) {
        let end = typed_end(blocks);
        if self.point >= end {
            self.point = end;
        } else {
            let text = block_text(&blocks[self.point.block]);
            self.point.byte = self.point.byte.min(text.len());
            while !text.is_char_boundary(self.point.byte) {
                self.point.byte -= 1;
            }
        }
    }

    /// Like [`Self::settle`], keeping at least the `letters` characters already in sight when a
    /// block splits (a paragraph into a paragraph and a table, say).
    pub(crate) fn settle_keeping(&mut self, blocks: &[Block], letters: usize) {
        self.settle(blocks);
        if typed_letters(blocks, self.point) < letters {
            self.point = point_at_letters(blocks, letters);
        }
    }

    /// Starts the clock if there is something to type.
    pub(crate) fn start(&mut self, blocks: &[Block], now: Instant) {
        if !self.paused && self.clock.is_none() && self.is_behind(blocks) {
            self.clock = Some(now);
            self.due = self.due.max(LETTER);
        }
    }

    /// Types what is due by `now` at `speed` times the normal pace; whether anything came.
    pub(crate) fn advance(&mut self, blocks: &[Block], speed: f32, now: Instant) -> bool {
        if self.paused || !self.is_behind(blocks) {
            self.clock = None;
            return false;
        }
        let Some(since) = self.clock.replace(now) else {
            return false;
        };
        let step = now.saturating_duration_since(since).min(LONGEST_STEP);
        self.due -= step.as_secs_f32() * 1000. * self.pace(blocks, speed);
        let before = self.point;
        while self.due <= 0. && self.point < typed_end(blocks) {
            self.type_block(blocks);
        }
        if !self.is_behind(blocks) {
            self.clock = None;
            self.due = self.due.max(0.);
        }
        self.point != before
    }

    /// How long until the next letter; `None` while it rests.
    pub(crate) fn wait(&self, blocks: &[Block], speed: f32) -> Option<Duration> {
        self.clock?;
        let wait = self.due.max(0.) / self.pace(blocks, speed) / 1000.;
        Some(Duration::from_secs_f32(wait))
    }

    /// How many milliseconds of the normal pace go by in one.
    fn pace(&self, blocks: &[Block], speed: f32) -> f32 {
        let hurry = match self.replay {
            true => 1.,
            false => (self.left(blocks) / LAG).max(1.),
        };
        speed * hurry
    }

    /// The milliseconds what is left would take at the normal pace, roughly.
    fn left(&self, blocks: &[Block]) -> f32 {
        blocks
            .iter()
            .enumerate()
            .skip(self.point.block)
            .map(|(index, block)| {
                let text = block_text(block);
                let from = if index == self.point.block {
                    self.point.byte.min(text.len())
                } else {
                    0
                };
                let letters = text.get(from..).unwrap_or_default().chars().count();
                letters as f32 * if is_dense(block) { CODE } else { LETTER } + BREAK
            })
            .sum()
    }

    /// Types the letters due in the block at the point, and goes on to the next one after its last.
    fn type_block(&mut self, blocks: &[Block]) {
        let block = &blocks[self.point.block];
        let text = block_text(block);
        let dense = is_dense(block);
        for letter in text
            .get(self.point.byte..)
            .unwrap_or_default()
            .graphemes(true)
        {
            if self.due > 0. {
                return;
            }
            self.point.byte += letter.len();
            self.due += delay(letter, dense);
        }
        if self.due <= 0. && self.point.block + 1 < blocks.len() {
            self.point = TypedPoint {
                block: self.point.block + 1,
                byte: 0,
            };
            self.due += if dense { CODE_BREAK } else { BREAK };
        }
    }
}

fn is_dense(block: &Block) -> bool {
    matches!(block, Block::Code(_) | Block::Table(_))
}

/// The pause after `letter`.
fn delay(letter: &str, dense: bool) -> f32 {
    match letter {
        "\n" | "\r\n" if dense => CODE_BREAK,
        _ if dense => CODE,
        "\n" | "\r\n" => BREAK,
        "." | "!" | "?" | "…" => SENTENCE,
        "," | "—" | ":" | ";" => COMMA,
        _ => LETTER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::transcript::{shown_text, typable, typed_blocks};
    use flux_base::markdown::parse;

    const TICK: Duration = Duration::from_millis(33);

    /// An answer coming in, typed by a clock the test moves.
    struct Chat {
        now: Instant,
        source: String,
        blocks: Vec<Block>,
        text: TypedText,
        speed: f32,
    }

    impl Chat {
        fn new(now: Instant) -> Self {
            Self {
                now,
                source: String::new(),
                blocks: Vec::new(),
                text: TypedText::default(),
                speed: 1.,
            }
        }

        fn receive(&mut self, chunk: &str) {
            self.source.push_str(chunk);
            self.set(parse(&typable(&self.source)));
        }

        fn end(&mut self) {
            self.set(parse(&self.source));
        }

        fn set(&mut self, blocks: Vec<Block>) {
            self.blocks = blocks;
            self.text.settle(&self.blocks);
            self.text.start(&self.blocks, self.now);
        }

        fn tick(&mut self) -> String {
            self.now += TICK;
            self.text.advance(&self.blocks, self.speed, self.now);
            self.shown()
        }

        fn shown(&self) -> String {
            shown_text(&typed_blocks(&self.blocks, self.text.point()))
        }

        /// Ticks until the clock stops; how many letters each tick showed at most, and how long.
        fn finish(&mut self) -> Duration {
            let from = self.now;
            while self.text.clock().is_some() {
                self.tick();
                assert!(self.now - from < Duration::from_secs(600), "never ends");
            }
            self.now - from
        }

        fn whole(&self) -> String {
            shown_text(&parse(&self.source))
        }
    }

    const STORY: &str = "Привет! 👋 Давай **покажу**, как печатается ответ.\n\nСемья 👨‍👩‍👧‍👦, флаг 🇫🇮 и й из двух знаков.\n\n- раз\n- два\n\n```rust\nfn main() {}\n```\n\nКонец.";

    #[test]
    fn the_end_is_the_text_received_whatever_the_portions() {
        for size in [1, 2, 3, 7, 40, 10_000] {
            let mut chat = Chat::new(Instant::now());
            let bytes: Vec<char> = STORY.chars().collect();
            let mut last = String::new();
            for portion in bytes.chunks(size) {
                chat.receive(&portion.iter().collect::<String>());
                let shown = chat.tick();
                assert!(shown.starts_with(&last), "{last:?} → {shown:?}");
                assert!(chat.whole().starts_with(&shown) || size < 40, "{shown:?}");
                last = shown;
            }
            chat.end();
            chat.finish();
            assert_eq!(chat.shown(), chat.whole(), "portions of {size}");
            assert!(chat.text.wait(&chat.blocks, 1.).is_none());
        }
    }

    #[test]
    fn a_letter_of_several_characters_comes_whole() {
        let mut chat = Chat::new(Instant::now());
        chat.receive("👨‍👩‍👧‍👦🇫🇮e\u{301}й ");
        chat.end();
        let mut seen = vec![String::new()];
        while chat.text.clock().is_some() {
            let shown = chat.tick();
            if seen.last() != Some(&shown) {
                seen.push(shown);
            }
        }
        let letters: Vec<usize> = seen.iter().map(|s| s.graphemes(true).count()).collect();
        assert_eq!(letters, (0..seen.len()).collect::<Vec<_>>());
        assert_eq!(chat.shown(), "👨‍👩‍👧‍👦🇫🇮e\u{301}й");
    }

    #[test]
    fn a_long_answer_is_not_held_back() {
        let mut chat = Chat::new(Instant::now());
        chat.receive(&"Слово за словом, строка за строкой. ".repeat(300));
        chat.end();
        let normal = chat.finish();
        assert!(normal < Duration::from_secs(10), "{normal:?}");

        let mut fast = Chat::new(Instant::now());
        fast.speed = 2.;
        fast.receive(&"Слово за словом, строка за строкой. ".repeat(300));
        fast.end();
        assert!(fast.finish() < normal * 6 / 10);
    }

    #[test]
    fn a_stream_is_followed_closely() {
        // 300 letters a second, for ten seconds: ten times faster than the normal pace.
        let mut chat = Chat::new(Instant::now());
        for _ in 0..300 {
            chat.receive("десять бук");
            chat.receive(" ");
            chat.tick();
        }
        let behind = chat.source.chars().count() - chat.shown().chars().count();
        assert!(behind < 600, "{behind} letters behind");
    }

    #[test]
    fn a_replay_keeps_the_exact_pace() {
        let mut chat = Chat::new(Instant::now());
        chat.receive(&"а".repeat(1000));
        chat.end();
        chat.text.type_again();
        chat.text.start(&chat.blocks, chat.now);
        let took = chat.finish();
        assert!(took > Duration::from_secs(29) && took < Duration::from_secs(31));
        assert!(chat.text.is_replay());
        assert_eq!(chat.shown(), chat.whole());
    }

    #[test]
    fn a_pause_keeps_the_place_when_the_stream_ends() {
        let mut chat = Chat::new(Instant::now());
        chat.receive("Один два три четыре пять ");
        for _ in 0..5 {
            chat.tick();
        }
        let shown = chat.shown();
        chat.text.pause();
        chat.receive("шесть семь");
        chat.end();
        for _ in 0..100 {
            assert_eq!(chat.tick(), shown);
        }
        assert!(chat.text.wait(&chat.blocks, 1.).is_none(), "no timer");
        assert!(chat.text.is_behind(&chat.blocks));

        chat.text.resume();
        chat.text.start(&chat.blocks, chat.now);
        let next = chat.tick();
        assert!(next.starts_with(&shown) && next.len() < shown.len() + 8);
        chat.finish();
        assert_eq!(chat.shown(), "Один два три четыре пять шесть семь");
    }

    #[test]
    fn the_whole_answer_shows_on_a_pause_too() {
        let mut chat = Chat::new(Instant::now());
        chat.receive("Один два три ");
        chat.tick();
        chat.text.pause();
        chat.text.show_whole();
        assert!(chat.text.is_whole() && !chat.text.is_paused());
        chat.receive("четыре ");
        assert!(!chat.text.is_behind(&chat.blocks));
        assert!(chat.text.wait(&chat.blocks, 1.).is_none());
    }

    #[test]
    fn two_answers_have_their_own_clocks() {
        let now = Instant::now();
        let (mut one, mut two) = (Chat::new(now), Chat::new(now));
        one.receive("Первый разговор ");
        two.receive("Второй разговор ");
        two.speed = 2.;
        for _ in 0..6 {
            one.tick();
            two.tick();
        }
        one.text.pause();
        let paused = one.shown();
        two.finish();
        assert_eq!(one.tick(), paused);
        assert_eq!(two.shown(), "Второй разговор");
        assert!(paused.len() < "Первый разговор".len());
    }

    #[test]
    fn what_came_while_away_is_not_typed() {
        let mut chat = Chat::new(Instant::now());
        chat.receive("Начало ответа ");
        chat.tick();
        chat.receive("и всё, что пришло без нас ");
        chat.text.catch_up(&chat.blocks);
        assert_eq!(chat.shown(), "Начало ответа и всё, что пришло без нас");
        chat.receive("и дальше ");
        let next = chat.tick();
        assert!(next.len() < "Начало ответа и всё, что пришло без нас и дальше".len());
        chat.finish();
        assert_eq!(
            chat.shown(),
            "Начало ответа и всё, что пришло без нас и дальше"
        );
    }

    #[test]
    fn a_wait_grows_after_a_sentence() {
        let mut chat = Chat::new(Instant::now());
        chat.receive("А. Б");
        chat.end();
        chat.tick();
        let letter = chat.text.wait(&chat.blocks, 1.).unwrap();
        chat.tick();
        let sentence = chat.text.wait(&chat.blocks, 1.).unwrap();
        assert!(letter < Duration::from_millis(31) && sentence > Duration::from_millis(110));
        assert!(chat.text.wait(&chat.blocks, 2.).unwrap() < sentence);
    }

    #[test]
    fn full_markup_sample_streams_and_types_to_exact_text() {
        let sample = concat!(
            "# Что умеет разметка\n",
            "Заголовки, **жирный**, *курсив*, ~~зачёркнутый~~, `код` и ==выделение маркером==.\n\n",
            "## Цвет\n",
            ":green[Зелёный], :red[красный], :orange[оранжевый], :blue[синий], :violet[фиолетовый] и :gray[серый].\n\n",
            "### Списки и дела\n",
            "- [x] сделано\n",
            "- [ ] осталось\n\n",
            "> [!note] Выноски\n",
            "> Пять видов: заметка, совет, важно, внимание, осторожно.\n\n",
            "```rust\n",
            "pub const SMOOTH: Curve = Curve::spring(0.26, 1.0);\n",
            "```",
        );
        for size in [1, 3, 11, 50] {
            let mut chat = Chat::new(Instant::now());
            let chars: Vec<char> = sample.chars().collect();
            let mut last = String::new();
            for chunk in chars.chunks(size) {
                chat.receive(&chunk.iter().collect::<String>());
                let shown = chat.tick();
                assert!(
                    shown.starts_with(&last),
                    "size {size}: {last:?} → {shown:?}"
                );
                last = shown;
            }
            chat.end();
            chat.finish();
            assert_eq!(chat.shown(), chat.whole(), "size {size}");
        }
    }
}
