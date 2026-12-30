# Changelog

All notable changes, by release. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and the versions [Semantic Versioning](https://semver.org) (before 1.0, a minor version may break the API).
A release's section here becomes its GitHub release notes.

## [Unreleased]

## [0.2.0] - 2026-12-30

### Added

- `Server`: `state`, `set_state`, `move_user`, `send_message`, `send_message_channel`,
  `certificate_list`, `has_permission`, `effective_permissions`.
- ACLs and groups: `acl`, `set_acl`, `add_user_to_group`, `remove_user_from_group`, the types `Acl`,
  `Group`, `ChannelAcl` and the permission bits in `perm`.
- Channels: `channel_state`, `set_channel_state`, `add_channel`, `remove_channel`.
- `user_names`, `user_ids`, `conf`, `all_conf`, `set_conf`.

## [0.1.0] - 2026-12-30

### Added

- `Meta`: `version`, `uptime`, `server`, `default_server`, `booted_servers`, `all_servers`, `slice`.
- `Server` accounts: `register_user`, `unregister_user`, `update_registration`, `registration`,
  `registered_users`, `verify_password` and `user_id` (an exact name, Unicode case-insensitive).
- `Server`: `id`, `is_running`, `users`, `channels`, `kick_user`, `uptime`.
- Every `MumbleServer.ice` exception of Mumble 1.5 and 1.6 as `MumbleException`.
- The Ice protocol 1.0 with the encoding 1.1 in `mumble_ice::wire`, over one async (tokio) TCP connection.
- The `info` example.

[Unreleased]: https://github.com/thejoeejoee/mumble-ice/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/thejoeejoee/mumble-ice/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/thejoeejoee/mumble-ice/releases/tag/v0.1.0
