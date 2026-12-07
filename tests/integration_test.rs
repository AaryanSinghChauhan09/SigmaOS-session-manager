use sigmaos_session_manager::{Session, SessionState};

#[test]
fn session_lifecycle_and_persistence() {
    // Arrange
    let mut s = Session::new("it-1", "carol");
    s.seat = "seat0".into();
    s.session_type = "x11".into();
    s.track_app("org.example.App.desktop");

    // Act
    s.set_state(SessionState::Locked).unwrap();
    s.set_state(SessionState::Active).unwrap();
    let encoded = s.encode();
    let restored = Session::decode(&encoded).unwrap();

    // Assert
    assert_eq!(restored.id, "it-1");
    assert_eq!(restored.state, SessionState::Active);
    assert_eq!(restored.apps, vec!["org.example.App.desktop"]);
    assert_eq!(restored.session_type, "x11");
}
