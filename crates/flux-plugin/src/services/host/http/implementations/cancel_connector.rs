use ureq::unversioned::transport::{ConnectionDetails, Connector, Transport};

use crate::services::host::http::{CancelConnector, Cancellable};

impl<In: Transport> Connector<In> for CancelConnector {
    type Out = Cancellable<In>;

    fn connect(
        &self,
        _: &ConnectionDetails,
        chained: Option<In>,
    ) -> Result<Option<Self::Out>, ureq::Error> {
        Ok(chained.map(|inner| Cancellable { inner }))
    }
}
