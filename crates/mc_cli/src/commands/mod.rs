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
            public_address: None,
            minecraft_port: 25565,
        });
        assert_eq!(payload_kind(&start), "start");
        assert_eq!(
            payload_kind(&ResponsePayload::Simple("x".into())),
            "message"
        );
        assert_eq!(payload_kind(&ResponsePayload::None), "empty");
    }

    #[test]
    fn start_payload_roundtrip() {
        use mc_types::tcp::protocol::TcpResponse;
        for public_address in [Some("mc.example.com".to_string()), None] {
            let resp = TcpResponse::ok_with(ResponsePayload::Start(StartData {
                version: "1.21".into(),
                public_address: public_address.clone(),
                minecraft_port: 25570,
            }));
            let json = serde_json::to_string(&resp).expect("serialize");
            let back: TcpResponse = serde_json::from_str(&json).expect("deserialize");
            match back.data {
                ResponsePayload::Start(s) => {
                    assert_eq!(s.version, "1.21");
                    assert_eq!(s.public_address, public_address);
                    assert_eq!(s.minecraft_port, 25570);
                }
                other => panic!("expected Start, got {}", payload_kind(&other)),
            }
        }
    }
}
