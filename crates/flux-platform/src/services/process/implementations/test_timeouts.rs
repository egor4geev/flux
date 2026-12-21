/// How many times longer a test may wait for a program it starts: 4 on Windows, 1 elsewhere.
/// Windows starts processes several times slower than macOS, a GitHub Windows runner the slowest:
/// on 2026-12-17 three CI runs in a row timed out in tests waiting for a child process, each time in
/// other ones, and every one passed on a rerun.
pub const TEST_WAIT_SCALE: u32 = if cfg!(windows) { 4 } else { 1 };

/// The limit of a test's wait that includes starting a child process (a fake agent, a shell, a
/// language server, a plugin's program), scaled by [`TEST_WAIT_SCALE`]. Only the limits of waits for
/// something to happen; a limit that proves something didn't happen stays as it is, unless the
/// scaled one is still well under what it rules out.
pub const fn test_wait(limit: std::time::Duration) -> std::time::Duration {
    limit.saturating_mul(TEST_WAIT_SCALE)
}
