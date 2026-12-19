/// Where the paths came from: this determines where errors are reported.
#[derive(Clone, Copy)]
pub(in crate::workspace) enum Source {
    CommandLine,
    Dialog,
}
