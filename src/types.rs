//! The data types of `MumbleServer.ice` (Mumble 1.5) that the API reads and writes.

use std::collections::BTreeMap;

use crate::Error;
use crate::wire::{Reader, Writer};

/// A field of a registration (`MumbleServer::UserInfo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UserInfo {
    Name = 0,
    Email = 1,
    Comment = 2,
    /// the SHA-1 of the certificate the account is bound to, hex
    Hash = 3,
    /// write only: the server stores a hash
    Password = 4,
    LastActive = 5,
    KdfIterations = 6,
}

impl UserInfo {
    fn from_value(v: u32) -> Option<Self> {
        Some(match v {
            0 => Self::Name,
            1 => Self::Email,
            2 => Self::Comment,
            3 => Self::Hash,
            4 => Self::Password,
            5 => Self::LastActive,
            6 => Self::KdfIterations,
            _ => return None,
        })
    }
}

/// A registration's fields (`MumbleServer::UserInfoMap`). Build one with [`Registration::new`] and
/// the setters; read one with [`Registration::get`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registration(pub BTreeMap<UserInfo, String>);

impl Registration {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.0.insert(UserInfo::Name, name.into());
        self
    }

    pub fn email(mut self, email: impl Into<String>) -> Self {
        self.0.insert(UserInfo::Email, email.into());
        self
    }

    pub fn comment(mut self, comment: impl Into<String>) -> Self {
        self.0.insert(UserInfo::Comment, comment.into());
        self
    }

    pub fn password(mut self, password: impl Into<String>) -> Self {
        self.0.insert(UserInfo::Password, password.into());
        self
    }

    /// Bind the account to a certificate (its SHA-1 as hex, as the server reports it).
    pub fn cert_hash(mut self, hash: impl Into<String>) -> Self {
        self.0.insert(UserInfo::Hash, hash.into());
        self
    }

    pub fn get(&self, field: UserInfo) -> Option<&str> {
        self.0.get(&field).map(String::as_str)
    }

    pub(crate) fn write(&self, w: &mut Writer) {
        w.size(self.0.len());
        for (k, v) in &self.0 {
            w.enumerator(*k as u32).string(v);
        }
    }

    pub(crate) fn read(r: &mut Reader) -> Result<Self, Error> {
        let pairs = r.dict(2, |r| Ok((r.enumerator()?, r.string()?)))?;
        // a field a newer server knows and this crate doesn't is skipped, not an error
        Ok(Self(
            pairs
                .into_iter()
                .filter_map(|(k, v)| UserInfo::from_value(k).map(|k| (k, v)))
                .collect(),
        ))
    }
}

/// A connected user (`MumbleServer::User`, as Mumble 1.5 declares it).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct User {
    pub session: i32,
    /// the registered account, -1 when unregistered
    pub user_id: i32,
    pub mute: bool,
    pub deaf: bool,
    pub suppress: bool,
    pub priority_speaker: bool,
    pub self_mute: bool,
    pub self_deaf: bool,
    pub recording: bool,
    pub channel: i32,
    pub name: String,
    pub online_secs: i32,
    pub bytes_per_sec: i32,
    pub version: i32,
    /// the version as 1.5 encodes it (major << 48 | minor << 32 | patch << 16)
    pub version2: i64,
    pub release: String,
    pub os: String,
    pub os_version: String,
    pub identity: String,
    pub context: String,
    pub comment: String,
    /// IPv6 (IPv4 mapped), 16 bytes
    pub address: Vec<u8>,
    pub tcp_only: bool,
    pub idle_secs: i32,
    pub udp_ping: f32,
    pub tcp_ping: f32,
}

