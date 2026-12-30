# mumble-ice

[![crates.io](https://img.shields.io/crates/v/mumble-ice.svg)](https://crates.io/crates/mumble-ice)
[![docs.rs](https://img.shields.io/docsrs/mumble-ice)](https://docs.rs/mumble-ice)
[![ci](https://github.com/thejoeejoee/mumble-ice/actions/workflows/ci.yml/badge.svg)](https://github.com/thejoeejoee/mumble-ice/actions/workflows/ci.yml)

An async Rust client for the **Ice admin API of a [Mumble](https://www.mumble.info) server**
(`MumbleServer.ice`). The server's own scripting docs call this interface its most stable and complete one.

The crate speaks the [Ice protocol](https://doc.zeroc.com/ice/3.7/the-ice-protocol) 1.0 with the encoding
1.1 itself:

- no ZeroC libraries, no C++ toolchain, no Slice compiler;
- one TCP connection, async on tokio.

```rust
use mumble_ice::{Meta, Registration, UserInfo};

let meta = Meta::connect("127.0.0.1:6502", Some("the icesecretwrite")).await?;
let server = meta.default_server().await?; // or meta.server(id)

// an account that logs in with a password, from any device
let id = server
    .register_user(&Registration::new().name("Josef Kolář").password(&pw).email("josef@example.org"))
    .await?;
assert_eq!(server.verify_password("Josef Kolář", &pw).await?, id);
server.update_registration(id, &Registration::new().comment("camera 3")).await?;
assert_eq!(server.registration(id).await?.get(UserInfo::Comment), Some("camera 3"));

for (session, user) in server.users().await? {
    println!("{session}: {} in channel {}", user.name, user.channel);
}
```

```sh
cargo add mumble-ice
cargo run --example info -- 127.0.0.1:6502 <secret>   # version, servers, who is connected
```

## The server side

`mumble-server.ini` (or `murmur.ini`):

```ini
ice="tcp -h 127.0.0.1 -p 6502"
icesecretwrite=<a long random secret>
icesecretread=<the same, or a read-only one>
```

Keep the endpoint on localhost or a private network: Ice is unencrypted here and the secret travels with
every call.

Set `icesecretread` too. Without it, calls that only read (users, channels, registrations) work with any
secret, or with none.

With the [official Docker image](https://github.com/mumble-voip/mumble-docker), set the same with environment
variables:

- `MUMBLE_CONFIG_ICE="tcp -h 0.0.0.0 -p 6502"`
- `MUMBLE_CONFIG_ICESECRETWRITE=…`

## What's covered

| | |
|---|---|
| `Meta` | `getVersion`, `getUptime`, `getServer`, `getBootedServers`, `getAllServers`, `getSlice`, plus `default_server` |
| `Server` accounts | `registerUser`, `unregisterUser`, `updateRegistration`, `getRegistration`, `getRegisteredUsers`, `verifyPassword`, plus `user_id` (exact name, Unicode case-insensitive) |
| `Server` users | `getUsers`, `getState`, `setState` (plus `move_user`), `kickUser`, `sendMessage`, `getCertificateList`, `hasPermission`, `effectivePermissions`, `addUserToGroup`, `removeUserFromGroup` |
| `Server` channels | `getChannels`, `getChannelState`, `setChannelState`, `addChannel`, `removeChannel`, `sendMessageChannel` |
| `Server` ACLs | `getACL`, `setACL` (`ChannelAcl`: read, change, write back; the inherited entries stay out), the `perm` bits |
| `Server` other | `id`, `isRunning`, `getUptime`, `getUserNames`, `getUserIds`, `getConf`, `getAllConf`, `setConf` |
| Errors | every `MumbleServer.ice` exception as `MumbleException`, Ice's own failures, timeouts |

Not covered yet:

- callbacks: `addCallback`, `setAuthenticator`, that is, a servant the server calls back;
- bans, the log, textures, listeners (`startListening` …), starting and stopping virtual servers;
- the channel tree (`getTree` returns a class).

The wire layer (`mumble_ice::wire`) has what they need, except classes. Contributions welcome.

## Compatibility

CI runs against these mumble-server versions:

- 1.5.939;
- 1.6 (1.6.1001);
- the latest release, every week.

It was also used against 1.5.517 (Ubuntu 24.04, Ice 3.7.10).

1.5 and 1.6 have the same data types in `MumbleServer.ice`. Other versions:

- **1.4 and older** (`Murmur.ice`, module `Murmur`): `User` gained `version2` in 1.5, so `users()` would
  decode wrongly there. The account calls should work, but nobody tests them.
- **Any server** must speak the Ice protocol 1.0 with the encoding 1.1 (Ice 3.5 and later), whatever its Ice
  version.
- **To tell versions apart**, `Meta::version` and `Meta::slice` return the server's version and its Slice.

Behaviour worth knowing:

- **Virtual server ids.** The first virtual server has id 1 up to 1.5 and id 0 from 1.6. `Meta::default_server`
  picks the running one with the lowest id.
- **The `getRegisteredUsers(filter)` filter** is an SQL `LIKE` pattern (`Jos%`), case-insensitive for ASCII
  letters only:
  - 1.5 matches it as it is;
  - 1.6 matches it anywhere in the name (`%filter%`);
  - for one exact name, use `user_id`.
- **Certificates.** When a registered account logs in with its password, the server also remembers its
  client certificate. A later connection with that certificate is that account, whatever name it gives.
- **Autoban.** Several failed logins from one address in a short time ban the address
  (`autobanAttempts`), even from localhost.

## Testing

```sh
cargo test                                   # the encoding, framing, replies, types
docker compose -f tests/compose.yml up -d    # a throwaway mumble-server (MUMBLE_TAG=v1.5.939 for another)
MUMBLE_ICE_TEST_ADDR=127.0.0.1:6502 MUMBLE_ICE_TEST_SECRET=ci-secret cargo test --test server -- --nocapture
```

The integration tests:

- register one account, change it, verify its password and remove it;
- check that a wrong secret is refused;
- make two linked channels, write an ACL with a user entry and a group, read it back (and inherited in the
  subchannel), set and restore a configuration value, remove the channels.

The calls about a connected user (state, messages, certificates, permissions) are checked against a session
that doesn't exist only: CI has no Mumble client.

Run it against a throwaway server only.

## Releases

See [CHANGELOG.md](CHANGELOG.md). The steps to make a release are in [RELEASING.md](RELEASING.md).

## License

MIT or Apache-2.0, at your option.

- The Slice the crate follows is the Mumble project's (BSD-3-Clause).
- The crate implements the published Ice protocol and contains no ZeroC code.
