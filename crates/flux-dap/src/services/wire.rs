pub(crate) use structs::link::Link;
pub(crate) use structs::packet::Packet;
mod structs {
    pub(super) mod link;
    pub(super) mod packet;
}
mod implementations {
    pub(super) mod decode;
    pub(super) mod link;
}
pub(crate) use implementations::decode::*;
