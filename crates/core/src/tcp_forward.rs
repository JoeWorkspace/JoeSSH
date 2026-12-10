//! Real TCP port-forwarding engine.
//!
//! [`TcpForwarder`] binds a local listener and, for every accepted client,
//! opens a TCP connection to a target address and copies bytes in both
//! directions until either side closes. This is the transport used by local
//! port forwards; the SSH-channel bridge (Foundation 5) swaps the target dial
//! for a `direct-tcpip` channel while reusing the same accept/copy loop shape.

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinSet;

/// Upper bound on concurrently proxied connections for a single forward.
///
/// Without a cap, each accepted client costs a task plus two socket buffers and
/// an outbound dial, so a fast local connection loop can drive the process into
/// memory exhaustion — and, for an SSH-backed forward, into exhausting the
/// remote `MaxSessions` budget. 256 is well above any interactive or
/// port-forwarding workload this app drives and far below where the process
/// runs out of descriptors.
pub const MAX_CONCURRENT_FORWARD_CONNECTIONS: usize = 256;

/// A running forwarder. Dropping or calling [`TcpForwardHandle::shutdown`]
/// stops accepting new connections and cancels in-flight copies and dials.
#[derive(Debug)]
pub struct TcpForwardHandle {
    bound_addr: SocketAddr,
    accepted: Arc<AtomicU64>,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

impl TcpForwardHandle {
    /// The address the listener actually bound to (resolves an ephemeral
    /// port 0 to the concrete OS-assigned port).
    pub fn bound_addr(&self) -> SocketAddr {
        self.bound_addr
    }

    /// Number of client connections accepted so far.
    pub fn accepted_count(&self) -> u64 {
        self.accepted.load(Ordering::SeqCst)
    }

    /// Signal the accept loop and its active connections to stop. Idempotent.
    pub fn shutdown(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for TcpForwardHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Bind `bind_addr` and forward every accepted connection to `target_addr`
/// over a plain TCP connection. Thin wrapper over [`spawn_forward_with_dialer`].
pub async fn spawn_tcp_forward(
    bind_addr: &str,
    target_addr: String,
) -> io::Result<TcpForwardHandle> {
    spawn_forward_with_dialer(bind_addr, move |_peer| {
        let target_addr = target_addr.clone();
        async move { TcpStream::connect(&target_addr).await }
    })
    .await
}

/// Bind `bind_addr` and forward every accepted connection to whatever stream
/// `dial` produces for the accepted peer. The dialer lets callers tunnel the
/// target side over anything that is `AsyncRead + AsyncWrite` — a plain
/// [`TcpStream`] for local TCP, or an SSH `direct-tcpip` channel stream for a
/// real `ssh -L` forward.
pub async fn spawn_forward_with_dialer<D, F, S>(
    bind_addr: &str,
    dial: D,
) -> io::Result<TcpForwardHandle>
where
    D: Fn(SocketAddr) -> F + Send + Sync + 'static,
    F: Future<Output = io::Result<S>> + Send + 'static,
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    spawn_forward_with_dialer_limited(bind_addr, dial, MAX_CONCURRENT_FORWARD_CONNECTIONS).await
}

/// [`spawn_forward_with_dialer`] with an explicit concurrency cap.
///
/// The cap is a parameter so tests can exercise the shedding path with a
/// handful of connections instead of 256.
async fn spawn_forward_with_dialer_limited<D, F, S>(
    bind_addr: &str,
    dial: D,
    max_connections: usize,
) -> io::Result<TcpForwardHandle>
where
    D: Fn(SocketAddr) -> F + Send + Sync + 'static,
    F: Future<Output = io::Result<S>> + Send + 'static,
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let listener = TcpListener::bind(bind_addr).await?;
    let bound_addr = listener.local_addr()?;
    let accepted = Arc::new(AtomicU64::new(0));
    let (shutdown_tx, mut shutdown_rx) = oneshot::channel();
    let dial = Arc::new(dial);

    let accept_accepted = Arc::clone(&accepted);
    tokio::spawn(async move {
        let mut connections = JoinSet::new();
        loop {
            tokio::select! {
                biased;
                _ = &mut shutdown_rx => break,
                Some(_) = connections.join_next(), if !connections.is_empty() => {},
                accepted_conn = listener.accept() => {
                    let (inbound, peer) = match accepted_conn {
                        Ok(accepted) => accepted,
                        // A per-connection accept error (ECONNABORTED, EMFILE,
                        // a transient RST during the handshake) says nothing
                        // about the listener. Ending the loop here would leave
                        // the forward bound and advertised while silently
                        // refusing every later client, so back off briefly and
                        // keep serving.
                        Err(error) => {
                            if is_fatal_accept_error(&error) {
                                break;
                            }
                            tokio::time::sleep(ACCEPT_BACKOFF).await;
                            continue;
                        }
                    };

                    // Shed load above the cap rather than queueing without
                    // bound: a dropped connection is visible to the client as a
                    // closed socket, while an unbounded backlog shows up as the
                    // process running out of memory or descriptors.
                    if connections.len() >= max_connections {
                        drop(inbound);
                        continue;
                    }

                    accept_accepted.fetch_add(1, Ordering::SeqCst);
                    let dial = Arc::clone(&dial);
                    connections.spawn(async move {
                        if let Ok(outbound) = dial(peer).await {
                            let _ = proxy(inbound, outbound).await;
                        }
                    });
                }
            }
        }
        // Dropping the task set aborts pending target dials and active proxies,
        // releasing their sockets and any retained SSH session handles.
    });

