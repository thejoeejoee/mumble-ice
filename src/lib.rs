//! A client for the Ice admin API of a [Mumble](https://www.mumble.info) server (`MumbleServer.ice`),
//! in Rust, with no ZeroC libraries: it speaks the Ice protocol 1.0 with the encoding 1.1 itself,
//! over one TCP connection, async on tokio.
//!
//! ```no_run
//! # async fn demo() -> Result<(), mumble_ice::Error> {
//! use mumble_ice::{Meta, Registration};
//!
//! let meta = Meta::connect("127.0.0.1:6502", Some("the icesecretwrite")).await?;
//! let server = meta.default_server().await?; // or meta.server(id)
//! let id = server
//!     .register_user(&Registration::new().name("Josef Kolář").password("…").email("josef@example.org"))
//!     .await?;
//! let reg = server.registration(id).await?;
//! assert_eq!(reg.get(mumble_ice::UserInfo::Name), Some("Josef Kolář"));
//! for (id, name) in server.registered_users("").await? {
//!     println!("{id} {name}");
//! }
//! # Ok(()) }
//! ```
//!
//! The server needs Ice on (mumble-server.ini: `ice="tcp -h 127.0.0.1 -p 6502"`) and, for anything
//! but reading, `icesecretwrite`, which goes along with every call.
//!
//! Covered so far: [`Meta`] (version, servers), and of [`Server`] the accounts, the users, the
//! channels and kicking. Not yet: callbacks (`addCallback`, `setAuthenticator`), ACLs, bans, the
//! channel tree. The data types follow `MumbleServer.ice` of Mumble 1.5 and 1.6 (the same there).

mod conn;
mod error;
mod types;
pub mod wire;

use std::collections::BTreeMap;
use std::time::Duration;

use tokio::net::ToSocketAddrs;

pub use conn::Connection;
pub use error::{Error, MumbleException};
pub use types::{Channel, Registration, User, UserInfo, Version};
use wire::{Identity, Mode, Reader, Writer};

/// A result of this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// How long a call may take by default.
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// The server process (`MumbleServer::Meta`).
#[derive(Clone)]
pub struct Meta {
    conn: Connection,
    id: Identity,
}

impl Meta {
    /// Connects to `addr` (Ice's `tcp -h <host> -p <port>`), with the secret for every call.
    pub async fn connect(addr: impl ToSocketAddrs, secret: Option<&str>) -> Result<Self> {
        Self::connect_with(addr, secret, TIMEOUT).await
    }

    pub async fn connect_with(addr: impl ToSocketAddrs, secret: Option<&str>, timeout: Duration) -> Result<Self> {
        Ok(Self {
            conn: Connection::connect(addr, secret, timeout).await?,
            id: Identity::new("", "Meta"),
        })
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    async fn call(&self, op: &str, mode: Mode, params: &[u8]) -> Result<Vec<u8>> {
        self.conn.call(&self.id, op, mode, params).await
    }

    pub async fn version(&self) -> Result<Version> {
        let out = self.call("getVersion", Mode::Idempotent, &[]).await?;
        let mut r = Reader::new(&out);
        Ok(Version {
            major: r.int()?,
            minor: r.int()?,
            patch: r.int()?,
            text: r.string()?,
        })
    }

    /// Seconds since the server process started.
    pub async fn uptime(&self) -> Result<i32> {
        Reader::new(&self.call("getUptime", Mode::Idempotent, &[]).await?).int()
    }

    /// Virtual server `id`; [`Error::Mumble`] with `InvalidServer` if there is none.
    pub async fn server(&self, id: i32) -> Result<Server> {
        let mut w = Writer::new();
        w.int(id);
        let out = self.call("getServer", Mode::Idempotent, &w.buf).await?;
        match Reader::new(&out).proxy()? {
            Some(identity) => Ok(Server {
                conn: self.conn.clone(),
                id: identity,
            }),
            None => Err(Error::Mumble(
                MumbleException::InvalidServer,
                format!("no virtual server {id}"),
            )),
        }
    }

    /// The running virtual server with the lowest id: the one a default install has, whose id is
    /// 1 up to Mumble 1.5 and 0 from 1.6. [`Error::Mumble`] with `InvalidServer` if none runs.
    pub async fn default_server(&self) -> Result<Server> {
        self.booted_servers()
            .await?
            .into_iter()
            .min_by_key(|s| s.id.name.parse::<i64>().unwrap_or(i64::MAX))
            .ok_or_else(|| Error::Mumble(MumbleException::InvalidServer, "no virtual server runs".into()))
    }

    /// The servers that are running.
    pub async fn booted_servers(&self) -> Result<Vec<Server>> {
        self.servers("getBootedServers").await
    }

    /// Every server, running or not.
    pub async fn all_servers(&self) -> Result<Vec<Server>> {
        self.servers("getAllServers").await
    }

    async fn servers(&self, op: &str) -> Result<Vec<Server>> {
        let out = self.call(op, Mode::Idempotent, &[]).await?;
        let ids = Reader::new(&out).seq(2, |r| r.proxy())?;
        Ok(ids
            .into_iter()
            .flatten()
            .map(|id| Server {
                conn: self.conn.clone(),
                id,
            })
            .collect())
    }

    /// The Slice the server was built with (`MumbleServer.ice`), to tell versions apart.
    pub async fn slice(&self) -> Result<String> {
        Reader::new(&self.call("getSlice", Mode::Idempotent, &[]).await?).string()
    }
}

/// A virtual server (`MumbleServer::Server`).
#[derive(Clone)]
pub struct Server {
    conn: Connection,
    id: Identity,
}

impl Server {
    /// The Ice identity (`s/1` for server 1).
    pub fn identity(&self) -> &Identity {
        &self.id
    }

