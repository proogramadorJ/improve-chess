//! Cliente HTTP mínimo, atrás de um trait para os testes não usarem a rede.

use std::{sync::Arc, time::Duration};

use crate::ImportError;

/// Resposta HTTP já lida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

/// Faz requisições `GET`. Erros de status (404, 429...) não são `Err`: vêm em
/// [`HttpResponse::status`] para cada fonte interpretá-los.
pub trait HttpClient: Send + Sync {
    fn get(&self, url: &str) -> Result<HttpResponse, ImportError>;
}

/// Tamanho máximo aceito de uma resposta (um mês de partidas de um jogador
/// muito ativo passa de 10 MB).
const MAX_BODY: u64 = 64 * 1024 * 1024;

/// Cliente real, com `ureq` + `rustls` (`ring`), sem dependências do sistema.
#[derive(Debug)]
pub struct UreqClient {
    agent: ureq::Agent,
}

impl UreqClient {
    pub fn new() -> Self {
        // `ring` compila sem CMake/NASM nas três plataformas (o `aws-lc-rs`, não).
        // A depreciação é só pela falta de troca de chaves pós-quântica, que
        // não importa para baixar partidas públicas.
        #[expect(
            deprecated,
            reason = "ring: sem pós-quântico, mas sem dependências de build"
        )]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .root_certs(ureq::tls::RootCerts::WebPki)
            .unversioned_rustls_crypto_provider(provider)
            .build();
        let agent = ureq::Agent::config_builder()
            .tls_config(tls)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(60)))
            .user_agent(concat!("improve-chess/", env!("CARGO_PKG_VERSION")))
            .build()
            .new_agent();
        Self { agent }
    }
}

impl Default for UreqClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpClient for UreqClient {
    fn get(&self, url: &str) -> Result<HttpResponse, ImportError> {
        tracing::debug!(target: "http", "GET {url}");
        let mut response = self
            .agent
            .get(url)
            .call()
            .map_err(|e| ImportError::Network(e.to_string()))?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_string()
            .map_err(|e| ImportError::Network(e.to_string()))?;
        tracing::debug!(target: "http", "{status} ({} bytes)", body.len());
        Ok(HttpResponse { status, body })
    }
}
