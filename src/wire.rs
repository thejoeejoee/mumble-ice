//! The Ice protocol 1.0 with the encoding 1.1, as far as a Mumble server's admin API needs it:
//! messages (request, reply, validate connection, close connection), the basic types, sequences,
//! dictionaries, enums, proxies and user exceptions. No classes, no compression, no batching.
//!
//! References: ZeroC's "The Ice Protocol" and "Data Encoding" chapters of the Ice 3.7 manual.

use std::collections::BTreeMap;

use crate::Error;

/// `IceP`
pub const MAGIC: [u8; 4] = [0x49, 0x63, 0x65, 0x50];
pub const HEADER_LEN: usize = 14;

pub const REQUEST: u8 = 0;
pub const REPLY: u8 = 2;
pub const VALIDATE_CONNECTION: u8 = 3;
pub const CLOSE_CONNECTION: u8 = 4;

/// The encoding of the parameters we send and read (Ice 3.7's default).
pub const ENCODING: (u8, u8) = (1, 1);

/// How an operation is declared: an idempotent one must be invoked as such, and a normal one not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Normal = 0,
    Idempotent = 2,
}

/// The name of an Ice object: Mumble's Meta is `Meta`, server 1 is `s/1` (category `s`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Identity {
    pub name: String,
    pub category: String,
}

impl Identity {
    pub fn new(category: &str, name: &str) -> Self {
        Self {
            name: name.into(),
            category: category.into(),
        }
    }
}

/// Writes the encoding 1.1.
#[derive(Default)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn byte(&mut self, v: u8) -> &mut Self {
        self.buf.push(v);
        self
    }

    pub fn bool(&mut self, v: bool) -> &mut Self {
        self.byte(v as u8)
    }

    pub fn short(&mut self, v: i16) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn int(&mut self, v: i32) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn long(&mut self, v: i64) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn float(&mut self, v: f32) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// A size: one byte below 255, else 255 and an int.
    pub fn size(&mut self, n: usize) -> &mut Self {
        if n < 255 {
            self.byte(n as u8)
        } else {
            self.byte(255).int(n as i32)
        }
    }

    pub fn string(&mut self, s: &str) -> &mut Self {
        self.size(s.len());
        self.buf.extend_from_slice(s.as_bytes());
        self
    }

    pub fn bytes(&mut self, b: &[u8]) -> &mut Self {
        self.size(b.len());
        self.buf.extend_from_slice(b);
        self
    }

    pub fn ints(&mut self, v: &[i32]) -> &mut Self {
        self.size(v.len());
        for i in v {
            self.int(*i);
        }
        self
    }

    pub fn strings(&mut self, v: &[String]) -> &mut Self {
        self.size(v.len());
        for s in v {
            self.string(s);
        }
        self
    }

    /// An enumerator: in the encoding 1.1, its value as a size.
    pub fn enumerator(&mut self, v: u32) -> &mut Self {
        self.size(v as usize)
    }

    pub fn identity(&mut self, id: &Identity) -> &mut Self {
        self.string(&id.name).string(&id.category)
    }

    pub fn context(&mut self, ctx: &BTreeMap<String, String>) -> &mut Self {
        self.size(ctx.len());
        for (k, v) in ctx {
            self.string(k).string(v);
        }
        self
    }

    /// `params` wrapped in an encapsulation (size incl. its 6-byte header, then the encoding).
    pub fn encapsulation(&mut self, params: &[u8]) -> &mut Self {
        self.int((params.len() + 6) as i32).byte(ENCODING.0).byte(ENCODING.1);
        self.buf.extend_from_slice(params);
        self
    }
}

/// The 14-byte message header: magic, protocol 1.0, its encoding 1.0, type, no compression, size.
pub fn header(kind: u8, body_len: usize) -> [u8; HEADER_LEN] {
    let mut h = [0u8; HEADER_LEN];
    h[..4].copy_from_slice(&MAGIC);
    h[4..8].copy_from_slice(&[1, 0, 1, 0]);
    h[8] = kind;
    h[9] = 0;
    h[10..14].copy_from_slice(&((HEADER_LEN + body_len) as i32).to_le_bytes());
    h
}

