//! What a Mumble server tells over Ice: its version, virtual servers, channels and who is connected.
//!
//! ```sh
//! cargo run --example info -- 127.0.0.1:6502 <icesecretread or icesecretwrite>
//! cargo run --example info -- 127.0.0.1:6502 <secret> --slice   # prints the server's MumbleServer.ice
//! ```

use mumble_ice::Meta;

#[tokio::main(flavor = "current_thread")]
async fn main() -> mumble_ice::Result<()> {
    let mut args = std::env::args().skip(1);
    let addr = args.next().unwrap_or_else(|| "127.0.0.1:6502".into());
    let secret = args.next().filter(|s| !s.is_empty());
    let slice = args.next().as_deref() == Some("--slice");

    let meta = Meta::connect(addr.as_str(), secret.as_deref()).await?;
    if slice {
        print!("{}", meta.slice().await?);
        return Ok(());
    }
    let v = meta.version().await?;
    println!(
        "Mumble {}.{}.{} ({}), up {} s",
        v.major,
        v.minor,
        v.patch,
        v.text,
        meta.uptime().await?
    );
    for server in meta.booted_servers().await? {
        let id = server.id().await?;
        let users = server.users().await?;
        println!(
            "server {id}: {} channels, {} users",
            server.channels().await?.len(),
            users.len()
        );
        for (session, user) in users {
            println!(
                "  {session}: {} (account {}) in channel {}",
                user.name, user.user_id, user.channel
            );
        }
    }
    Ok(())
}
