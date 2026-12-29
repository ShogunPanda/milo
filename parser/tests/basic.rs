mod helpers;

#[allow(unused_imports)]
use std::ffi::c_uchar;

use milo_parser::{
  CALLBACK_ACTIVE_ON_HEADERS, CStringWithLength, ERROR_NONE, ERROR_UNEXPECTED_CHARACTER, ERROR_UNEXPECTED_EOF,
  ERROR_UNEXPECTED_STATE, EVENT_ACTIVE_ALL, EVENT_ACTIVE_ON_HEADER_NAME, EVENT_ACTIVE_ON_HEADER_VALUE, EVENT_END,
  EVENT_ERROR, EVENT_HEADERS, EVENT_MESSAGE_COMPLETE, Parser, STATE_BODY_DECISION, STATE_ERROR, STATE_FINISH,
  STATE_HEADER, STATE_START, STATE_TUNNEL, milo_error_description_string, milo_fail, milo_free_string,
};

use crate::helpers::{context, create_parser, http, parse};

#[test]
fn basic_error_description_is_clamped_and_reset() {
  let mut parser = create_parser();
  let description = "a".repeat(300);

  parser.fail(ERROR_UNEXPECTED_CHARACTER, &description);

  assert_eq!(parser.error_description_str().len(), 254);
  assert!(parser.error_description_str().bytes().all(|byte| byte == b'a'));

  parser.reset(false);

  assert_eq!(parser.error_description_str(), "");

  let description = format!("{}é", "a".repeat(253));
  parser.fail(ERROR_UNEXPECTED_CHARACTER, &description);
  assert_eq!(parser.error_description_str(), "a".repeat(253));
}

#[test]
fn basic_ffi_error_description_rejects_invalid_utf8() {
  let mut parser = create_parser();
  let invalid = [0xff];
  let description = CStringWithLength {
    ptr: invalid.as_ptr(),
    len: invalid.len(),
  };

  // SAFETY: Both the parser and the separate input allocation are live.
  unsafe { milo_fail(&mut parser, ERROR_UNEXPECTED_CHARACTER, description) };
  assert_eq!(parser.error_description_str(), "Invalid UTF-8 error description");

  // SAFETY: The parser is live and the null description has length zero.
  unsafe {
    milo_fail(
      &mut parser,
      ERROR_UNEXPECTED_CHARACTER,
      CStringWithLength {
        ptr: std::ptr::null(),
        len: 0,
      },
    )
  };
  assert_eq!(parser.error_description_str(), "");

  parser.fail(ERROR_UNEXPECTED_CHARACTER, "before\0after");
  // SAFETY: The parser is live and exclusively borrowed here.
  let output = unsafe { milo_error_description_string(&mut parser) };
  assert_eq!(output.len, 6);
  // SAFETY: Milo owns the returned string until milo_free_string is called.
  assert_eq!(unsafe { std::slice::from_raw_parts(output.ptr, output.len) }, b"before");
  // SAFETY: The string was allocated by Milo and has not been freed.
  unsafe { milo_free_string(output) };
}

#[test]
fn basic_disable_autodetect() {
  let mut parser = create_parser();

  let request = http(
    r#"
        PUT /url HTTP/1.1\r\n
        Content-Length: 3\r\n
        \r\n
        abc\r\n\r\n
      "#,
  );

  let response = http(
    r#"
        HTTP/1.1 200 OK\r\n
        Header1: Value1\r\n
        Header2: Value2\r\n
        Content-Length: 3\r\n
        \r\n
        abc\r\n\r\n
      "#,
  );

  parser.autodetect = false;
  parser.is_request = true;
  parse(&mut parser, &response);
  assert_eq!(parser.state, STATE_ERROR);

  parser.reset(false);

  parser.autodetect = false;
  parser.is_request = false;
  parse(&mut parser, &request);
  assert_eq!(parser.state, STATE_ERROR);
}

