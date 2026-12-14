# SigmaOS-session-manager Component Wiki

## Overview
SigmaOS-session-manager provides XDG session management for the SigmaOS operating system. It captures running application state, manages session lifecycle across different display servers (Wayland/X11/TTY), and enables session restoration across reboots. This follows Debian patterns for robust, composable system components.

## Principles
- **Single Responsibility**: Session manager handles only session lifecycle and state serialization
- **Clear Abstraction**: Uniform API across all supported session types (Hyprland/Sway/i3/KDE Plasma)
- **Fail-Fast on Init Errors**: Invalid configurations or unsupported session types are caught immediately
- **Deterministic Setup**: Initialization order and state transitions are predictable and verifiable
- **Well-Defined APIs**: Public interfaces are minimal, explicit, and testable
- **Composition over Inheritance**: Extensions via trait objects and plugin patterns, not class hierarchies

## Architecture

### Session State Machine
```
LoggedOut <-> Active <-> Locked
              ^
              |
           Suspended
```

Valid transitions:
- Active ↔ Locked
- Active ↔ Suspended
- Active → LoggedOut
- Suspended → LoggedOut
- LoggedOut → Active (re-login on same record)

### Session Types Supported
- **Hyprland**: Modern Wayland compositor with dynamic tiling
- **Sway**: i3-compatible Wayland compositor for accessibility
- **i3**: X11 tiling window manager (legacy support)
- **KDE Plasma**: Desktop environment with systemd integration

### Component Layers
1. **Core Session**: `Session` struct—encode/decode, state machine, app tracking
2. **SigmaSession**: User session manager—multi-user, multi-seat support
3. **SigmaSessionManager**: Low-level session type handling (Wayland/X11/TTY)
4. **Configuration**: TOML-based session manager config and profiles
5. **File I/O**: Atomic writes, graceful degradation on missing files

## API
The component provides the following public APIs:

### Core Session Lifecycle
- `Session::new(id, user)` → Create a new session record
- `session.track_app(desktop_id)` → Record application launch (auto-deduplicated)
- `session.set_state(state)` → Transition state (validates transitions)
- `session.encode()` → Serialize to line format
- `Session::decode(text)` → Parse from line format
- `session.save(path)` → Atomic write to disk (temp file + rename)
- `Session::load(path)` → Load with `Ok(None)` for missing files

### User Session Management
- `SigmaSession::new()` → Create manager
- `manager.add_session(user_session)` → Register user session
- `manager.activate_session(id)` → Set state to Active
- `manager.close_session(id)` → Transition to Closing state
- `manager.list_sessions()` → All registered sessions
- `manager.list_by_user(user_id)` → Sessions for a user
- `manager.list_by_type(type)` → Sessions of given type
- `manager.session_stats()` → Active session count and stats

### Low-Level Session Management
- `SigmaSessionManager::new()` → Create manager
- `manager.add_session(session)` → Register session
- `manager.get_active_session()` → Fetch active session
- `manager.set_active_session(id)` → Activate by ID

### Error Handling
- `SessionError::BadTransition` → Invalid state transition
- `SessionError::Malformed` → Decode/parse failure
- `SessionError::Io` → File I/O error

## Test Structure (Arrange-Act-Assert)
All tests follow the AAA pattern:
1. **Arrange**: Set up session(s), config, or file state
2. **Act**: Call the function under test (track, save, decode, etc.)
3. **Assert**: Verify session state, file contents, or error type

Example: `arrange_act_assert_encode_decode_roundtrip` verifies serialization preserves app order and state.

## Supported Session Types

### Hyprland
- **Type**: Wayland compositor
- **Display var**: `HYPRLAND_INSTANCE_SIGNATURE`
- **Config path**: `~/.config/hypr/`
- **Features**: Dynamic tiling, session save via app PIDs, restore by launch order

### Sway
- **Type**: Wayland compositor (i3-compatible)
- **Display var**: `SWAYSOCK` (IPC socket)
- **Config path**: `~/.config/sway/`
- **Features**: Keyboard-driven, accessibility, session save via IPC

### i3
- **Type**: X11 tiling manager
- **Display var**: `DISPLAY` (`:0`, `:1`, etc.)
- **Config path**: `~/.config/i3/`
- **Features**: Stable X11 support, app restoration via window geometry

### KDE Plasma
- **Type**: Desktop environment (Wayland + X11)
- **Display var**: `KDE_FULL_SESSION`, `KDE_SESSION_VERSION`
- **Config path**: `~/.config/plasmarc`, `~/.local/share/ksmserver/`
- **Features**: systemd integration, D-Bus session save/restore

## Development
- Follows Debian component design: minimal, composable, fail-safe
- Session initialization is best-effort; unsupported session types are logged (not fatal)
- Comprehensive error types for all failure scenarios
- Atomic file operations prevent corruption on crash
- Unit tests for session encoding/decoding and state transitions
- Integration tests verify multi-user and multi-seat scenarios

## Tracing & Debugging
Set `SIGMAOS_LOG` environment variable (default: `info`):
```sh
SIGMAOS_LOG=debug cargo run
SIGMAOS_LOG=trace cargo test
```

Supported levels: `trace`, `debug`, `info`, `warn`, `error`

## TODO
- Add support for input device tracking (keyboard, mouse sessions)
- Expand session persistence (save app cmdlines, cwd, env vars)
- Add lifecycle features (session propagation, remote sessions)
- Create D-Bus session service for systemd integration
- Implement CGroup session tracking for multi-host scenarios
