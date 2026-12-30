//! Against a real mumble-server with Ice on. Skipped unless `MUMBLE_ICE_TEST_ADDR` (host:port) is
//! set; `MUMBLE_ICE_TEST_SECRET` is its icesecretwrite. Registers and removes one account.
//! Locally: `docker compose -f tests/compose.yml up -d` gives one at 127.0.0.1:6502, secret `ci-secret`.

use mumble_ice::{Error, Meta, MumbleException, Registration, UserInfo};

fn env() -> Option<(String, String)> {
    Some((
        std::env::var("MUMBLE_ICE_TEST_ADDR").ok()?,
        std::env::var("MUMBLE_ICE_TEST_SECRET").unwrap_or_default(),
    ))
}

#[tokio::test]
async fn accounts_on_a_real_server() -> Result<(), Error> {
    let Some((addr, secret)) = env() else {
        eprintln!("MUMBLE_ICE_TEST_ADDR not set: skipped");
        return Ok(());
    };
    let meta = Meta::connect(addr.as_str(), Some(&secret)).await?;
    let v = meta.version().await?;
    println!("server {}.{}.{} {:?}", v.major, v.minor, v.patch, v.text);
    assert_eq!(v.major, 1);
    assert!(meta.slice().await?.contains("module MumbleServer"));

    // the first virtual server: 1 up to Mumble 1.5, 0 from 1.6
    let booted = meta.booted_servers().await?;
    assert!(!booted.is_empty(), "a virtual server runs");
    let sid = meta.default_server().await?.id().await?;
    assert_eq!(sid, if (v.major, v.minor) >= (1, 6) { 0 } else { 1 });
    println!("virtual server {sid}");
    let server = meta.server(sid).await?;
    assert_eq!(server.identity().category, "s");
    assert_eq!(server.identity().name, sid.to_string());
    assert_eq!(server.id().await?, sid);
    assert!(server.is_running().await?);
    assert!(meta.server(999).await.is_err(), "no server 999");

    let channels = server.channels().await?;
    assert!(
        channels.get(&0).is_some_and(|c| c.parent == -1),
        "the root: {channels:?}"
    );
    let users = server.users().await?;
    println!("{} users connected", users.len());

    let name = format!("Test Kolář {}", std::process::id());
    if let Some(old) = server.user_id(&name).await? {
        server.unregister_user(old).await?;
    }
    let id = server
        .register_user(
            &Registration::new()
                .name(&name)
                .password("pw-1")
                .email("test@example.org"),
        )
        .await?;
    assert!(id > 0);
    let reg = server.registration(id).await?;
    assert_eq!(reg.get(UserInfo::Name), Some(name.as_str()));
    assert_eq!(reg.get(UserInfo::Email), Some("test@example.org"));
    assert_eq!(server.user_id(&name).await?, Some(id));
    assert_eq!(
        server.user_id(&name.to_uppercase()).await?,
        Some(id),
        "case-insensitive"
    );
    assert_eq!(server.verify_password(&name, "pw-1").await?, id);
    assert_eq!(server.verify_password(&name, "nope").await?, -1);

    server
        .update_registration(id, &Registration::new().password("pw-2").comment("cam03"))
        .await?;
    assert_eq!(server.verify_password(&name, "pw-1").await?, -1);
    assert_eq!(server.verify_password(&name, "pw-2").await?, id);
    assert_eq!(server.registration(id).await?.get(UserInfo::Comment), Some("cam03"));
    assert!(
        server.registered_users("Test Kol%").await?.contains_key(&id),
        "a LIKE pattern"
    );
    // a bare filter: matched as it is up to 1.5, as a substring (`%filter%`) from 1.6
    assert_eq!(
        server.registered_users("est Kol").await?.contains_key(&id),
        (v.major, v.minor) >= (1, 6),
        "a bare filter on {}.{}",
        v.major,
        v.minor
    );

    server.unregister_user(id).await?;
    assert_eq!(server.user_id(&name).await?, None);
    assert!(server.verify_password(&name, "pw-2").await? < 0);
    // an id that is gone: InvalidUser (1.5, 1.6); accept silence too, as other versions may
    let again = server.unregister_user(id).await;
    println!("unregistering again: {again:?}");
    assert!(again.is_ok() || again.as_ref().unwrap_err().is(MumbleException::InvalidUser));
    assert!(
        server.registration(id).await.is_err() || server.registration(id).await?.0.is_empty(),
        "no registration left"
    );

    // a wrong secret: refused at the first call it guards (reads are open when icesecretread is unset)
    let wrong = Meta::connect(addr.as_str(), Some("not-the-secret")).await?;
    let e = match wrong.server(sid).await {
        Err(e) => e,
        Ok(s) => match s.register_user(&Registration::new().name(&name).password("pw-3")).await {
            Err(e) => e,
            Ok(id) => panic!("registered {id} with a wrong secret"),
        },
    };
    assert!(e.is(MumbleException::InvalidSecret), "{e}");
    assert_eq!(server.user_id(&name).await?, None, "nothing registered");
    meta.connection().close().await?;
    Ok(())
}