#[test]
fn basic_incomplete_string_1() {
  let mut parser = create_parser();

  let sample1 = http(r#"GET / HTTP/1.1\r"#);
  let sample2 = http(r#"1.1\r\n"#);
  let sample3 = http(r#"Head"#);
  let sample4 = http(r#"Header:"#);
  let sample5 = http(r#"Value"#);
  let sample6 = http(r#"Value\r\n\r\n"#);

  let consumed1 = parse(&mut parser, &sample1);
  assert_eq!(consumed1, 0);
  let consumed2 = parse(&mut parser, &sample2);
  assert_eq!(consumed2, 0);
  let consumed3 = parse(&mut parser, &sample3);
  assert_eq!(consumed3, 0);
  let consumed4 = parse(&mut parser, &sample4);
  assert_eq!(consumed4, 0);
  let consumed5 = parse(&mut parser, &sample5);
  assert_eq!(consumed5, 0);
  let consumed6 = parse(&mut parser, &sample6);
  assert_eq!(consumed6, 0);

  assert_eq!(parser.state, STATE_ERROR);
}

#[test]
fn basic_incomplete_string_2() {
  let mut parser = create_parser();

  parser.autodetect = false;
  parser.is_request = true;
  let sample1 = http(r#"GE"#);
  let sample2 = http(r#"GET / HTTP/1.1\r\nHost: foo\r\n\r\n"#);

  let consumed1 = parse(&mut parser, &sample1);
  assert_eq!(consumed1, 0);

  let consumed2 = parse(&mut parser, &sample2);
  assert_eq!(consumed2, sample2.len());

  assert_ne!(parser.state, STATE_ERROR);
}

#[test]
fn basic_incomplete_string_automanaged_1() {
  let mut parser = create_parser();
  parser.manage_unconsumed = true;

  let message = http(r"GET / HTTP/1.1\r\nHeader: Value\r\n\r\n");
  let sample1 = &message[0..15].to_string(); // GET / HTTP/1.1\r
  let sample2 = &message[15..16].to_string(); // \n
  let sample3 = &message[16..20].to_string(); // Head
  let sample4 = &message[20..24].to_string(); // er:
  let sample5 = &message[24..29].to_string(); // Value
  let sample6 = &message[29..].to_string(); // \r\n\r\n

  let mut context = unsafe { Box::from_raw(parser.context as *mut context::Context) };
  context.input = message.clone();
  let _ = Box::into_raw(context);

  let consumed1 = parser.parse(sample1.as_ref());
  assert_eq!(consumed1, 0);
  let consumed2 = parser.parse(sample2.as_ref());
  assert_eq!(consumed2, 16);
  let consumed3 = parser.parse(sample3.as_ref());
  assert_eq!(consumed3, 0);
  let consumed4 = parser.parse(sample4.as_ref());
  assert_eq!(consumed4, 0);
  let consumed5 = parser.parse(sample5.as_ref());
  assert_eq!(consumed5, 0);
  let consumed6 = parser.parse(sample6.as_ref());
  assert_eq!(consumed6, sample3.len() + sample4.len() + sample5.len() + sample6.len());

  assert_ne!(parser.state, STATE_ERROR);
  assert_eq!(parser.parsed, message.len() as u64);

  // Verify the field is not reset
  parser.reset(true);

  let consumed1 = parser.parse(sample1.as_ref());
  assert_eq!(consumed1, 0);
  let consumed2 = parser.parse(sample2.as_ref());
  assert_eq!(consumed2, 16);
  let consumed3 = parser.parse(sample3.as_ref());
  assert_eq!(consumed3, 0);
  let consumed4 = parser.parse(sample4.as_ref());
  assert_eq!(consumed4, 0);
  let consumed5 = parser.parse(sample5.as_ref());
  assert_eq!(consumed5, 0);
  let consumed6 = parser.parse(sample6.as_ref());
  assert_eq!(consumed6, sample3.len() + sample4.len() + sample5.len() + sample6.len());

  assert_ne!(parser.state, STATE_ERROR);
  assert_eq!(parser.parsed, (message.len() * 2) as u64);
}

#[test]
fn basic_incomplete_string_automanaged_2() {
  let mut parser = create_parser();
  parser.manage_unconsumed = true;
  parser.autodetect = false;
  parser.is_request = true;

  let message = http(r#"GET / HTTP/1.1\r\nHost: foo\r\n\r\n"#);

  let mut context = unsafe { Box::from_raw(parser.context as *mut context::Context) };
  context.input = message.clone();
  let _ = Box::into_raw(context);

  let sample1 = &message[0..2].to_string(); // GE
  let sample2 = &message[2..].to_string(); // T / HTTP/1.1\r\nHost: foo\r\n\r\n

  parser.parse(sample1.as_ref());
  parser.parse(sample2.as_ref());

  assert_ne!(parser.state, STATE_ERROR);
  assert_eq!(parser.parsed, message.len() as u64);
}

#[test]
fn basic_autodetect_fragmented_response() {
  for split in 1..=4 {
    let mut parser = create_parser();
    parser.manage_unconsumed = true;
    let message = http(r#"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n"#);

    let mut context = unsafe { Box::from_raw(parser.context as *mut context::Context) };
    context.input = message.clone();
    let _ = Box::into_raw(context);

    assert_eq!(parser.parse(&message.as_bytes()[..split]), 0);
    assert_eq!(parser.parse(&message.as_bytes()[split..]), message.len());
    assert!(!parser.is_request);
    assert_ne!(parser.state, STATE_ERROR);
  }

  let mut parser = create_parser();
  parser.manage_unconsumed = true;
  let message = http(r#"\r\nHTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n"#);
  let mut context = unsafe { Box::from_raw(parser.context as *mut context::Context) };
  context.input = message.clone();
  let _ = Box::into_raw(context);

  assert_eq!(parser.parse(&message.as_bytes()[..1]), 0);
  assert_eq!(parser.parse(&message.as_bytes()[1..]), message.len());
  assert!(!parser.is_request);
  assert_ne!(parser.state, STATE_ERROR);
}

#[test]
fn basic_sample_multiple_requests() {
  let mut parser = create_parser();

  let message = http(
    r#"
        POST /chunked_w_unicorns_after_length HTTP/1.1\r\n
        Transfer-Encoding: chunked\r\n
        \r\n
        5;ilovew3;somuchlove=aretheseparametersfor\r\n
        hello\r\n
        7;blahblah;blah\r\n
        \s world\r\n
        0\r\n\r\n
        \r\n
        POST / HTTP/1.1\r\n
        Host: www.example.com\r\n
        Content-Type: application/x-www-form-urlencoded\r\n
        Content-Length: 4\r\n
        \r\n
        q=42\r\n
        \r\n
        GET / HTTP/1.1\r\n\r\n
      "#,
  );

  parse(&mut parser, &message);
  assert_ne!(parser.state, STATE_ERROR);
}

#[test]
fn basic_connection_close() {
  let mut parser = create_parser();

  let message = http(
    r#"
        POST /chunked_w_unicorns_after_length HTTP/1.1\r\n
        Connection: close\r\n
        Transfer-Encoding: chunked\r\n
        \r\n
        5;ilovew3;somuchlove=aretheseparametersfor\r\n
        hello\r\n
        7;blahblah;blah\r\n
        \s world\r\n
        0\r\n\r\n
      "#,
  );

  parse(&mut parser, &message);

  assert_eq!(parser.state, STATE_FINISH);
}

#[test]
fn basic_message_field_limits() {
  let headers = b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n";
  let trailer = b"A: 12345678901234567890123\r\n";
  let mut parser = Parser::new();
  assert_eq!(parser.max_fields_bytes, 64 * 1024);
  assert_eq!(parser.max_fields_count, 100);

  parser.max_fields_bytes = 32;
  parser.max_fields_count = 1;
  let message = [headers.as_slice(), b"0\r\n", trailer, b"\r\n"].concat();
  let pipeline = message.repeat(2);
  assert_eq!(parser.parse(&pipeline), pipeline.len());
  assert_eq!(parser.error_code, ERROR_NONE);

  for (last_chunk, max_bytes, max_count) in [
    (b"0\r\n".as_slice(), 32, usize::MAX),
    (b"0;end\r\n".as_slice(), usize::MAX, 1),
    (b"0;end=yes\r\n".as_slice(), 32, usize::MAX),
  ] {
    parser.reset(false);
    parser.max_fields_bytes = max_bytes;
    parser.max_fields_count = max_count;
    parser.manage_unconsumed = true;
    let prefix = [headers.as_slice(), last_chunk, trailer].concat();
    let fragment = [prefix.as_slice(), b"B: c\r"].concat();
    assert_eq!(parser.parse(&fragment), prefix.len());

    assert_eq!(parser.parse(b"\n\r\n"), 0);
    assert_eq!(parser.error_description_str(), "Field limit exceeded");
  }

  for (max_bytes, max_count) in [(27, usize::MAX), (usize::MAX, 0)] {
    parser.reset(false);
    parser.max_fields_bytes = max_bytes;
    parser.max_fields_count = max_count;
    assert_eq!(parser.parse(headers), b"POST / HTTP/1.1\r\n".len());
    assert_eq!(parser.error_description_str(), "Field limit exceeded");
  }
}

#[test]
fn basic_max_body_payload_content_length() {
  let mut parser = create_parser();
  parser.autodetect = false;
  parser.is_request = false;
  parser.max_body_payload = 3;

  let message = String::from("HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nabcdef");
  let body_start = message.find("\r\n\r\n").unwrap() + 4;

  let consumed = parse(&mut parser, &message);
  assert_eq!(consumed, body_start + 3);
  assert_eq!(parser.remaining_content_length, 3);
  assert!(!parser.paused);

  let consumed = parser.parse(&message.as_bytes()[body_start + 3..body_start + 6]);
  assert_eq!(consumed, 3);
  assert_eq!(parser.remaining_content_length, 0);
}

#[test]
fn basic_max_body_payload_chunked() {
  let mut parser = create_parser();
  parser.autodetect = false;
  parser.is_request = false;
  parser.max_body_payload = 3;

  let message = String::from("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n6\r\nabcdef\r\n0\r\n\r\n");
  let chunk_data_start = message.find("\r\n\r\n6\r\n").unwrap() + 7;

  let consumed = parse(&mut parser, &message);
  assert_eq!(consumed, chunk_data_start + 3);
  assert_eq!(parser.remaining_chunk_size, 3);
  assert!(!parser.paused);

  let remaining = &message[chunk_data_start + 3..];
  let consumed = parser.parse(remaining.as_ref());
  assert_eq!(consumed, remaining.len());
  assert_eq!(parser.remaining_chunk_size, 0);
}

#[test]
fn basic_max_body_payload_no_length() {
  let mut parser = create_parser();
  parser.autodetect = false;
  parser.is_request = false;
  parser.max_body_payload = 3;

  let message = String::from("HTTP/1.1 200 OK\r\n\r\nabcdef");
  let body_start = message.find("\r\n\r\n").unwrap() + 4;

  let consumed = parse(&mut parser, &message);
  assert_eq!(consumed, body_start + 3);
  assert!(!parser.paused);

  let consumed = parser.parse(&message.as_bytes()[body_start + 3..body_start + 6]);
  assert_eq!(consumed, 3);
}

#[test]
fn basic_max_body_payload_zero_is_unlimited() {
  let mut parser = create_parser();
  parser.autodetect = false;
  parser.is_request = false;
  parser.max_body_payload = 0;

  let message = String::from("HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nabcdef");
  let consumed = parse(&mut parser, &message);
  assert_eq!(consumed, message.len());
  assert_eq!(parser.remaining_content_length, 0);
}

#[test]
fn basic_suspend_after_headers_content_length() {
  let mut parser = create_parser();
  parser.suspend_after_headers = true;

  let message = String::from("POST / HTTP/1.1\r\nContent-Length: 6\r\n\r\nabcdef");
  let body_start = message.find("\r\n\r\n").unwrap() + 4;

  let consumed = parse(&mut parser, &message);
  assert_eq!(consumed, body_start);
  assert_eq!(parser.state, STATE_BODY_DECISION);
  assert!(!parser.paused);

  let consumed = parser.parse(&message.as_bytes()[body_start..]);
  assert_eq!(consumed, message.len() - body_start);
  assert_eq!(parser.state, STATE_START);
}

#[test]
fn basic_suspend_after_headers_emits_headers_once() {
  let mut parser = create_parser();
  parser.active_callbacks = CALLBACK_ACTIVE_ON_HEADERS;
  parser.suspend_after_headers = true;

  let message = String::from("POST / HTTP/1.1\r\nContent-Length: 6\r\n\r\nabcdef");
  let body_start = message.find("\r\n\r\n").unwrap() + 4;

  let consumed = parse(&mut parser, &message);
  assert_eq!(consumed, body_start);

  let consumed = parser.parse(&message.as_bytes()[body_start..]);
  assert_eq!(consumed, message.len() - body_start);

  let context = unsafe { Box::from_raw(parser.context as *mut context::Context) };
  let headers_count = context.output.matches("\"event\": \"headers\"").count();
  let _ = Box::into_raw(context);

  assert_eq!(headers_count, 1);
}

#[test]
fn basic_suspend_after_headers_zero_body_completes_on_empty_parse() {
  let mut parser = create_parser();
  parser.suspend_after_headers = true;

  let message = String::from("HTTP/1.1 204 No Content\r\n\r\n");
  let consumed = parse(&mut parser, &message);

  assert_eq!(consumed, message.len());
  assert_eq!(parser.state, STATE_BODY_DECISION);

  let consumed = parser.parse(&[]);
  assert_eq!(consumed, 0);
  assert_eq!(parser.state, STATE_START);
}

#[test]
fn basic_complete_after_suspend_after_headers() {
  let mut parser = create_parser();
  parser.suspend_after_headers = true;

  let message = String::from("POST / HTTP/1.1\r\nContent-Length: 6\r\n\r\nabcdef");
  let body_start = message.find("\r\n\r\n").unwrap() + 4;

  let consumed = parse(&mut parser, &message);
  assert_eq!(consumed, body_start);
  assert_eq!(parser.state, STATE_BODY_DECISION);

  parser.complete();
  assert_eq!(parser.state, STATE_START);
  assert_eq!(parser.error_code, ERROR_NONE);
}

#[test]
fn basic_managed_input_does_not_retain_tunnel_data() {
  let mut parser = Parser::new();
  parser.autodetect = false;
  parser.is_request = true;
  parser.manage_unconsumed = true;
  let headers = b"CONNECT example.com:443 HTTP/1.1\r\n\r\n";
  let mut message = headers.to_vec();
  message.extend_from_slice(b"opaque tunnel data");

  assert_eq!(parser.parse(&message), headers.len());
  assert_eq!(parser.state, STATE_TUNNEL);
  assert!(parser.unconsumed().is_empty());

  let payload = b"more tunnel data";
  assert_eq!(parser.parse(payload), 0);
  assert!(parser.unconsumed().is_empty());

  let mut parser = Parser::new();
  parser.autodetect = false;
  parser.is_request = true;
  parser.manage_unconsumed = true;
  parser.suspend_after_headers = true;
  let headers = b"GET / HTTP/1.1\r\nConnection: upgrade\r\nUpgrade: websocket\r\n\r\n";
  let mut message = headers.to_vec();
  message.extend_from_slice(b"opaque tunnel data");

  assert_eq!(parser.parse(&message), headers.len());
  assert!(!parser.unconsumed().is_empty());
  parser.complete();
  assert_eq!(parser.state, STATE_TUNNEL);
  assert!(parser.unconsumed().is_empty());
}

#[test]
fn basic_complete_rejects_invalid_state() {
  let mut parser = create_parser();

  parser.complete();

  assert_eq!(parser.state, STATE_ERROR);
  assert_eq!(parser.error_code, ERROR_UNEXPECTED_STATE);
  assert_eq!(parser.error_description_str(), "Invalid state");
}

#[test]
fn basic_event_buffer_resize_preserves_batch() {
  let mut parser = Parser::new();
  assert_eq!(parser.events_capacity(), 64 * 1024);
  assert_eq!(parser.events().len(), parser.events_capacity());
  parser.active_events = EVENT_ACTIVE_ALL;
  let request = b"POST / HTTP/1.1\r\nContent-Length: 1\r\n\r\nx";
  assert_eq!(parser.parse(request), request.len());
  let original = parser.events().to_vec();
  let state = parser.state;
  let parsed = parser.parsed;

  assert!(!parser.set_events_capacity(0));
  assert!(!parser.set_events_capacity(63));
  assert!(!parser.set_events_capacity(usize::MAX));
  assert!(!parser.set_events_capacity(64));
  assert_eq!(parser.events_capacity(), 64 * 1024);
  assert_eq!(parser.events(), original);

  for capacity in [32 * 1024, 16 * 1024, 64 * 1024, 128 * 1024] {
    assert!(parser.set_events_capacity(capacity));
    assert_eq!(parser.events_capacity(), capacity);
    assert_eq!(parser.events().len(), capacity);
    let prefix = original.len().min(capacity);
    assert_eq!(&parser.events()[..prefix], &original[..prefix]);
    assert_eq!(parser.state, state);
    assert_eq!(parser.parsed, parsed);
  }

  parser.reset(false);
  assert_eq!(parser.events_capacity(), 128 * 1024);
  assert!(parser.set_events_capacity(64));
  assert_eq!(parser.events()[0], EVENT_END);

  parser.fail(ERROR_UNEXPECTED_CHARACTER, "test");
  let error = parser.events()[..7].to_vec();
  assert!(parser.set_events_capacity(128));
  assert_eq!(&parser.events()[..7], error);
}

#[test]
fn basic_event_buffer_resize_between_partial_parses() {
  for capacity in [64, 16 * 1024, 32 * 1024, 64 * 1024] {
    let mut parser = Parser::new();
    assert!(parser.set_events_capacity(capacity));
    parser.active_events = EVENT_ACTIVE_ON_HEADER_VALUE | milo_parser::EVENT_ACTIVE_ON_MESSAGE_COMPLETE;
    let message = b"POST / HTTP/1.1\r\nContent-Length: 1\r\n\r\nx".repeat(1000);
    let mut consumed = 0;
    let mut completions = 0;
    while consumed < message.len() || parser.continue_without_data {
      let parsed = parser.parse(&message[consumed..]);
      assert_eq!(parser.error_code, ERROR_NONE);
      let events = parser.events();
      let mut cursor = 0;
      while events[cursor] != EVENT_END {
        let event = events[cursor];
        if event == EVENT_MESSAGE_COMPLETE {
          completions += 1;
        }
        cursor += match event {
          EVENT_HEADERS => 19,
          EVENT_ERROR => 6,
          _ => 9,
        };
        assert!(cursor < capacity);
      }
      assert!(parsed > 0 || cursor > 0);
      consumed += parsed;
      // Grow and shrink a live parser without losing the batch.
      if consumed > 0 && consumed < message.len() {
        assert!(parser.set_events_capacity(capacity * 2));
        assert!(parser.set_events_capacity(capacity));
      }
    }
    assert_eq!(consumed, message.len());
    assert_eq!(completions, 1000);
    assert_eq!(parser.state, STATE_START);
  }
}

#[test]
fn basic_event_buffer_full_preserves_headers_terminator() {
  for capacity in [64, 64 * 1024] {
    let mut parser = Parser::new();
    assert!(parser.set_events_capacity(capacity));
    parser.max_fields_count = usize::MAX;
    parser.active_events = EVENT_ACTIVE_ON_HEADER_VALUE
      | milo_parser::EVENT_ACTIVE_ON_HEADERS
      | milo_parser::EVENT_ACTIVE_ON_DATA
      | milo_parser::EVENT_ACTIVE_ON_BODY
      | milo_parser::EVENT_ACTIVE_ON_MESSAGE_COMPLETE;

    // Fill with range records, leaving too little room for HEADERS metadata.
    let value_count = (capacity - 7) / 9;
    let message = format!(
      "POST / HTTP/1.1\r\n{}Content-Length: 1\r\n\r\nx",
      "X:a\r\n".repeat(value_count - 1)
    );
    let consumed = parser.parse(message.as_bytes());
    assert_eq!(consumed, message.len() - 3);
    assert_eq!(&message.as_bytes()[consumed..], b"\r\nx");
    assert_eq!(parser.state, STATE_HEADER);
    assert_eq!(parser.error_code, ERROR_NONE);
    for event in parser.events()[..value_count * 9].chunks_exact(9) {
      assert_eq!(event[0], milo_parser::EVENT_HEADER_VALUE);
    }
    assert_eq!(parser.events()[value_count * 9], EVENT_END);

    // The small buffer may split metadata and body into separate batches.
    let mut offset = consumed;
    let mut received = Vec::new();
    while offset < message.len() || parser.continue_without_data {
      let parsed = parser.parse(&message.as_bytes()[offset..]);
      assert_eq!(parser.error_code, ERROR_NONE);
      let mut cursor = 0;
      while parser.events()[cursor] != EVENT_END {
        let event = parser.events()[cursor];
        received.push(event);
        cursor += if event == EVENT_HEADERS { 19 } else { 9 };
        assert!(cursor < capacity);
      }
      assert!(parsed > 0 || cursor > 0);
      offset += parsed;
    }
    assert_eq!(
      received,
      [
        EVENT_HEADERS,
        milo_parser::EVENT_DATA,
        milo_parser::EVENT_BODY,
        EVENT_MESSAGE_COMPLETE,
      ]
    );
    assert_eq!(parser.state, STATE_START);
  }
}

#[test]
fn basic_event_range_following_reserve() {
  fn count_events(parser: &Parser, counts: &mut [usize; 256]) -> usize {
    let mut cursor = 0;
    while parser.events()[cursor] != EVENT_END {
      let event = parser.events()[cursor];
      counts[event as usize] += 1;
      cursor += 9;
      assert!(cursor < parser.events_capacity());
    }
    cursor
  }

  for request in [
    &b"POST / HTTP/1.1\r\nContent-Length: 1\r\n\r\nx"[..],
    &b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nTrailer: X-Foo\r\n\r\n1;a=b;c\r\nx\r\n0;d=e;f=g\r\nX-Foo: bar\r\n\r\n"[..],
    &b"HTTP/1.1 204 No Content\r\nX-Foo: bar\r\n\r\n"[..],
  ] {
    for active in [
      // Metadata suspension and debug tracing are outside the range groups.
      EVENT_ACTIVE_ALL & !(milo_parser::EVENT_ACTIVE_ON_HEADERS | milo_parser::EVENT_ACTIVE_ON_STATE_CHANGE),
      milo_parser::EVENT_ACTIVE_ON_URL | milo_parser::EVENT_ACTIVE_ON_PROTOCOL | milo_parser::EVENT_ACTIVE_ON_VERSION,
      milo_parser::EVENT_ACTIVE_ON_PROTOCOL
        | milo_parser::EVENT_ACTIVE_ON_VERSION
        | milo_parser::EVENT_ACTIVE_ON_STATUS
        | milo_parser::EVENT_ACTIVE_ON_REASON,
      milo_parser::EVENT_ACTIVE_ON_CHUNK_EXTENSION_VALUE | milo_parser::EVENT_ACTIVE_ON_BODY,
      milo_parser::EVENT_ACTIVE_ON_CHUNK | milo_parser::EVENT_ACTIVE_ON_DATA,
      milo_parser::EVENT_ACTIVE_ON_TRAILER_NAME | milo_parser::EVENT_ACTIVE_ON_TRAILER_VALUE,
    ] {
      let mut reference = Parser::new();
      reference.active_events = active;
      assert_eq!(reference.parse(request), request.len());
      let mut expected = [0; 256];
      count_events(&reference, &mut expected);

      for capacity in 64..100 {
        let mut parser = Parser::new();
        assert!(parser.set_events_capacity(capacity));
        parser.active_events = active;
        let input = request.repeat(20);
        let mut consumed = 0;
        let mut counts = [0; 256];
        while consumed < input.len() || parser.continue_without_data {
          let previous_state = parser.state;
          let parsed = parser.parse(&input[consumed..]);
          assert_eq!(parser.error_code, ERROR_NONE, "{}", parser.error_description_str());
          let used = count_events(&parser, &mut counts);
          assert!(parsed > 0 || used > 0 || parser.state != previous_state);
          consumed += parsed;
        }
        for (actual, single) in counts.iter().zip(expected) {
          assert_eq!(*actual, single * 20, "capacity {capacity}, active {active}");
        }
        assert_eq!(parser.state, STATE_START);
      }
    }
  }
}

#[test]
fn basic_event_buffer_resize_rejected_during_callback() {
  extern "C" fn on_method(parser: &mut Parser, _at: usize, _len: usize) {
    assert!(!parser.set_events_capacity(16 * 1024));
    // SAFETY: The callback has a live parser; the FFI setter rejects replay.
    unsafe {
      assert!(!milo_parser::milo_set_events_capacity(parser, 32 * 1024));
    }
  }

  let mut parser = Parser::new();
  parser.callbacks.on_method = on_method;
  parser.active_callbacks = milo_parser::CALLBACK_ACTIVE_ON_METHOD;
  let request = b"GET / HTTP/1.1\r\n\r\n";
  assert_eq!(parser.parse(request), request.len());
  assert_eq!(parser.events_capacity(), 64 * 1024);
}

#[test]
fn basic_event_buffer_full_stops_parsing() {
  let mut parser = milo_parser::Parser::new();
  parser.max_fields_bytes = usize::MAX;
  parser.max_fields_count = usize::MAX;
  parser.autodetect = false;
  parser.is_request = false;
  parser.active_events = EVENT_ACTIVE_ON_HEADER_NAME | EVENT_ACTIVE_ON_HEADER_VALUE;

  let mut message = String::from("HTTP/1.1 200 OK\r\n");
  for i in 0..4000 {
    message.push_str(&format!("Header{i}: value\r\n"));
  }
  message.push_str("\r\n");

  let consumed = parser.parse(message.as_ref());
  assert!(consumed < message.len());
  assert!(!parser.paused);
  assert_eq!(parser.error_code, ERROR_NONE);
}

#[test]
fn basic_event_buffer_suspension_preserves_header_atomicity() {
  for framing in [
    "Content-Length: 1\r\n\r\nx",
    "Transfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
  ] {
    let mut parser = milo_parser::Parser::new();
    parser.max_fields_count = usize::MAX;
    parser.autodetect = false;
    parser.is_request = true;
    parser.active_events = EVENT_ACTIVE_ON_HEADER_NAME | EVENT_ACTIVE_ON_HEADER_VALUE;

    // Two range events use 18 bytes per header. This fills the 64 KiB event
    // buffer so the next name fits but its value does not.
    let message = format!("POST / HTTP/1.1\r\n{}{}", "X:a\r\n".repeat(3640), framing);
    let consumed = parser.parse(message.as_bytes());

    assert!(consumed < message.len());
    assert!(!parser.has_content_length);
    assert!(!parser.has_transfer_encoding);
    assert!(!parser.has_chunked_transfer_encoding);
    assert_eq!(parser.error_code, ERROR_NONE);

    let remaining = &message.as_bytes()[consumed..];
    assert_eq!(parser.parse(remaining), remaining.len());
    assert_eq!(parser.state, STATE_START);
    assert_eq!(parser.error_code, ERROR_NONE);
  }
}

#[test]
fn basic_sample_multiple_responses() {
  let mut parser = create_parser();

  let message = http(
    r#"
        HTTP/1.1 200 OK\r\n
        Header1: Value1\r\n
        Header2: Value2\r\n
        Content-Length: 3\r\n
        \r\n
        abc\r\n\r\n
        HTTP/1.1 200 OK\r\n
        Header1: Value1\r\n
        Header2: Value2\r\n
        Content-Length: 3\r\n
        \r\n
        abc\r\n
        HTTP/1.1 200 OK\r\n
        Header1: Value1\r\n
        Header2: Value2\r\n
        Content-Length: 3\r\n
        \r\n
        abc\r\n\r\n
      "#,
  );

  parse(&mut parser, &message);
  assert_ne!(parser.state, STATE_ERROR);
}

#[test]
fn basic_trailers() {
  let mut parser = create_parser();

  let message = http(
    r#"
        POST /chunked_w_unicorns_after_length HTTP/1.1\r\n
        Transfer-Encoding: chunked\r\n
        Trailer: x-host,x-cache-control\r\n
        \r\n
        5;ilovew3;somuchlove="arethesepara\"metersfor";another="1111\"2222\"3333"\r\n
        hello\r\n
        7;blahblah;blah;somuchlove="arethesepara"\r\n
        \s world\r\n
        0\r\n
        X-Host: example.com\r\n
        X-Cache-Control: private\r\n\r\n
      "#,
  );

  parse(&mut parser, &message);
  assert_ne!(parser.state, STATE_ERROR);
}

#[test]
fn basic_incomplete_body() {
  let mut parser = create_parser();

  let sample1 = http(r#"POST / HTTP/1.1\r\nContent-Length:10\r\n\r\n12345"#);
  let sample2 = http(r#"67"#);
  let sample3 = http(r#"890\r\n"#);

  let consumed1 = parse(&mut parser, &sample1);
  assert_eq!(consumed1, sample1.len());
  let consumed2 = parse(&mut parser, &sample2);
  assert_eq!(consumed2, sample2.len());
  let consumed3 = parse(&mut parser, &sample3);
  assert_eq!(consumed3, sample3.len());

  assert_ne!(parser.state, STATE_ERROR);
}

#[test]
fn basic_incomplete_chunk() {
  let mut parser = create_parser();

  let sample1 = http(r#"POST / HTTP/1.1\r\nTransfer-Encoding:chunked\r\nTrailer: x-foo\r\n\r\na\r\n12345"#);
  let sample2 = http(r#"67"#);
  let sample3 = http(r#"890\r\n0\r\nx-foo:value\r\n\r\n"#);

  let consumed1 = parse(&mut parser, &sample1);
  assert_eq!(consumed1, sample1.len());
  let consumed2 = parse(&mut parser, &sample2);
  assert_eq!(consumed2, sample2.len());
  let consumed3 = parse(&mut parser, &sample3);
  assert_eq!(consumed3, sample3.len());

  assert_ne!(parser.state, STATE_ERROR);
}

#[test]
fn basic_connection_header() {
  let mut parser = create_parser();

  let close_connection = http(
    r#"
        PUT /url HTTP/1.1\r\n
        Content-Length: 3\r\n
        Connection: close\r\n
        \r\n
        abc
      "#,
  );

  parse(&mut parser, &close_connection);
  assert_eq!(parser.state, STATE_FINISH);

  parser.reset(false);

  let keep_alive_connection = http(
    r#"
        PUT /url HTTP/1.1\r\n
        Content-Length: 3\r\n
        \r\n
        abc
      "#,
  );

  parse(&mut parser, &keep_alive_connection);

  assert_eq!(parser.state, STATE_START);
}

#[test]
fn basic_pause_and_resume() {
  let mut parser = create_parser();

  let sample1 = http(
    r#"
        PUT /url HTTP/1.1\r\n
        Content-Length: 3\r\n
      "#,
  );
  let sample2 = http(r#"\r\nabc"#);

  assert_eq!(parser.paused, false);

  let consumed1 = parse(&mut parser, &sample1);
  assert_eq!(consumed1, sample1.len());

  assert_eq!(parser.paused, false);
  parser.pause();
  assert_eq!(parser.paused, true);

  let consumed3 = parse(&mut parser, &sample2);
  assert_eq!(consumed3, 0);

  assert_eq!(parser.paused, true);
  parser.resume();
  assert_eq!(parser.paused, false);

  let consumed4 = parse(&mut parser, &sample2);
  assert_eq!(consumed4, sample2.len());
  assert_eq!(parser.paused, false);

  assert_ne!(parser.state, STATE_ERROR);
}

#[test]
fn basic_restart() {
  let mut parser = create_parser();
  parser.autodetect = false;
  parser.is_request = false;

  let response = http(
    r#"
        HTTP/1.1 200 OK\r\n
        Header1: Value1\r\n
        Header2: Value2\r\n
        Content-Length: 3\r\n
        \r\n
        abc\r\n\r\n
        HTTP/1.1 200 OK\r\n
        Header1: Value1\r\n
        Header2: Value2\r\n
        Content-Length: 3\r\n
        \r\n
        abc\r\n
        HTTP/1.1 200 OK\r\n
        Header1: Value1\r\n
        Header2: Value2\r\n
        Content-Length: 3\r\n
        \r\n
        abc
      "#,
  );

  let request = http(
    r#"
        PUT /url HTTP/1.1\r\n
        Content-Length: 3\r\n
        Connection: keep-alive\r\n
        \r\n
        abc
      "#,
  );

  parse(&mut parser, &response);
  assert_eq!(parser.state, STATE_START);

  parser.autodetect = false;
  parser.is_request = true;
  parser.reset(false);

  parse(&mut parser, &request);
  assert_eq!(parser.state, STATE_START);
}

#[test]
fn basic_finish_logic() {
  let mut parser = create_parser();

  assert_eq!(parser.state, STATE_START);
  parser.finish();
  assert_eq!(parser.state, STATE_FINISH);

  parser.reset(false);

  let close_connection = http(
    r#"
        PUT /url HTTP/1.1\r\n
        Content-Length: 3\r\n
        Connection: close\r\n
        \r\n
        abc
      "#,
  );

  parse(&mut parser, &close_connection);
  assert_eq!(parser.state, STATE_FINISH);
  parser.finish();
  assert_eq!(parser.state, STATE_FINISH);

  parser.reset(false);

  let keep_alive_connection = http(
    r#"
        PUT /url HTTP/1.1\r\n
        Content-Length: 3\r\n
        \r\n
        abc
      "#,
  );

  parse(&mut parser, &keep_alive_connection);
  assert_eq!(parser.state, STATE_START);
  parser.finish();
  assert_eq!(parser.state, STATE_FINISH);

  parser.reset(false);

  let incomplete = http(
    r#"
        PUT /url HTTP/1.1\r\n
      "#,
  );

  parse(&mut parser, &incomplete);

  assert_eq!(parser.state, STATE_HEADER);
  parser.finish();
  assert_eq!(parser.state, STATE_ERROR);
}

#[test]
fn basic_finish_rejects_truncated_start_lines() {
  for (input, autodetect) in [
    (b"G".as_slice(), true),
    (b"GET / HTTP/1.", true),
    (b"HTTP/1.1 20", true),
    (b"HTTP", false),
  ] {
    let mut parser = Parser::new();
    parser.autodetect = autodetect;
    assert_eq!(parser.parse(input), 0);
    parser.finish();
    assert_eq!(parser.state, STATE_ERROR);
    assert_eq!(parser.error_code, ERROR_UNEXPECTED_EOF);
  }
}

#[test]
fn basic_finish_remembers_pending_autodetect_prefix() {
  let request = b"GET / HTTP/1.1\r\n\r\n";

  for managed in [false, true] {
    for prefix in [b"HT".as_slice(), b"\r"] {
      let mut parser = Parser::new();
      parser.manage_unconsumed = managed;
      assert_eq!(parser.parse(&[request.as_slice(), prefix].concat()), request.len());
      assert_eq!(parser.state, STATE_START);
      assert_eq!(parser.parse(b""), 0);
      parser.finish();
      assert_eq!(parser.state, STATE_ERROR);
      assert_eq!(parser.error_code, ERROR_UNEXPECTED_EOF);

      parser.reset(true);
      parser.finish();
      assert_eq!(parser.state, STATE_FINISH);
    }
  }
}

#[test]
fn basic_finish_accepts_resolved_autodetect_prefix() {
  for (prefix, suffix) in [
    (b"\r".as_slice(), b"\n".as_slice()),
    (b"HTTP".as_slice(), b"/1.1 204 No Content\r\n\r\n".as_slice()),
  ] {
    for managed in [false, true] {
      let mut parser = Parser::new();
      parser.manage_unconsumed = managed;
      assert_eq!(parser.parse(prefix), 0);
      let input = if managed {
        suffix.to_vec()
      } else {
        [prefix, suffix].concat()
      };
      assert_eq!(parser.parse(&input), prefix.len() + suffix.len());
      assert_eq!(parser.state, STATE_START);
      parser.finish();
      assert_eq!(parser.state, STATE_FINISH);
    }
  }
}

#[test]
fn basic_empty_fields() {
  let mut parser = create_parser();

  let message = http(
    r#"
        POST / HTTP/1.1\r\n
        Transfer-Encoding: chunked\r\n
        Content-Type: \r\n
        Trailer: x-host\r\n
        \r\n
        0\r\n
        X-Host:\r\n\r\n
      "#,
  );

  parse(&mut parser, &message);
  assert_ne!(parser.state, STATE_ERROR);
}

#[test]
fn basic_space_after_header_name() {
  let mut parser = create_parser();

  let message = http(
    r#"
        PUT /url HTTP/1.1\r\n
        Content-Length : 3\r\n
        \r\n
        abc\r\n\r\n
      "#,
  );

  parse(&mut parser, &message);
  assert_eq!(parser.state, STATE_ERROR);
}

#[test]
fn basic_response_204_has_no_body() {
  let mut parser = create_parser();
  parser.autodetect = false;
  parser.is_request = false;

  let message = http(
    r#"
        HTTP/1.1 204 No content\r\n\r\n
        HTTP/1.1 200 OK\r\n
        Content-Length: 2\r\n
        \r\n
        ok
      "#,
  );

  parse(&mut parser, &message);
  assert_eq!(parser.state, STATE_START);
}
