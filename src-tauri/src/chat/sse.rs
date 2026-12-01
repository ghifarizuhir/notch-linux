#[derive(Default)]
pub struct SseDecoder {
    buffer: Vec<u8>,
}

fn find(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    bytes
        .windows(needle.len())
        .position(|window| window == needle)
}

impl SseDecoder {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        self.buffer.extend_from_slice(chunk);
        let mut payloads = Vec::new();

        loop {
            let lf = find(&self.buffer, b"\n\n");
            let crlf = find(&self.buffer, b"\r\n\r\n");
            let (index, separator_len) = match (lf, crlf) {
                (None, None) => break,
                (Some(index), None) => (index, 2),
                (None, Some(index)) => (index, 4),
                (Some(lf), Some(crlf)) if lf <= crlf => (lf, 2),
                (Some(_), Some(crlf)) => (crlf, 4),
            };

            let event: Vec<u8> = self.buffer.drain(..index + separator_len).collect();
            let text = String::from_utf8_lossy(&event[..index]);
            let mut data_lines = Vec::new();
            for line in text.lines() {
                let line = line.trim_end_matches('\r');
                if let Some(rest) = line.strip_prefix("data:") {
                    data_lines.push(rest.strip_prefix(' ').unwrap_or(rest));
                }
            }
            if !data_lines.is_empty() {
                payloads.push(data_lines.join("\n"));
            }
        }

        payloads
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_events_split_across_chunks_and_crlf() {
        let mut d = SseDecoder::default();
        assert_eq!(
            d.push(b"data: {\"a\":1}\n\ndata: {\"b\""),
            vec!["{\"a\":1}".to_string()]
        );
        assert_eq!(d.push(b":2}\r\n\r\n"), vec!["{\"b\":2}".to_string()]);
    }

    #[test]
    fn passes_through_done_and_ignores_other_fields() {
        let mut d = SseDecoder::default();
        assert_eq!(
            d.push(b"event: message\nid: 7\ndata: [DONE]\n\n"),
            vec!["[DONE]".to_string()]
        );
    }

    #[test]
    fn holds_an_incomplete_event_until_its_terminator() {
        let mut d = SseDecoder::default();
        assert!(d.push(b"data: {\"par").is_empty());
        assert_eq!(
            d.push(b"tial\":true}\n\n"),
            vec!["{\"partial\":true}".to_string()]
        );
    }

    #[test]
    fn keeps_multibyte_utf8_split_across_chunks() {
        let mut d = SseDecoder::default();
        let all = "data: {\"t\":\"é\"}\n\n".as_bytes();
        let cut = all.iter().position(|&b| b == 0xC3).unwrap() + 1;
        assert!(d.push(&all[..cut]).is_empty());
        assert_eq!(d.push(&all[cut..]), vec!["{\"t\":\"é\"}".to_string()]);
    }
}
