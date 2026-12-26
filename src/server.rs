use std::time::Duration;

use crate::Error;

use sawe::salvo;
use sawe::tokio;
use salvo::catcher::Catcher;
use salvo::prelude::*;
use salvo::http::header::{self, HeaderValue};



pub async fn run(router: Router, catcher: Catcher, addr: String, dev_tls: &str) -> Result<(), Error> {

    if cfg!(debug_assertions) {
        let cert = format!("{dev_tls}/certs.pem");
        let key = format!("{dev_tls}/key.pem");
        sawe::WebServer::new(router, catcher, None, &addr, cert, key, None)?.run().await?;
        return Ok(());
    }

    let acceptor = TcpListener::new(addr).try_bind().await?;
    let server = Server::new(acceptor);
    let handle = server.handle();

    tokio::spawn(async move {
        shutdown_signal().await;
        handle.stop_graceful(Duration::from_secs(10));
    });

    server.serve(Service::new(router).catcher(catcher)).await;

    Ok(())

}



async fn shutdown_signal() {

    let ctrl_c = async {
        tokio::signal::ctrl_c().await.expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("failed to install signal handler").recv().await;
    };

    #[cfg(windows)]
    let terminate = async {
        tokio::signal::windows::ctrl_c().expect("failed to install signal handler").recv().await;
    };

    tokio::select! {
        _ = ctrl_c => tracing::info!("ctrl_c signal received"),
        _ = terminate => tracing::info!("terminate signal received"),
    }

}



#[handler]
pub async fn keep_host(req: &mut Request) {
    if !req.headers().contains_key(header::HOST)
        && let Some(authority) = req.uri().authority()
        && let Ok(host) = HeaderValue::from_str(authority.as_str())
    {
        req.headers_mut().insert(header::HOST, host);
    }
}



#[cfg(test)]
mod tests {

    use super::*;

    use salvo::test::{ResponseExt, TestClient};

    #[handler]
    async fn host(req: &mut Request) -> String {
        req.headers().get(header::HOST).and_then(|value| value.to_str().ok()).unwrap_or_default().to_string()
    }

    #[test]
    fn keeps_the_domain_of_http2_requests() {
        sawe::tokio::runtime::Runtime::new().unwrap().block_on(async {
            let service = Service::new(Router::with_hoop(keep_host).push(Router::with_path("page").get(host)));
            let body = TestClient::get("http://vemox.de/page").send(&service).await.take_string().await.unwrap();
            assert_eq!(body, "vemox.de");
        });
    }

}
