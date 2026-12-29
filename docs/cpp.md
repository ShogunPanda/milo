# C++ API

## Linking Milo in C++

Milo release is composed by a header file `milo.h` and static library `libmilo.a`

The exact command to build milo is dependent on your compiler. For instance, for `clang` the command is the following:

```bash
clang++ -std=c++11 -I $MILO_DIR -o output main.cc $MILO_DIR/libmilo.a
```

where `$MILO_DIR` is the directory containing the `milo.h` and `libmilo.a` files.

When downloading Milo, you can choose between `debug` or `release` version:

## Callbacks handling

All callbacks in Milo have the following signature (`Callback`):

```cpp
extern "C" void on_data(milo_parser::Parser* parser, uintptr_t from, uintptr_t size);
```

where the parameters have the following meaning:

1. The current parser.
2. The payload offset. Can be `0`.
3. The data length. Can be `0`.

If length is `0`, it means the callback has no payload associated.

Declare callback functions with `extern "C"` and do not let exceptions unwind across Milo's C ABI boundary.

During a callback, `milo_parse` on the same parser returns `0`. `milo_pause`
and `milo_resume` change only the pause flag; event delivery continues.
`milo_reset`, `milo_finish`, `milo_destroy` and other mutators have no effect.
They are not deferred: call them again after `milo_parse` returns. A callback
can use another parser. Do not modify parser fields or buffers directly.

Callbacks are dispatched only when the corresponding `CALLBACK_ACTIVE_*` flag is set in the parser `active_callbacks` field.

Callbacks are disabled by default.

## Constants

The file `milo.h` defines several constants (`*` is used to denote a family prefix):

- `MILO_VERSION`: The current Milo complete version as a string.
- `MILO_VERSION_MAJOR`: The current Milo major version.
- `MILO_VERSION_MINOR`: The current Milo minor version.
- `MILO_VERSION_PATCH` The current Milo patch version.
- `ERROR_*`: An error code.
- `METHOD_*`: An HTTP request method.
- `CALLBACK_*`: A parser callback.
- `CALLBACK_ACTIVE_*`: A callback activation flag.
- `EVENT_*`: A parser event type.
- `EVENT_ACTIVE_*`: An event activation flag.
- `STATE_*`: A parser state.

Internal generated lookup tables used by the parser are not exported in `milo.h`.

## Types

### `milo_parser::CStringWithLength`

A struct representing a string containing the following fields:

- `ptr` (`const unsigned char *`): The string data pointer.
- `len` (`uintptr_t`): The string length.

### `milo_parser::ParserCallbacks`

A struct representing the callbacks for a parser. Here's the list of supported callbacks:

- `on_state_change`: Invoked after the parser changes its state. _Only invoked in debug mode_.
- `on_error`: Invoked after the parsing fails.
- `on_finish`: Invoked after the parser is marked as finished.
- `on_message_start`: Invoked after a new message starts.
- `on_message_complete`: Invoked after a message finishes.
- `on_request`: Invoked after the message is identified as a request.
- `on_response`: Invoked after the message is identified as a response.
- `on_reset`: Invoked after the parser is reset (either manually or after parsing a new message except the first one).
- `on_method`: Invoked after the HTTP method has been parsed.
- `on_url`: Invoked after the request URL has been parsed.
- `on_protocol`: Invoked after the request or response protocol has been parsed.
- `on_version`: Invoked after the request or response version has been parsed.
- `on_status`: Invoked after the response status has been parsed.
- `on_reason`: Invoked after the response status reason has been parsed.
- `on_header_name`: Invoked after a new header name has been parsed.
- `on_header_value`: Invoked after a new header value has been parsed.
- `on_headers`: Invoked after headers are completed.
- `on_connect`: Invoked in `CONNECT` requests after headers have been completed.
- `on_upgrade`: Invoked after a request or response enters tunnel mode via `Upgrade` and `Connection: upgrade`.
- `on_chunk_length`: Invoked after a new chunk length has been parsed.
- `on_chunk_extension_name`: Invoked after a new chunk extension name has been parsed.
- `on_chunk_extension_value`: Invoked after a new chunk extension value has been parsed.
- `on_chunk`: Invoked after new chunk data is received.
- `on_data`: Invoked after new body data is received (either chunked or not).
- `on_body`: Invoked after the body has been parsed. Note that this has no data attached so `on_data` must be used to save the body.
- `on_trailer_name`: Invoked after a new trailer name has been parsed.
- `on_trailer_value`: Invoked after a new trailer value has been parsed.
- `on_trailers`: Invoked after trailers are completed.

