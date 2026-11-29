pub mod op;
pub mod start;
pub mod status;
pub mod stop;

use mc_types::tcp::protocol::ResponsePayload;

/// Nombre corto del payload para mensajes de error. `match` exhaustivo a
/// proposito: una variante nueva en `mc_types` obliga a nombrarla aqui.
pub(crate) fn payload_kind(p: &ResponsePayload) -> &'static str {
    match p {
        ResponsePayload::Status(_) => "status",
        ResponsePayload::Start(_) => "start",
        ResponsePayload::OpResult(_) => "op",
        ResponsePayload::Simple(_) => "message",
        ResponsePayload::None => "empty",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mc_types::server::state::ServerState;
    use mc_types::tcp::schemas::{Op, StartData};

    #[test]
    fn payload_kind_names_every_variant() {
        let op = Op {
            player: "Steve".into(),
            op: true,
        };
        assert_eq!(payload_kind(&ResponsePayload::OpResult(op)), "op");
        let status = ResponsePayload::Status(ServerState::Running);
        assert_eq!(payload_kind(&status), "status");
        let start = ResponsePayload::Start(StartData {
            version: "1".into(),
            address: "a:1".into(),
        });
        assert_eq!(payload_kind(&start), "start");
        assert_eq!(
            payload_kind(&ResponsePayload::Simple("x".into())),
            "message"
        );
        assert_eq!(payload_kind(&ResponsePayload::None), "empty");
    }
}