    Ok(TcpForwardHandle {
        bound_addr,
        accepted,
        shutdown_tx: Some(shutdown_tx),
    })
}

/// How long the accept loop pauses after a recoverable accept error.
const ACCEPT_BACKOFF: std::time::Duration = std::time::Duration::from_millis(50);

/// True only for accept errors that prove the listener itself is unusable.
///
/// The check is deliberately an allowlist of fatal kinds rather than a denylist
/// of recoverable ones. `ECONNABORTED`, `EMFILE`, `ENFILE`, `ENOBUFS` and a
/// handshake reset are all conditions on a single pending connection, and Rust
/// folds several of them into `ErrorKind::Other` — so anything not positively
/// identified here is treated as recoverable, which is the direction that
/// cannot silently retire a healthy forward.
fn is_fatal_accept_error(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::InvalidInput | io::ErrorKind::AddrNotAvailable
    )
}

/// Copy bytes bidirectionally between the inbound client and the target stream
/// until both halves close.
async fn proxy<S>(mut inbound: TcpStream, mut outbound: S) -> io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (mut ri, mut wi) = inbound.split();
    let (mut ro, mut wo) = tokio::io::split(&mut outbound);

    let client_to_target = async {
        copy_half(&mut ri, &mut wo).await?;
        wo.shutdown().await
    };
    let target_to_client = async {
        copy_half(&mut ro, &mut wi).await?;
        wi.shutdown().await
    };

    tokio::try_join!(client_to_target, target_to_client)?;
    Ok(())
}