/// A whole request message.
pub fn request(
    id: i32,
    target: &Identity,
    operation: &str,
    mode: Mode,
    context: &BTreeMap<String, String>,
    params: &[u8],
) -> Vec<u8> {
    let mut body = Writer::new();
    body.int(id)
        .identity(target)
        .size(0) // facet
        .string(operation)
        .byte(mode as u8)
        .context(context)
        .encapsulation(params);
    let mut out = header(REQUEST, body.buf.len()).to_vec();
    out.extend_from_slice(&body.buf);
    out
}

/// The size of a message from its header; errors on anything that isn't one.
pub fn message_len(h: &[u8; HEADER_LEN]) -> Result<(u8, usize), Error> {
    if h[..4] != MAGIC {
        return Err(Error::Protocol("not an Ice message (bad magic)".into()));
    }
    if h[4] != 1 {
        return Err(Error::Protocol(format!("Ice protocol {}.{}", h[4], h[5])));
    }
    if h[9] != 0 {
        return Err(Error::Protocol("compressed messages aren't supported".into()));
    }
    let size = i32::from_le_bytes([h[10], h[11], h[12], h[13]]);
    if size < HEADER_LEN as i32 {
        return Err(Error::Protocol(format!("message size {size}")));
    }
    Ok((h[8], size as usize - HEADER_LEN))
}

/// Reads the encoding 1.1.
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        if self.remaining() < n {
            return Err(Error::Protocol(format!(
                "message too short: {} more bytes needed at {}",
                n - self.remaining(),
                self.pos
            )));
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    pub fn byte(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }

    pub fn bool(&mut self) -> Result<bool, Error> {
        Ok(self.byte()? != 0)
    }

    pub fn short(&mut self) -> Result<i16, Error> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    pub fn int(&mut self) -> Result<i32, Error> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn long(&mut self) -> Result<i64, Error> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    pub fn float(&mut self) -> Result<f32, Error> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn size(&mut self) -> Result<usize, Error> {
        match self.byte()? {
            255 => {
                let n = self.int()?;
                usize::try_from(n).map_err(|_| Error::Protocol(format!("negative size {n}")))
            }
            n => Ok(n as usize),
        }
    }

    /// A size that must fit what's left (each element takes at least `min` bytes): a garbled size
    /// fails here instead of allocating gigabytes.
    fn count(&mut self, min: usize) -> Result<usize, Error> {
        let n = self.size()?;
        if n.saturating_mul(min.max(1)) > self.remaining() {
            return Err(Error::Protocol(format!("{n} elements don't fit the message")));
        }
        Ok(n)
    }

    pub fn string(&mut self) -> Result<String, Error> {
        let n = self.count(1)?;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| Error::Protocol("a string isn't UTF-8".into()))
    }

    pub fn bytes(&mut self) -> Result<Vec<u8>, Error> {
        let n = self.count(1)?;
        Ok(self.take(n)?.to_vec())
    }

    pub fn ints(&mut self) -> Result<Vec<i32>, Error> {
        let n = self.count(4)?;
        (0..n).map(|_| self.int()).collect()
    }

    pub fn strings(&mut self) -> Result<Vec<String>, Error> {
        let n = self.count(1)?;
        (0..n).map(|_| self.string()).collect()
    }

    pub fn enumerator(&mut self) -> Result<u32, Error> {
        Ok(self.size()? as u32)
    }

    /// A dictionary as (key, value) pairs, each pair at least `min` bytes long.
    pub fn dict<K, V>(
        &mut self,
        min: usize,
        mut item: impl FnMut(&mut Self) -> Result<(K, V), Error>,
    ) -> Result<Vec<(K, V)>, Error> {
        let n = self.count(min)?;
        (0..n).map(|_| item(self)).collect()
    }

    /// A sequence, each element at least `min` bytes long.
    pub fn seq<T>(&mut self, min: usize, mut item: impl FnMut(&mut Self) -> Result<T, Error>) -> Result<Vec<T>, Error> {
        let n = self.count(min)?;
        (0..n).map(|_| item(self)).collect()
    }

    pub fn identity(&mut self) -> Result<Identity, Error> {
        Ok(Identity {
            name: self.string()?,
            category: self.string()?,
        })
    }

    /// A proxy; only its identity is kept (the calls go over the connection already open). A null
    /// proxy (empty identity) is None.
    pub fn proxy(&mut self) -> Result<Option<Identity>, Error> {
        let id = self.identity()?;
        if id.name.is_empty() && id.category.is_empty() {
            return Ok(None);
        }
        self.strings()?; // facet
        self.byte()?; // invocation mode
        self.bool()?; // secure
        self.take(4)?; // protocol and encoding versions (encoding 1.1)
        let endpoints = self.count(2)?;
        if endpoints == 0 {
            self.string()?; // adapter id
        }
        for _ in 0..endpoints {
            self.short()?; // endpoint type
            self.skip_encapsulation()?;
        }
        Ok(Some(id))
    }

    /// An encapsulation's contents (its encoding must be 1.0 or 1.1).
    pub fn encapsulation(&mut self) -> Result<&'a [u8], Error> {
        let size = self.int()?;
        if size < 6 {
            return Err(Error::Protocol(format!("encapsulation size {size}")));
        }
        let (major, minor) = (self.byte()?, self.byte()?);
        if major != 1 || minor > 1 {
            return Err(Error::Protocol(format!("encoding {major}.{minor}")));
        }
        self.take(size as usize - 6)
    }

    fn skip_encapsulation(&mut self) -> Result<(), Error> {
        let size = self.int()?;
        if size < 6 {
            return Err(Error::Protocol(format!("encapsulation size {size}")));
        }
        self.take(size as usize - 4)?;
        Ok(())
    }
}