    async fn call(&self, op: &str, mode: Mode, params: &[u8]) -> Result<Vec<u8>> {
        self.conn.call(&self.id, op, mode, params).await
    }

    async fn call_with(&self, op: &str, mode: Mode, params: impl FnOnce(&mut Writer)) -> Result<Vec<u8>> {
        let mut w = Writer::new();
        params(&mut w);
        self.call(op, mode, &w.buf).await
    }

    pub async fn id(&self) -> Result<i32> {
        Reader::new(&self.call("id", Mode::Idempotent, &[]).await?).int()
    }

    pub async fn is_running(&self) -> Result<bool> {
        Reader::new(&self.call("isRunning", Mode::Idempotent, &[]).await?).bool()
    }

    /// Registers an account; returns its id. Needs at least a name; with a password it can log in
    /// from any device, with a certificate hash only from that one.
    pub async fn register_user(&self, info: &Registration) -> Result<i32> {
        let out = self.call_with("registerUser", Mode::Normal, |w| info.write(w)).await?;
        Reader::new(&out).int()
    }

    pub async fn unregister_user(&self, user_id: i32) -> Result<()> {
        self.call_with("unregisterUser", Mode::Normal, |w| {
            w.int(user_id);
        })
        .await?;
        Ok(())
    }

    /// Changes the given fields of an account (the others stay).
    pub async fn update_registration(&self, user_id: i32, info: &Registration) -> Result<()> {
        self.call_with("updateRegistration", Mode::Idempotent, |w| {
            w.int(user_id);
            info.write(w);
        })
        .await?;
        Ok(())
    }

    /// An account's fields (the password reads back empty).
    pub async fn registration(&self, user_id: i32) -> Result<Registration> {
        let out = self
            .call_with("getRegistration", Mode::Idempotent, |w| {
                w.int(user_id);
            })
            .await?;
        Registration::read(&mut Reader::new(&out))
    }

    /// Accounts whose name matches `filter`, by id: "" for all, else an SQL `LIKE` pattern as the
    /// server uses it (`%` any run, `_` one character; `Jos%` starts with Jos), case-insensitive for
    /// ASCII letters only (`KOLÁŘ` doesn't match `Kolář`).
    pub async fn registered_users(&self, filter: &str) -> Result<BTreeMap<i32, String>> {
        let out = self
            .call_with("getRegisteredUsers", Mode::Idempotent, |w| {
                w.string(filter);
            })
            .await?;
        Ok(Reader::new(&out)
            .dict(2, |r| Ok((r.int()?, r.string()?)))?
            .into_iter()
            .collect())
    }

    /// The account with exactly this name, compared as Mumble does at login (case-insensitively,
    /// for any script). Lists every account: the server's own filter is ASCII-only.
    pub async fn user_id(&self, name: &str) -> Result<Option<i32>> {
        let wanted = name.to_lowercase();
        Ok(self
            .registered_users("")
            .await?
            .into_iter()
            .find(|(_, n)| n.to_lowercase() == wanted)
            .map(|(id, _)| id))
    }

    /// The account id `name` and `password` log in as: -1 wrong password, -2 no such account.
    pub async fn verify_password(&self, name: &str, password: &str) -> Result<i32> {
        let out = self
            .call_with("verifyPassword", Mode::Idempotent, |w| {
                w.string(name).string(password);
            })
            .await?;
        Reader::new(&out).int()
    }

    /// Who is connected, by session.
    pub async fn users(&self) -> Result<BTreeMap<i32, User>> {
        let out = self.call("getUsers", Mode::Idempotent, &[]).await?;
        Ok(Reader::new(&out)
            .dict(8, |r| Ok((r.int()?, User::read(r)?)))?
            .into_iter()
            .collect())
    }

    /// The channels, by id.
    pub async fn channels(&self) -> Result<BTreeMap<i32, Channel>> {
        let out = self.call("getChannels", Mode::Idempotent, &[]).await?;
        Ok(Reader::new(&out)
            .dict(8, |r| Ok((r.int()?, Channel::read(r)?)))?
            .into_iter()
            .collect())
    }

    /// Disconnects a session with a reason the user sees.
    pub async fn kick_user(&self, session: i32, reason: &str) -> Result<()> {
        self.call_with("kickUser", Mode::Normal, |w| {
            w.int(session).string(reason);
        })
        .await?;
        Ok(())
    }

    /// Seconds the virtual server has been running.
    pub async fn uptime(&self) -> Result<i32> {
        Reader::new(&self.call("getUptime", Mode::Idempotent, &[]).await?).int()
    }
}