If you want to remove a previously set callback, you can use `milo_parser::milo_noop`.

### `milo_parser::Parser`

A struct representing a parser. It has the following fields:

- `autodetect` (`bool`): If the parser should autodetect requests and responses. Enabled by default.
- `is_request` (`bool`): The configured or detected message type. Set this when `autodetect` is `false`.
- `paused` (`bool`): If the parser is paused.
- `manage_unconsumed` (`bool`): If the parser should automatically copy and prepend unconsumed data.
- `suspend_after_headers` (`bool`): If parsing should stop after headers have completed. Disabled by default.
- `require_host` (`bool`): Require exactly one non-empty initial `Host` field in HTTP/1.1 requests. Disabled by default. Set it before parsing a request. The parser does not interpret the value as an authority or compare it with the request target.
- `continue_without_data` (`bool`): If the next execution of the parse loop should execute even if there is no more data.
- `is_connect` (`bool`): If the current request used `CONNECT` method.
- `skip_body` (`bool`): If the parser should skip the body.
- `debug` (`bool`): If debug tracing is enabled for this parser. It only affects tracing in debug-enabled builds.
- `max_start_line_length` (`uintptr_t`): Maximum allowed request/status line length. By default is `8192`.
- `max_field_length` (`uintptr_t`): Length limit used when scanning individual header and trailer fields. Defaults to `8192`.
- `max_fields_bytes` and `max_fields_count` (`uintptr_t`): The same limits apply separately to headers and trailers. The defaults are 64 KiB and 100 fields per section. Set either maximum to `UINTPTR_MAX` to effectively disable that limit. The byte total includes each field's CRLF but excludes the empty line ending the section. A limit of `0` rejects any field. Set both limits before parsing a message and leave them unchanged until it completes.
- `max_body_payload` (`uint64_t`): Maximum body payload bytes consumed in a single `milo_parse()` call. `0` means unlimited and is the default.
- `context` (`void*`): The context of this parser. Use is reserved to the developer.
- `state` (`uint8_t`): The current parser state.
- `position` (`uintptr_t`): The parser cursor in the current input.
- `parsed` (`uint64_t`): The total bytes consumed from this parser.
- `error_code` (`uint8_t`): The parser error. By default is `ERROR_NONE`.
- `method` (`uint8_t`): The current request method.
- `status` (`uint32_t`): The current response status.
- `content_length` (`uint64_t`): The value of the `Content-Length` header.
- `chunk_size` (`uint64_t`): The expected length of the next chunk.
- `remaining_content_length` (`uint64_t`): The missing data length of the body according to the `content_length` field.
- `remaining_chunk_size` (`uint64_t`): The missing data length of the next chunk according to the `chunk_size` field.
- `has_content_length` (`bool`): If the current message has a `Content-Length` header.
- `has_transfer_encoding` (`bool`): If the current message has a `Transfer-Encoding` header.
- `has_chunked_transfer_encoding` (`bool`): If the current message is using chunked encoding.
- `has_connection_close` (`bool`): If the current message has a `Connection: close` token.
- `has_connection_upgrade` (`bool`): If the current message has a `Connection: upgrade` token.
- `has_upgrade` (`bool`): If the current message has an `Upgrade` header.
- `has_trailers` (`bool`): If the current message has a `Trailer` header.
- `active_callbacks` (`uint64_t`): Active callback bitmask. Set to one or more `CALLBACK_ACTIVE_*` values.
- `active_events` (`uint64_t`): Active event bitmask. Set to one or more `EVENT_ACTIVE_*` values.
- `callbacks` (`ParserCallbacks`): The callbacks for the current parser.
- `error_description` (`unsigned char[255]`): The parser error description buffer. It is always NIL-terminated.
- `error_description_len` (`uint8_t`): The parser error description length, excluding the NIL terminator. Error descriptions are clamped to 254 bytes.
- `unconsumed` (`const unsigned char*`): The suffix retained after `milo_parse()` returns when `manage_unconsumed` is `true`.
- `unconsumed_len` (`uintptr_t`): The unconsumed data length from the previous execution of `parse` when `manage_unconsumed` is `true`.
- `current_input` (`const unsigned char*`): The [managed aggregate](#managed-input), or `NULL` if no retained bytes were prepended.
- `current_input_len` (`uintptr_t`): The length of `current_input`.
- `events` (`unsigned char*`): Parser-owned event buffer. Do not replace or free it.

All the fields **MUST** be considered readonly, with the following exceptions:

- `autodetect`
- `is_request`
- `manage_unconsumed`
- `suspend_after_headers`
- `require_host`
- `continue_without_data`
- `is_connect`
- `skip_body`
- `debug`
- `max_start_line_length`
- `max_field_length`
- `max_fields_bytes`
- `max_fields_count`
- `max_body_payload`
- `context`
- `active_callbacks`
- `active_events`
- `callbacks`

## Managed Input

When `manage_unconsumed` is enabled, Milo prepends any retained bytes to `data`. `milo_parse()` and `position` count consumed bytes from this combined buffer, so the return value can exceed `limit`. `parsed` counts stream bytes once across calls.

Event and callback offsets are relative to the combined buffer. If retained bytes were prepended, `current_input` and `current_input_len` expose the aggregate during callbacks and after `milo_parse()` returns. The view is valid until the next parse, reset, standalone complete, finish, fail, or destruction. If no bytes were prepended, use `data` from the call.

## Events

Events are parser-owned records written to `Parser::events` during parsing. They are disabled by default. Enable them by setting `Parser::active_events` or by calling `milo_parser::milo_set_active_events()` with one or more `EVENT_ACTIVE_*` values.

Callbacks are replayed from the same event buffer. Setting `active_callbacks` also enables event emission for those callbacks, then callbacks are invoked in event order before `milo_parse()` returns.

The event buffer is terminated by `EVENT_END`. Do not rely on the internal buffer size; always stop reading at `EVENT_END`. Event payload integers are little-endian and may be unaligned, so copy multi-byte values before decoding them.

The buffer defaults to 64 KiB. Use `milo_set_events_capacity(parser, bytes)` after creation to resize it and `milo_get_events_capacity(parser)` to read its capacity. Resizing preserves parser state and the current event batch. It returns `false` during callback replay, for capacities below 64 bytes, if the current batch would not fit, or if allocation fails. Resetting clears the batch without changing capacity. Reacquire `parser->events` after resizing; do not write the internal capacity field directly. Rebuild consumers against the updated header because the parser layout has changed.

If an active event would exceed the internal event buffer, parsing stops before consuming the data that would have produced the event. This is not a parser error and does not pause the parser. Call `milo_parse()` again after draining the event buffer.

## Body Payload Limit

`max_body_payload` limits how many body payload bytes a single `milo_parse()` invocation can consume. The default value is `0`, which means unlimited.

When the limit is reached, `milo_parse()` returns normally and leaves the remaining bytes in the current input unconsumed. This is not a parser error and does not pause the parser. The next `milo_parse()` invocation continues from the same parser state.

The limit applies only to body payload bytes. Framing bytes such as chunk headers, chunk CRLFs, and trailers are not counted.

## Suspend After Headers

`suspend_after_headers` stops parsing after the final header terminator has been consumed and `on_headers` has been emitted. `milo_parse()` returns normally, the parser is not paused, and the next `milo_parse()` call continues with body decision and body parsing.

### Range events

Most events use this payload:

```text
uint8_t  type
uint32_t at
uint32_t len
```

`type` is one of the `EVENT_*` constants. `at` is the offset from the start of the input and `len` is the range length, which can be `0`. See [Managed Input](#managed-input) for how the input is defined when buffering is enabled.

`EVENT_STATE_CHANGE` is debug-only and uses the same payload. For this event, `len` contains the new parser state id as a `uint32_t`. Callback replay passes that value as the callback `size` argument.

### Metadata events

`EVENT_HEADERS` uses this payload:

```text
uint8_t  type
uint32_t at
uint16_t status_or_method
uint8_t  should_keep_alive
uint8_t  should_upgrade
uint8_t  has_trailers
uint8_t  body_kind
uint64_t content_length
```

`status_or_method` is the response status for responses and the request method for requests.

`body_kind` values are:

- `0`: `Content-Length`
- `1`: chunked transfer encoding
- `2`: no explicit body length

### Error events

`EVENT_ERROR` uses this payload:

```text
uint8_t  type
uint32_t at
uint8_t  error_code
```

### Reading events

```cpp
#include "milo.h"

#include <cstdint>

static uint32_t read_u32_le(const unsigned char* ptr) {
  return static_cast<uint32_t>(ptr[0]) |
    (static_cast<uint32_t>(ptr[1]) << 8) |
    (static_cast<uint32_t>(ptr[2]) << 16) |
    (static_cast<uint32_t>(ptr[3]) << 24);
}

static void drain_events(const milo_parser::Parser* parser) {
  uintptr_t cursor = 0;

  for (;;) {
    const uint8_t event_type = parser->events[cursor];

    if (event_type == milo_parser::EVENT_END) {
      break;
    }

    if (event_type == milo_parser::EVENT_DATA) {
      const uint32_t at = read_u32_le(parser->events + cursor + 1);
      const uint32_t len = read_u32_le(parser->events + cursor + 5);
      // Use at and len.
      cursor += 9;
      continue;
    }

    // Decode other events according to their payload type.
    break;
  }
}
```

## Enumerations

### `milo_parser::Errors`

An enum listing all possible parser errors.

### `milo_parser::Methods`

An enum listing all possible HTTP methods recognized by Milo.

### `milo_parser::Callbacks`

An enum listing all possible parser callbacks.

### `milo_parser::Events`

An enum listing all possible parser events.

### `milo_parser::States`

An enum listing all possible parser states.

## Methods

### `bool milo_has_debug()`

Returns `true` if debug informations are available in this build.

### `bool milo_is_debug(Parser *parser)`

Returns `true` if debug tracing is enabled for this parser.

### `void milo_noop(Parser *_parser, uintptr_t _at, uintptr_t _len)`

A callback that does nothing.

Use this callback as pointer when you want to remove a callback from the parser.

### `void milo_free_string(CStringWithLength s)`

Release memory from a string previously obtained from other APIs.

**By convention, all milo's C++ function which ends in `_string` MUST have their value freed up with this function when done.**

### `Parser *milo_create()`

Creates a new parser.

**The returned value MUST be destroyed later using `milo_destroy`.**

### `void milo_destroy(Parser *ptr)`

Destroys a parser.

### `uintptr_t milo_parse(Parser *parser, const unsigned char *data, uintptr_t limit)`

Parses `limit` bytes from `data` and returns the number of bytes consumed. See [Managed Input](#managed-input) when `manage_unconsumed` is enabled.

Event coordinates use 32-bit offsets and lengths. On 64-bit native targets, `milo_parse()` rejects a current input or managed aggregate larger than `UINT32_MAX` with `ERROR_INPUT_TOO_LARGE` before reading `data`.

After a parser error, subsequent calls return `0`, emit no events or callbacks, and do not copy or retain new input. The original error and any previously retained input remain available until reset or destruction. Call `milo_reset()` before reusing the parser.

### `void milo_set_active_events(Parser *parser, uint64_t value)`

Sets the active event bitmask on the parser.

### `void milo_set_max_body_payload(Parser *parser, uint64_t value)`

Sets the maximum body payload bytes consumed by a single `milo_parse()` invocation. Use `0` for unlimited.

### `void milo_set_require_host(Parser *parser, bool value)`

Sets whether HTTP/1.1 requests require exactly one non-empty initial `Host` field.

### `void milo_set_suspend_after_headers(Parser *parser, bool value)`

Sets whether `milo_parse()` should return after headers have completed.

### `void milo_reset(Parser *parser, bool keep_parsed)`

Resets a parser. The second parameters specifies if to also reset the
parsed counter.

The following fields are not modified:

- `position`
- `context`
- `autodetect`
- `is_request`
- `manage_unconsumed`
- `suspend_after_headers`
- `require_host`
- `continue_without_data`
- `debug`
- `max_start_line_length`
- `max_field_length`
- `max_fields_bytes`
- `max_fields_count`
- `context`
- `active_callbacks`
- `callbacks`

### `void milo_clear(Parser *parser)`

Clears all values about the message in the parser.

The `autodetect` and `is_request` fields are not cleared.

### `void milo_pause(Parser *parser)`

Pauses the parser. The parser will have to be resumed via `milo_parser::milo_resume`.

### `void milo_resume(Parser *parser)`

Resumes the parser.

### `void milo_complete(Parser *parser)`

Completes the current message without consuming more input.

This emits normal completion events and performs the same completion transition
used by `milo_parse()`. It is valid only while the parser is in `BODY_DECISION`,
`TUNNEL`, `BODY_VIA_CONTENT_LENGTH`, `BODY_WITH_NO_LENGTH`, `CHUNK_HEADER`, or
`TRAILER`. Other states fail with `ERROR_UNEXPECTED_STATE`.

### `void milo_finish(Parser *parser)`

Marks the parser as finished. Any new invocation of `milo_parser::milo_parse` will put the parser in the error state.

### `void milo_fail(Parser *parser, uintptr_t code, CStringWithLength description)`

Marks the parsing a failed, setting a error code and and error message.

### `CStringWithLength *milo_state_string(Parser *parser)`

Returns the current parser's state as string.

**The returned value MUST be freed using `milo_parser::milo_free_string`.**

### `CStringWithLength *milo_method_to_string(uint8_t method)`

Returns a parser method as string.

**The returned value MUST be freed using `milo_parser::milo_free_string`.**

### `CStringWithLength *milo_error_to_string(uint8_t error)`

Returns a parser error as string.

**The returned value MUST be freed using `milo_parser::milo_free_string`.**

### `CStringWithLength *milo_callback_to_string(uint8_t callback)`

Returns a parser callback as string.

**The returned value MUST be freed using `milo_parser::milo_free_string`.**

### `CStringWithLength *milo_state_to_string(uint8_t state)`

Returns a parser state as string.

**The returned value MUST be freed using `milo_parser::milo_free_string`.**

### `CStringWithLength *milo_event_to_string(uint8_t event)`

Returns a parser event as string. `EVENT_END` returns `END`.

**The returned value MUST be freed using `milo_parser::milo_free_string`.**

### `CStringWithLength *milo_error_code_string(Parser *parser)`

Returns the current parser's error state as string.

**The returned value MUST be freed using `milo_parser::milo_free_string`.**

### `CStringWithLength *milo_error_description_string(Parser *parser)`

Returns the current parser's error description.

**The returned value MUST be freed using `milo_parser::milo_free_string`.**
