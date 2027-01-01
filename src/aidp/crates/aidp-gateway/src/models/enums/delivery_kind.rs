use serde::Serialize;

aidp_util::string_enum! {
    /// `Delivery.kind` values that send something.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    pub enum DeliveryKind {
        Webhook = "webhook",
    }
}
