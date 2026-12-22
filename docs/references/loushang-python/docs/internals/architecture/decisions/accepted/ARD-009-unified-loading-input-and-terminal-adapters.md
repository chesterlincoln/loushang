# ARD-009: Unify Loading Input Behind Terminal Adapters

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/accepted/ARD-009-unified-loading-input-and-terminal-adapters.md)

## Problem And Options

Coding selected an independent loading input/render owner only on Linux.
macOS and Windows used the main preparation loop. Synchronous preparation could
delay input processing and application echo while the screen said “you can
type”. Terminal ECHO is disabled while the application owns input.

The required behavior is responsive draft editing during synchronous Session
preparation, with submission disabled, followed by lossless exclusive handoff.
Session preparation and Product binding must remain on the main thread.

| Option | Behavior and cost |
| --- | --- |
| Retain platform-specific startup branches | Preserves delayed input/echo on platforms using the main loop |
| Move Product preparation to a worker | Changes callback, ContextVar and Session ownership; substantially widens the change |
| Share the loading owner and adapt terminal input | Selected; preserves Product ownership and limits native differences to TUI |

## Accepted Contract

`LOAD-INPUT-001`: Native terminal startup uses one sequence on every OS:
enter one terminal lease; start the independent loading input/render owner;
observe its first frame; prepare the Product on main; request transfer; cancel
and join the last read and loading worker; bind the Product UI; consume backlog
under loading policy until an empty input boundary; arm submission.

`LOAD-INPUT-002`: TUI owns `NativeTerminalInputReader` and native backend
selection. A reader is exclusive, cancellable, and transferable only after its
previous read has joined. Cancellation retains incomplete decoding and native
key state. Boundary inspection consumes nothing and rejects active reads.
No loop-bound task or blocking native read may survive transfer.

Linux and macOS share the POSIX incremental UTF-8 reader. Windows polls Win32
input records directly: `PeekConsoleInputW` establishes availability before the
exclusive owner calls `ReadConsoleInputW`. It preserves VT characters with zero
virtual-key/scan codes, translates native extended keys and repeats, and retains
UTF-16 and VT-burst state. Non-text records do not prevent admission. Cancellation
leaves no helper thread reading the console. Existing mode adapters own native
setup/restoration. The [Win32 input contract](https://learn.microsoft.com/en-us/windows/console/low-level-console-input-functions)
defines non-consuming immediate peeks and available-record reads.

`LOAD-INPUT-003`: HarnessTUI owns loading policy, rendering, parser/draft
transfer, joined cleanup and submission arming. It depends on the reader port,
never on native implementations. Coding owns Product preparation and binding;
native versus injected file-like input is a capability distinction.

The worker never runs Product actions. Loading text remains an unsent draft;
loading Enter cannot become an implicit ready submit. The lease is restored
after input and Product cleanup settle, including cancellation/failure.
Injected streams retain the asynchronous runner. Hosted/mux/RPC routing and
workspace/Session formats are unchanged.
