# GUI / Web shared Host adapter

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/gui-web-host-interface.md)

Tauri dispatches local requests in process. The standalone Rust Web listener
accepts browser requests on loopback. Both use `gui/app-client` to open the
existing authenticated AppServer connection. AppHost owns Workspace paths,
Mux provisioning and Session execution. Host start and stop belong to the
independent service manager.

## Tray integration contract

TypeScript entry: `sharedSettings<T>(request)` from `gui/src/client/hostApi.ts`.
Native entry: `invoke("client_settings", { request })`. Rust owner:
`gui/src-tauri/src/client_settings.rs`; it uses the shared Rust AppServer client for local targets.
No result includes provider credentials. Local Web access requires no login token.

### List saved connections

Request: `{"operation":"connections/list"}`.

Response:

```json
{"selectedId":"local","connections":[{"id":"local","name":"Local","kind":"local","selected":true,"webUrl":"http://127.0.0.1:1422"},{"id":"office","name":"Office","kind":"remote","selected":false,"webUrl":"https://host.example"}]}
```

`local` is reserved. It always represents this machine. Listing does not start a
Host or adapter. A configured dynamic local port can have `webUrl: null` until
adapter startup publishes `state/web/endpoint.json`. Tray code should localize the local display name.

### Select a connection

Request: `{"operation":"connections/select","connectionId":"office"}`.
Returns the updated list. Only selects an existing entry in `connections.json`;
it does not stop the previous Host or start the selected Host. Recreate the UI
client after selection; do not reuse a client tied to the previous connection.

### Query/manage a specific Host without selecting it

```json
{"operation":"host/request","connectionId":"office","request":{"operation":"environment"}}
```

The environment response includes `supported`, `workspace`, and `connections`.
For lifecycle operations:

```json
{"operation":"host/request","connectionId":"office","request":{"operation":"manage","action":"status"}}
```

The local adapter handles `status` and `connect` by probing the configured
AppServer connection. The response carries the service instance and its
availability. Private record paths and credentials stay in Rust. The
independent Host service manager owns start, stop and restart.

### Normal selected connection

`environment`, `preferences`, `remember-workspace` go through `sharedSettings`.
The environment response has `remote: true` to select the HTTP adapter even when
its execution Host is local. This flag currently means adapter transport, not
physical machine location; use connection `kind` for presentation.

`createWebLiveClient(workspace, connectionId?)` binds an instance to a saved
connection ID. The environment response from the native/Vite proxy includes
`connectionId`; pass it when constructing the client. `webRequest(request,
connectionId?)` wraps bound calls in `host/request`, so changing the selected
connection cannot redirect an old client's in-flight operations. Snapshot source
metadata carries that ID so navigation writes use the same Host. A directly
hosted browser uses its same-origin server and can omit the ID. Unsubscribe old
clients before switching; already accepted executions remain owned by their Host.

`webRequest` transports `manage`, `workspace`, and `live` to the selected connection. Native
calls use the Rust transport; browser requests use the same-origin Vite proxy or
local standalone server directly, without a login page or access token.

### Workspace selection after connecting

Start/connect first, then send `{"operation":"workspace","action":"list"}`.
Use `register` with an absolute Host path to add a Workspace; `open` returns
its canonical path and scope and attaches its admitted Mux for the Web client.
The AppService supports `unregister` only after relevant Session ownership
settles; unregistering keeps transcript data. The GUI connection directory
does not confer Workspace access. Selecting a Workspace does not spawn a Host
and does not detach or cancel accepted work in another Workspace.

## Storage

Existing `models/`, model `auth/*-auth.json`, `coding/settings.json`, `data/`,
`state/`, and `lmux/` retain their owners. New files:

- `connections.json`: version 1, `servers`, optional `defaultConnection` and
  `lastWorkspace`; no inline credentials. The workspace is a navigation preference,
  independent of the connection entries.
- `host.json`: optional `web` listener settings.
- `data/client-preferences.sqlite3`: atomic pin/unpin/visit operations per mux.
- `state/web/`: adapter discovery, startup/owner locks and service log.

Display preferences remain localStorage. Open-window selection and drafts stay
local; persisted last-visited session is only a recovery default. This is a
single-user operator profile, not a newly implemented account system.

## Listener ownership (2026-11-11)

`gui/web` owns HTTP parsing, limits, origin checks, static assets, listener startup,
endpoint discovery and lifetime. It is Rust code and runs without a desktop window.
The Web listener and Tauri share the Rust request adapter and authenticated AppServer transport.
The existing AppHost/AppServer contracts still own sessions and execution.
This scope covers local Web only and adds no account or remote deployment design.

## Workspace file preview

The managed GUI binds a preview request to the selected Session's Workspace
and live connection. Tauri and Rust Web pass it through the shared Rust
AppClient. The AppClient checks the authenticated service instance before
sending the `preview` action of `workspace/request`. The AppService uses its
existing Workspace port and lock. The Coding catalog checks that the Workspace
is still registered and that its scope fingerprint matches. The AppHost
Workspace Registry owns native directory and file handles. The Coding
catalog projects its bounded results into the AppServer protocol values.

References use a Workspace-relative path and an optional base directory.
Transcript references start at the Workspace root. Markdown preview links
start at the parent of the displayed file. Host reads stay beneath the
registered root and reject links and reparse points. Results are limited to
128 KiB of UTF-8 text or the first 128 directory entries examined. A preview
reflects the file system at the time of the read. Opening or closing it
requires no Session control, Transcript update, shell command or external editor.

AppHost's native reader belongs to the managed Workspace Registry.
