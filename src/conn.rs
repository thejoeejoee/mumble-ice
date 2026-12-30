//! One TCP connection to an Ice endpoint, two-way requests in turn (a call waits for its reply).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, ToSocketAddrs};
use tokio::sync::Mutex;
use tokio::time::timeout;

use crate::Error;
use crate::wire::{self, CLOSE_CONNECTION, HEADER_LEN, Identity, Mode, REPLY, Reply, VALIDATE_CONNECTION};

struct Inner {
    stream: TcpStream,
    next_id: i32,
}

/// A connection, shared by [`crate::Meta`] and the [`crate::Server`]s got from it. Calls are
/// serialised; it is cheap to clone.
#[derive(Clone)]
pub struct Connection {
    inner: Arc<Mutex<Inner>>,
    context: Arc<BTreeMap<String, String>>,
    timeout: Duration,
}

impl Connection {
    /// Connects and waits for the server's ValidateConnection message.
    pub async fn connect(
        addr: impl ToSocketAddrs,
        secret: Option<&str>,
        call_timeout: Duration,
    ) -> Result<Self, Error> {
        let mut stream = timeout(call_timeout, TcpStream::connect(addr))
            .await
            .map_err(|_| Error::Timeout)??;
        stream.set_nodelay(true)?;
        let (kind, len) = timeout(call_timeout, read_header(&mut stream))
            .await
            .map_err(|_| Error::Timeout)??;
        if kind != VALIDATE_CONNECTION || len != 0 {
            return Err(Error::Protocol(format!(
                "expected ValidateConnection, got message type {kind}"
            )));
        }
        let mut context = BTreeMap::new();
        if let Some(s) = secret {
            // Mumble's servers read the secret from the request context
            context.insert("secret".to_string(), s.to_string());
        }
        Ok(Self {
            inner: Arc::new(Mutex::new(Inner { stream, next_id: 1 })),
            context: Arc::new(context),
            timeout: call_timeout,
        })
    }

    /// Invokes `operation` on `target`; returns the encoded result (Reply::Ok's payload).
    pub async fn call(&self, target: &Identity, operation: &str, mode: Mode, params: &[u8]) -> Result<Vec<u8>, Error> {
        let mut inner = self.inner.lock().await;
        let id = inner.next_id;
        inner.next_id = inner.next_id.checked_add(1).unwrap_or(1);
        let msg = wire::request(id, target, operation, mode, &self.context, params);
        let result = timeout(self.timeout, async {
            inner.stream.write_all(&msg).await?;
            loop {
                let (kind, len) = read_header(&mut inner.stream).await?;
                let mut body = vec![0; len];
                inner.stream.read_exact(&mut body).await?;
                match kind {
                    REPLY => {
                        let (rid, reply) = wire::reply(&body)?;
                        if rid != id {
                            // an answer to a request whose call timed out: not ours
                            continue;
                        }
                        return match reply {
                            Reply::Ok(payload) => Ok(payload.to_vec()),
                            Reply::UserException(type_id) => Err(Error::from_type_id(&type_id)),
                            Reply::ObjectNotExist(w) => Err(Error::ObjectNotExist(w)),
                            Reply::FacetNotExist(w) | Reply::OperationNotExist(w) => Err(Error::OperationNotExist(w)),
                            Reply::Unknown(text) => Err(Error::Unknown(text)),
                        };
                    }
                    VALIDATE_CONNECTION => continue,
                    CLOSE_CONNECTION => return Err(Error::Closed),
                    k => return Err(Error::Protocol(format!("unexpected message type {k}"))),
                }
            }
        })
        .await;
        result.map_err(|_| Error::Timeout)?
    }

    /// Closes the connection the way Ice does (a CloseConnection message).
    pub async fn close(&self) -> Result<(), Error> {
        let mut inner = self.inner.lock().await;
        inner.stream.write_all(&wire::header(CLOSE_CONNECTION, 0)).await?;
        inner.stream.shutdown().await?;
        Ok(())
    }
}

async fn read_header(s: &mut TcpStream) -> Result<(u8, usize), Error> {
    let mut h = [0u8; HEADER_LEN];
    match s.read_exact(&mut h).await {
        Ok(_) => wire::message_len(&h),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Err(Error::Closed),
        Err(e) => Err(e.into()),
    }
}