/// What a reply says.
#[derive(Debug, PartialEq)]
pub enum Reply<'a> {
    /// the operation's result and out parameters, encoded
    Ok(&'a [u8]),
    /// a user exception: its most derived Slice type id (`::MumbleServer::InvalidSecretException`)
    UserException(String),
    ObjectNotExist(String),
    FacetNotExist(String),
    OperationNotExist(String),
    /// an unknown (local, user or other) exception, with the server's text
    Unknown(String),
}

/// A reply message's body: its request id and what it says.
pub fn reply(body: &[u8]) -> Result<(i32, Reply<'_>), Error> {
    let mut r = Reader::new(body);
    let id = r.int()?;
    let status = r.byte()?;
    let reply = match status {
        0 => Reply::Ok(r.encapsulation()?),
        1 => {
            let mut e = Reader::new(r.encapsulation()?);
            // the first (most derived) slice: its flags, then its type id, which an exception slice
            // always carries as a string (the flags' type-id bits are for value slices only: Ice
            // 3.7's compact format sends 0 here)
            e.byte()?;
            Reply::UserException(e.string()?)
        }
        2..=4 => {
            let id = r.identity()?;
            r.strings()?;
            let op = r.string()?;
            let what = format!("{}/{} {}", id.category, id.name, op);
            match status {
                2 => Reply::ObjectNotExist(what),
                3 => Reply::FacetNotExist(what),
                _ => Reply::OperationNotExist(what),
            }
        }
        5..=7 => Reply::Unknown(r.string()?),
        s => return Err(Error::Protocol(format!("reply status {s}"))),
    };
    Ok((id, reply))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_strings() {
        let mut w = Writer::new();
        w.size(0).size(254).size(255).size(70000).string("Kolář");
        assert_eq!(&w.buf[..3], &[0, 254, 255]);
        assert_eq!(&w.buf[3..7], &255i32.to_le_bytes());
        assert_eq!(&w.buf[7..12], &[255, 0x70, 0x11, 0x01, 0x00]);
        assert_eq!(w.buf[12], "Kolář".len() as u8);
        let mut r = Reader::new(&w.buf);
        assert_eq!(
            (
                r.size().unwrap(),
                r.size().unwrap(),
                r.size().unwrap(),
                r.size().unwrap()
            ),
            (0, 254, 255, 70000)
        );
        assert_eq!(r.string().unwrap(), "Kolář");
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn a_request_as_ice_writes_it() {
        let ctx = BTreeMap::from([("secret".to_string(), "s3".to_string())]);
        let m = request(7, &Identity::new("s", "1"), "id", Mode::Idempotent, &ctx, &[]);
        let want: Vec<u8> = [
            &MAGIC[..],
            &[1, 0, 1, 0, REQUEST, 0],
            &(m.len() as i32).to_le_bytes(),
            &7i32.to_le_bytes(),
            &[1, b'1', 1, b's'], // identity: name, category
            &[0],                // facet
            &[2, b'i', b'd'],    // operation
            &[2],                // idempotent
            &[1, 6, b's', b'e', b'c', b'r', b'e', b't', 2, b's', b'3'],
            &6i32.to_le_bytes(),
            &[1, 1],
        ]
        .concat();
        assert_eq!(m, want);
        let mut h = [0u8; HEADER_LEN];
        h.copy_from_slice(&m[..HEADER_LEN]);
        assert_eq!(message_len(&h).unwrap(), (REQUEST, m.len() - HEADER_LEN));
    }

    fn reply_body(id: i32, status: u8, payload: &[u8]) -> Vec<u8> {
        let mut w = Writer::new();
        w.int(id).byte(status);
        w.buf.extend_from_slice(payload);
        w.buf
    }

    #[test]
    fn replies() {
        let mut ok = Writer::new();
        ok.encapsulation(&42i32.to_le_bytes());
        assert_eq!(
            reply(&reply_body(3, 0, &ok.buf)).unwrap(),
            (3, Reply::Ok(&42i32.to_le_bytes()[..]))
        );

        let mut ex = Writer::new();
        // flags 0: what mumble-server 1.5.517 (Ice 3.7, compact format) sends
        ex.byte(0).string("::MumbleServer::InvalidSecretException");
        let mut enc = Writer::new();
        enc.encapsulation(&ex.buf);
        assert_eq!(
            reply(&reply_body(4, 1, &enc.buf)).unwrap().1,
            Reply::UserException("::MumbleServer::InvalidSecretException".into())
        );

        let mut none = Writer::new();
        none.identity(&Identity::new("s", "9")).size(0).string("id");
        assert_eq!(
            reply(&reply_body(5, 2, &none.buf)).unwrap().1,
            Reply::ObjectNotExist("s/9 id".into())
        );

        let mut unknown = Writer::new();
        unknown.string("boom");
        assert_eq!(
            reply(&reply_body(6, 5, &unknown.buf)).unwrap().1,
            Reply::Unknown("boom".into())
        );
        assert!(reply(&reply_body(6, 9, &[])).is_err());
    }

    #[test]
    fn proxies() {
        let mut w = Writer::new();
        // s/1 -t -e 1.1:tcp -h 127.0.0.1 -p 6502 -t 60000
        w.identity(&Identity::new("s", "1"))
            .size(0)
            .byte(0)
            .bool(false)
            .byte(1)
            .byte(0)
            .byte(1)
            .byte(1);
        w.size(1).short(1);
        let mut tcp = Writer::new();
        tcp.string("127.0.0.1").int(6502).int(60000).bool(false);
        w.encapsulation(&tcp.buf);
        w.identity(&Identity::default()); // a null proxy after it
        let mut r = Reader::new(&w.buf);
        assert_eq!(r.proxy().unwrap(), Some(Identity::new("s", "1")));
        assert_eq!(r.proxy().unwrap(), None);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn garbage_fails_without_allocating() {
        let mut r = Reader::new(&[255, 0xff, 0xff, 0xff, 0x7f]);
        assert!(r.strings().is_err(), "2^31 strings in 5 bytes");
        let bad = [0u8; HEADER_LEN];
        assert!(message_len(&bad).is_err());
    }
}