async fn copy_half<R, W>(reader: &mut R, writer: &mut W) -> io::Result<()>
where
    R: AsyncReadExt + Unpin,
    W: AsyncWriteExt + Unpin,
{
    let mut buf = [0u8; 8 * 1024];
    loop {
        let n = reader.read(&mut buf).await?;
        if n == 0 {
            return Ok(());
        }
        writer.write_all(&buf[..n]).await?;
        writer.flush().await?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Start a loopback echo server; returns its bound address.
    async fn spawn_echo_server() -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let mut buf = [0u8; 1024];
                    loop {
                        match sock.read(&mut buf).await {
                            Ok(0) | Err(_) => break,
                            Ok(n) => {
                                if sock.write_all(&buf[..n]).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                });
            }
        });
        addr
    }

    #[tokio::test]
    async fn forwards_bytes_round_trip_through_loopback() {
        let echo = spawn_echo_server().await;
        let handle = spawn_tcp_forward("127.0.0.1:0", echo.to_string())
            .await
            .unwrap();
        let forward_addr = handle.bound_addr();

        // Connect to the forwarder (not the echo server directly).
        let mut client = TcpStream::connect(forward_addr).await.unwrap();
        client.write_all(b"hello forward").await.unwrap();
        client.flush().await.unwrap();

        let mut buf = [0u8; 13];
        client.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"hello forward");
        assert_eq!(handle.accepted_count(), 1);
    }

    #[tokio::test]
    async fn binds_ephemeral_port_and_reports_it() {
        let handle = spawn_tcp_forward("127.0.0.1:0", "127.0.0.1:9".to_string())
            .await
            .unwrap();
        assert!(handle.bound_addr().port() != 0);
        assert!(handle.bound_addr().ip().is_loopback());
    }

    #[tokio::test]
    async fn shutdown_stops_accepting_new_connections() {
        let echo = spawn_echo_server().await;
        let mut handle = spawn_tcp_forward("127.0.0.1:0", echo.to_string())
            .await
            .unwrap();
        let addr = handle.bound_addr();
        handle.shutdown();

        // Give the accept loop a tick to observe the shutdown signal.
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        // A fresh connection either fails to connect or is immediately closed
        // (never echoes), so a write+read returns 0 bytes / errors.
        if let Ok(mut client) = TcpStream::connect(addr).await {
            let _ = client.write_all(b"after shutdown").await;
            let mut buf = [0u8; 16];
            let read =
                tokio::time::timeout(std::time::Duration::from_millis(300), client.read(&mut buf))
                    .await;
            if let Ok(Ok(n)) = read {
                assert_eq!(n, 0, "no bytes should be echoed after shutdown");
            }
        }
    }

    async fn assert_stopped_forward_closes_active_connection(drop_handle: bool) {
        let echo = spawn_echo_server().await;
        let mut handle = spawn_tcp_forward("127.0.0.1:0", echo.to_string())
            .await
            .unwrap();
        let mut client = TcpStream::connect(handle.bound_addr()).await.unwrap();
        client.write_all(b"before stop").await.unwrap();
        let mut echoed = [0_u8; 11];
        client.read_exact(&mut echoed).await.unwrap();
        assert_eq!(&echoed, b"before stop");

        if drop_handle {
            drop(handle);
        } else {
            handle.shutdown();
        }

        let mut buffer = [0_u8; 1];
        let read =
            tokio::time::timeout(std::time::Duration::from_secs(2), client.read(&mut buffer))
                .await
                .expect("stopping a forward must close already connected clients");
        assert!(matches!(read, Ok(0) | Err(_)));
    }

    #[tokio::test]
    async fn shutdown_closes_active_connections() {
        assert_stopped_forward_closes_active_connection(false).await;
    }

    #[tokio::test]
    async fn dropping_handle_closes_active_connections() {
        assert_stopped_forward_closes_active_connection(true).await;
    }

    #[tokio::test]
    async fn shutdown_cancels_pending_dials() {
        struct NotifyOnDrop(tokio::sync::mpsc::UnboundedSender<()>);

        impl Drop for NotifyOnDrop {
            fn drop(&mut self) {
                let _ = self.0.send(());
            }
        }

        let (events, mut received) = tokio::sync::mpsc::unbounded_channel();
        let mut handle = spawn_forward_with_dialer("127.0.0.1:0", move |_peer| {
            let events = events.clone();
            async move {
                let _notify = NotifyOnDrop(events.clone());
                events.send(()).unwrap();
                std::future::pending::<io::Result<TcpStream>>().await
            }
        })
        .await
        .unwrap();
        let _client = TcpStream::connect(handle.bound_addr()).await.unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(2), received.recv())
            .await
            .expect("forward should start dialing")
            .unwrap();

        handle.shutdown();

        tokio::time::timeout(std::time::Duration::from_secs(2), received.recv())
            .await
            .expect("stopping a forward must cancel a pending target connection")
            .unwrap();
    }

    #[tokio::test]
    async fn connections_over_the_cap_are_shed_not_queued() {
        // A dialer that never completes holds each accepted connection in the
        // task set, so the cap is what stops the set from growing without
        // bound. The third connection must be closed rather than admitted.
        let (dial_started, mut dials) = tokio::sync::mpsc::unbounded_channel();
        let handle = spawn_forward_with_dialer_limited(
            "127.0.0.1:0",
            move |_peer| {
                let dial_started = dial_started.clone();
                async move {
                    dial_started.send(()).unwrap();
                    std::future::pending::<io::Result<TcpStream>>().await
                }
            },
            2,
        )
        .await
        .unwrap();
        let addr = handle.bound_addr();

        let first = TcpStream::connect(addr).await.unwrap();
        dials.recv().await.expect("first dial should start");
        let second = TcpStream::connect(addr).await.unwrap();
        dials.recv().await.expect("second dial should start");

        // Both slots are occupied, so this client is accepted by the OS and
        // immediately dropped by the forwarder: no third dial, and the socket
        // reads EOF.
        let mut third = TcpStream::connect(addr).await.unwrap();
        let mut buffer = [0_u8; 1];
        let read = tokio::time::timeout(std::time::Duration::from_secs(2), third.read(&mut buffer))
            .await
            .expect("a shed connection must be closed rather than held open");
        assert!(matches!(read, Ok(0) | Err(_)));

        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(200), dials.recv())
                .await
                .is_err(),
            "the capped forward must not start a dial for a shed connection"
        );

        drop(first);
        drop(second);
        drop(handle);
    }

    #[test]
    fn accept_error_classification_keeps_recoverable_errors_non_fatal() {
        // Connection-level conditions must not retire the listener.
        for kind in [
            io::ErrorKind::ConnectionAborted,
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::OutOfMemory,
            io::ErrorKind::Other,
            io::ErrorKind::WouldBlock,
        ] {
            assert!(
                !is_fatal_accept_error(&io::Error::new(kind, "transient")),
                "{kind:?} must be treated as recoverable"
            );
        }

        // A listener that lost its address cannot be served any further.
        assert!(is_fatal_accept_error(&io::Error::new(
            io::ErrorKind::AddrNotAvailable,
            "listener gone"
        )));
    }
}
