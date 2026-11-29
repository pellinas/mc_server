use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Op {
    pub player: String,
    pub op: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StartData {
    pub version: String,
    /// `[server] public_address` del daemon, si está configurada. Se muestra tal cual.
    #[serde(default)]
    pub public_address: Option<String>,
    /// Puerto de Minecraft (`server.healthcheck_port` del daemon).
    pub minecraft_port: u16,
}
