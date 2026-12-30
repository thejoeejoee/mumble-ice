use std::fmt;

/// Exceptions declared in `MumbleServer.ice` (all derive from `MurmurException`, `ServerException`
/// from Mumble 1.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MumbleException {
    InvalidSession,
    InvalidChannel,
    InvalidServer,
    ServerBooted,
    ServerFailure,
    InvalidUser,
    InvalidTexture,
    InvalidCallback,
    /// the secret is missing or wrong (`icesecretread` / `icesecretwrite`)
    InvalidSecret,
    NestingLimit,
    WriteOnly,
    InvalidInputData,
    /// 1.6: a listener (`ChannelListener`) that doesn't exist
    InvalidListener,
    /// 1.6: the database is read-only (`DBState::ReadOnly`)
    ReadOnlyMode,
    /// 1.6: the server failed inside
    InternalError,
    /// `MurmurException` / `ServerException` itself, or one this crate doesn't know yet
    Other,
}

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// what came back isn't what the Ice protocol or the Slice says
    Protocol(String),
    Timeout,
    /// the server closed the connection
    Closed,
    /// a Mumble exception: which, and its Slice type id
    Mumble(MumbleException, String),
    /// another user exception
    UserException(String),
    ObjectNotExist(String),
    OperationNotExist(String),
    /// the server's unknown (local) exception, with its text
    Unknown(String),
}

impl Error {
    pub(crate) fn from_type_id(type_id: &str) -> Self {
        let Some(name) = type_id
            .strip_prefix("::MumbleServer::")
            .or_else(|| type_id.strip_prefix("::Murmur::"))
        else {
            return Error::UserException(type_id.to_string());
        };
        use MumbleException::*;
        let e = match name {
            "InvalidSessionException" => InvalidSession,
            "InvalidChannelException" => InvalidChannel,
            "InvalidServerException" => InvalidServer,
            "ServerBootedException" => ServerBooted,
            "ServerFailureException" => ServerFailure,
            "InvalidUserException" => InvalidUser,
            "InvalidTextureException" => InvalidTexture,
            "InvalidCallbackException" => InvalidCallback,
            "InvalidSecretException" => InvalidSecret,
            "NestingLimitException" => NestingLimit,
            "WriteOnlyException" => WriteOnly,
            "InvalidInputDataException" => InvalidInputData,
            "InvalidListenerException" => InvalidListener,
            "ReadOnlyModeException" => ReadOnlyMode,
            "InternalErrorException" => InternalError,
            _ => Other,
        };
        Error::Mumble(e, type_id.to_string())
    }

    /// Whether this is the Mumble exception `e`.
    pub fn is(&self, e: MumbleException) -> bool {
        matches!(self, Error::Mumble(x, _) if *x == e)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "I/O: {e}"),
            Error::Protocol(m) => write!(f, "Ice protocol: {m}"),
            Error::Timeout => write!(f, "no answer in time"),
            Error::Closed => write!(f, "the server closed the connection"),
            Error::Mumble(_, id) | Error::UserException(id) => write!(f, "{id}"),
            Error::ObjectNotExist(w) => write!(f, "no such object: {w}"),
            Error::OperationNotExist(w) => write!(f, "no such operation: {w}"),
            Error::Unknown(t) => write!(f, "the server failed: {t}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exceptions_by_type_id() {
        assert!(Error::from_type_id("::MumbleServer::InvalidSecretException").is(MumbleException::InvalidSecret));
        assert!(
            Error::from_type_id("::Murmur::InvalidUserException").is(MumbleException::InvalidUser),
            "1.4 and older"
        );
        assert!(Error::from_type_id("::MumbleServer::ReadOnlyModeException").is(MumbleException::ReadOnlyMode));
        assert!(Error::from_type_id("::MumbleServer::SomethingNew").is(MumbleException::Other));
        assert!(matches!(Error::from_type_id("::Other::Thing"), Error::UserException(_)));
    }
}
