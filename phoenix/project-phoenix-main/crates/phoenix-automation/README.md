# phoenix-automation

UI automation behind the `AutomationHost` trait: the element tree (`ui_tree`), mouse and keyboard input, screenshots regions, navigation, app state, logs and the test-channel write guard. The local Unix socket transport and lease live here too. It runs only when the user turns on User Settings › Developer › Allow AI automation (MCP) or when `PHX_AUTOMATION=1` is set. User documentation: [docs/MCP.md](../../docs/MCP.md).

## Contents
- `lib.rs`: `AutomationHost`, `ListView`, `enabled` (environment bypass), `allowed`/`set_allowed` (setting), `serving`, frame stats, `serve` (on-screen window loop), tag reexports.
- `tools.rs`: the MCP tools (`ui_tree`, `click`, `hover`, `scroll`, `drag`, `key`, `type_text`, `navigate`, `state`, `switch_account`, `attach_file`, `logs`, `screenshot`), generic over the host.
- `transport.rs`: the socket server and its lease.

## Dependencies
Depends on `phoenix-api` (guard, agent scope) and `phoenix-ui-kit` (tags). Used by `phoenix-app`, which implements `AutomationHost` for `PhoenixApp` in `src/automation.rs`, and by the `phoenix-shots` examples `automation_host` and `phoenix-mcp` through `phoenix_app::automation`.

## Tests
`cargo test -p phoenix-automation`. The offscreen host: `cargo build -p phoenix-shots --example automation_host`.
