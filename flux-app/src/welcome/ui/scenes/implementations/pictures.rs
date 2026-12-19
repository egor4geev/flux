use gpui::{AnyElement, App};

use crate::welcome::ui::guide::Tour;
use crate::welcome::ui::scenes::{problem, search, windows};
use crate::welcome::ui::scenes_vcs;

/// The size a picture is drawn at: the right side of a tour slide.
pub const SCENE_WIDTH: f32 = 560.;

pub const SCENE_HEIGHT: f32 = 420.;

/// The small window's text: the size of the interface and of the code in it.
pub const SCENE_TEXT: f32 = 11.;

pub const SCENE_CODE: f32 = 11.5;

pub const SCENE_LINE_HEIGHT: f32 = 19.;

/// The small window's title bar and the editor's tab bar.
pub const TITLE_HEIGHT: f32 = 30.;

pub const TABS_HEIGHT: f32 = 30.;

/// The launchpad's column, and where the content starts after it (with the gap of Islands).
pub const LAUNCHPAD_WIDTH: f32 = 30.;

/// A tour slide's picture at `progress` of its show.
pub fn scene(tour: Tour, progress: f32, cx: &App) -> AnyElement {
    match tour {
        Tour::Search => search(progress, cx),
        Tour::Code => problem(progress, cx),
        Tour::Git => scenes_vcs::git(progress, cx),
        Tour::Claude => scenes_vcs::claude(progress, cx),
        Tour::Windows => windows(progress, cx),
    }
}