impl User {
    pub(crate) fn read(r: &mut Reader) -> Result<Self, Error> {
        Ok(Self {
            session: r.int()?,
            user_id: r.int()?,
            mute: r.bool()?,
            deaf: r.bool()?,
            suppress: r.bool()?,
            priority_speaker: r.bool()?,
            self_mute: r.bool()?,
            self_deaf: r.bool()?,
            recording: r.bool()?,
            channel: r.int()?,
            name: r.string()?,
            online_secs: r.int()?,
            bytes_per_sec: r.int()?,
            version: r.int()?,
            version2: r.long()?,
            release: r.string()?,
            os: r.string()?,
            os_version: r.string()?,
            identity: r.string()?,
            context: r.string()?,
            comment: r.string()?,
            address: r.bytes()?,
            tcp_only: r.bool()?,
            idle_secs: r.int()?,
            udp_ping: r.float()?,
            tcp_ping: r.float()?,
        })
    }

    #[cfg(test)]
    pub(crate) fn write(&self, w: &mut Writer) {
        w.int(self.session).int(self.user_id);
        for b in [
            self.mute,
            self.deaf,
            self.suppress,
            self.priority_speaker,
            self.self_mute,
            self.self_deaf,
            self.recording,
        ] {
            w.bool(b);
        }
        w.int(self.channel)
            .string(&self.name)
            .int(self.online_secs)
            .int(self.bytes_per_sec);
        w.int(self.version).long(self.version2);
        for s in [
            &self.release,
            &self.os,
            &self.os_version,
            &self.identity,
            &self.context,
            &self.comment,
        ] {
            w.string(s);
        }
        w.bytes(&self.address)
            .bool(self.tcp_only)
            .int(self.idle_secs)
            .float(self.udp_ping)
            .float(self.tcp_ping);
    }
}

/// A channel (`MumbleServer::Channel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Channel {
    pub id: i32,
    pub name: String,
    /// -1 for the root
    pub parent: i32,
    pub links: Vec<i32>,
    pub description: String,
    pub temporary: bool,
    pub position: i32,
}

impl Channel {
    pub(crate) fn read(r: &mut Reader) -> Result<Self, Error> {
        Ok(Self {
            id: r.int()?,
            name: r.string()?,
            parent: r.int()?,
            links: r.ints()?,
            description: r.string()?,
            temporary: r.bool()?,
            position: r.int()?,
        })
    }

    #[cfg(test)]
    pub(crate) fn write(&self, w: &mut Writer) {
        w.int(self.id).string(&self.name).int(self.parent).ints(&self.links);
        w.string(&self.description).bool(self.temporary).int(self.position);
    }
}

/// The server's version (`Meta::getVersion`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: i32,
    pub minor: i32,
    pub patch: i32,
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_user_round_trips() {
        let u = User {
            session: 3,
            user_id: 7,
            self_mute: true,
            channel: 4,
            name: "Josef Kolář".into(),
            version2: (1 << 48) | (5 << 32) | (517 << 16),
            release: "1.5.517".into(),
            address: vec![0; 16],
            udp_ping: 12.5,
            ..Default::default()
        };
        let mut w = Writer::new();
        u.write(&mut w);
        let mut r = Reader::new(&w.buf);
        assert_eq!(User::read(&mut r).unwrap(), u);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn a_channel_round_trips() {
        let c = Channel {
            id: 2,
            name: "cam01".into(),
            parent: 1,
            links: vec![1],
            position: 3,
            ..Default::default()
        };
        let mut w = Writer::new();
        c.write(&mut w);
        assert_eq!(Channel::read(&mut Reader::new(&w.buf)).unwrap(), c);
    }

    #[test]
    fn registrations() {
        let reg = Registration::new().name("Josef").email("j@x.cz").password("pw");
        let mut w = Writer::new();
        reg.write(&mut w);
        // UserName = 0, UserEmail = 1, UserPassword = 4, each as a size, in key order
        assert_eq!(&w.buf[..3], &[3, 0, 5]);
        assert_eq!(Registration::read(&mut Reader::new(&w.buf)).unwrap(), reg);
        let mut newer = Writer::new();
        newer.size(2).enumerator(0).string("a").enumerator(42).string("future");
        assert_eq!(
            Registration::read(&mut Reader::new(&newer.buf)).unwrap(),
            Registration::new().name("a"),
            "an unknown field is skipped"
        );
    }
}
