//! A small server-sent events parser (the subset the Anthropic stream uses): `event:`
//! and `data:` fields, events separated by a blank line, LF or CRLF line ends, comments
//! (`:`) ignored. Bytes are buffered until a whole event arrived, so a chunk boundary in
//! the middle of a UTF-8 character or a line is fine.

/// One event: its name (`message` when the stream gave none) and its data lines joined
/// with `\n`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub name: String,
    pub data: String,
}

/// Cap on one buffered event, so a broken stream can't grow memory without bound.
const MAX_EVENT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Default)]
pub struct Parser {
    buffer: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SseError {
    #[error("an event is larger than {MAX_EVENT_BYTES} bytes")]
    TooLarge,
    #[error("an event is not valid UTF-8")]
    NotUtf8,
}

impl Parser {
    /// Adds a chunk and returns the events it completed.
    pub fn feed(&mut self, chunk: &[u8]) -> Result<Vec<Event>, SseError> {
        self.buffer.extend_from_slice(chunk);
        let mut events = Vec::new();
        while let Some((end, separator)) = find_event_end(&self.buffer) {
            let raw: Vec<u8> = self.buffer.drain(..end + separator).collect();
            let text = std::str::from_utf8(&raw[..end]).map_err(|_| SseError::NotUtf8)?;
            if let Some(event) = parse_event(text) {
                events.push(event);
            }
        }
        if self.buffer.len() > MAX_EVENT_BYTES {
            return Err(SseError::TooLarge);
        }
        Ok(events)
    }

    /// Whether bytes of an unfinished event are left (the stream ended mid-event).
    pub fn has_partial(&self) -> bool {
        self.buffer.iter().any(|b| !b.is_ascii_whitespace())
    }
}

/// Position and length of the first blank-line separator.
fn find_event_end(buffer: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i < buffer.len() {
        if buffer[i] == b'\n' {
            match buffer.get(i + 1) {
                Some(b'\n') => return Some((i, 2)),
                Some(b'\r') if buffer.get(i + 2) == Some(&b'\n') => return Some((i, 3)),
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn parse_event(text: &str) -> Option<Event> {
    let mut name = None;
    let mut data: Option<String> = None;
    for line in text.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() || line.starts_with(':') {
            continue;
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "event" => name = Some(value.to_string()),
            "data" => match &mut data {
                Some(d) => {
                    d.push('\n');
                    d.push_str(value);
                }
                None => data = Some(value.to_string()),
            },
            _ => {}
        }
    }
    let data = data?;
    Some(Event {
        name: name.unwrap_or_else(|| "message".into()),
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_named_events_across_chunks() {
        let mut parser = Parser::default();
        assert!(
            parser
                .feed(b"event: ping\ndata: {\"type\"")
                .unwrap()
                .is_empty()
        );
        let events = parser
            .feed(b": \"ping\"}\n\nevent: message_stop\r\ndata: {}\r\n\r\n")
            .unwrap();
        assert_eq!(
            events,
            vec![
                Event {
                    name: "ping".into(),
                    data: "{\"type\": \"ping\"}".into()
                },
                Event {
                    name: "message_stop".into(),
                    data: "{}".into()
                }
            ]
        );
        assert!(!parser.has_partial());
    }

    #[test]
    fn utf8_split_in_the_middle_of_a_character() {
        let text = "event: x\ndata: \"Exalté\"\n\n".as_bytes();
        let split = text.iter().position(|&b| b == 0xc3).unwrap() + 1;
        let mut parser = Parser::default();
        assert!(parser.feed(&text[..split]).unwrap().is_empty());
        let events = parser.feed(&text[split..]).unwrap();
        assert_eq!(events[0].data, "\"Exalté\"");
    }

    #[test]
    fn comments_multiline_data_and_events_without_data() {
        let mut parser = Parser::default();
        let events = parser
            .feed(b": keep-alive\n\nevent: a\ndata: 1\ndata: 2\n\nevent: empty\n\n")
            .unwrap();
        assert_eq!(
            events,
            vec![Event {
                name: "a".into(),
                data: "1\n2".into()
            }]
        );
    }

    #[test]
    fn partial_event_is_reported() {
        let mut parser = Parser::default();
        parser.feed(b"event: message_delta\ndata: {").unwrap();
        assert!(parser.has_partial());
    }

    #[test]
    fn invalid_utf8_is_an_error() {
        let mut parser = Parser::default();
        assert_eq!(parser.feed(b"data: \xff\xfe\n\n"), Err(SseError::NotUtf8));
    }
}
