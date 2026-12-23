//! Exercise setup without contacting an agent or a health provider.
use thumper::{
    sharing::Access,
    vault::{MAX_KEYS, SETUP_TTL, Vault},
};

fn linked() -> Vault {
    Vault {
        refresh: "mock".into(),
        ..Default::default()
    }
}

#[test]
fn a_test_only_unlocks_its_own_setup_and_never_saves_it() {
    let mut v = linked();
    let key = v
        .begin_setup("One", "Muse", 10, Access::readings())
        .unwrap();
    let other = v
        .begin_setup("Two", "ChatGPT", 11, Access::readings())
        .unwrap();
    assert!(other.is_empty());
    let first = v.setups[0].agent.id().to_owned();
    let second = v.setups[1].agent.id().to_owned();
    assert_ne!(first, second);
    assert!(v.finish_setup(&first, true, 12).is_none());
    assert!(!serde_json::to_string(&v).unwrap().contains(&key));
    v.setups[0].verified = true;
    assert!(v.finish_setup(&second, true, 13).is_none());
    assert!(v.agents.is_empty());
    v.finish_setup(&first, true, 14).unwrap();
    assert_eq!(v.agents.len(), 1);
    assert_eq!(v.agents[0].id(), first);
    assert!(v.finish_setup(&first, false, 15).is_none());
    v.finish_setup(&second, false, 16).unwrap();
    assert!(v.setups.is_empty());
    assert_eq!(v.authorize(&format!("Bearer {key}")).unwrap().id(), first);
}

#[test]
fn a_cancelled_or_expired_setup_cannot_be_used_even_after_discovery() {
    for cancel in [true, false] {
        let mut v = linked();
        let key = v.begin_setup("One", "REST", 1, Access::readings()).unwrap();
        let id = v.setups[0].agent.id().to_owned();
        v.setups[0].verified = true;
        let auth = format!("Bearer {key}");
        assert!(v.authorize(&auth).is_some());
        if cancel {
            v.finish_setup(&id, false, 2).unwrap();
        }
        assert!(v.finish_setup(&id, true, 1 + SETUP_TTL).is_none());
        assert!(v.authorize(&auth).is_none());
        assert!(v.setups.is_empty() && v.agents.is_empty());
    }
}

#[test]
fn older_connections_survive_and_every_draft_reserves_a_slot() {
    let mut v = linked();
    let key = v.issue("Existing", "Muse", 0, Access::readings()).unwrap();
    let json = serde_json::to_string(&v).unwrap();
    assert!(!json.contains("setups"));
    let mut v: Vault = serde_json::from_str(&json).unwrap();
    for _ in 1..MAX_KEYS {
        v.begin_setup("New", "MCP", 1, Access::readings()).unwrap();
    }
    assert!(v.at_capacity());
    assert!(
        v.begin_setup("Extra", "Codex", 2, Access::readings())
            .is_none()
    );
    let id = v.setups[0].agent.id().to_owned();
    v.setups[0].verified = true;
    v.finish_setup(&id, true, 2).unwrap();
    v.expire_setups(1 + SETUP_TTL);
    assert_eq!(v.agents.len(), 2);
    assert!(!v.at_capacity());
    assert_eq!(
        v.authorize(&format!("Bearer {key}")).unwrap().name,
        "Existing"
    );
}

#[test]
fn product_names_and_icons_are_consistent_for_earlier_setups() {
    let mut v = linked();
    for (kind, old, new, icon) in [
        (
            "ChatGPT",
            "ChatGPT & Dots",
            "ChatGPT Dots",
            "/logos/dots.png",
        ),
        (
            "Claude Duet",
            "Claude & Duet",
            "Claude Duet",
            "/logos/duet.svg",
        ),
    ] {
        let app = thumper::agents::find(kind).unwrap();
        assert_eq!(app.label(), new);
        assert_eq!(app.logo.unwrap().0, icon);
        v.begin_setup(old, kind, 1, Access::readings()).unwrap();
        let a = &mut v.setups.last_mut().unwrap().agent;
        assert_eq!(a.display_name(), new);
        a.name = format!("{old} 2");
        assert_eq!(a.display_name(), format!("{new} 2"));
        a.name = format!("{old} for work");
        assert_eq!(a.display_name(), a.name);
    }
}
