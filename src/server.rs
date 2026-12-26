use std::time::Duration;

use crate::Error;

use sawe::salvo;
use sawe::tokio;
use salvo::catcher::Catcher;
use salvo::prelude::*;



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
