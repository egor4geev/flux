/// How the adapter is talked to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    /// Through its stdin and stdout.
    Stdio,
    /// It listens on this port of the machine.
    Tcp { port: u16 },
}
