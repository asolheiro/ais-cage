use std::collections::VecDeque;

/// Acumula bytes brutos recebidos do PTY e os expõe como linhas de texto para a TUI.
///
/// Mantém um limite máximo de linhas para evitar crescimento ilimitado de memória.
pub struct PtyBuffer {
    /// Linhas já completas (terminadas em `\n` ou `\r\n`).
    lines: VecDeque<String>,
    /// Bytes parciais do final do stream (ainda sem `\n`).
    partial: Vec<u8>,
    max_lines: usize,
}

impl PtyBuffer {
    pub fn new(max_lines: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            partial: Vec::new(),
            max_lines,
        }
    }

    /// Processa um chunk de bytes recebidos do PTY.
    pub fn push(&mut self, data: &[u8]) {
        self.partial.extend_from_slice(data);

        // Separa o buffer em linhas completas deixando o restante em `partial`
        while let Some(pos) = self.partial.iter().position(|&b| b == b'\n') {
            let line_bytes = self.partial.drain(..=pos).collect::<Vec<_>>();
            let line = String::from_utf8_lossy(&line_bytes)
                .trim_end_matches(['\r', '\n'])
                .to_string();
            self.lines.push_back(line);

            if self.lines.len() > self.max_lines {
                self.lines.pop_front();
            }
        }
    }

    /// Retorna todas as linhas completas acumuladas.
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(String::as_str)
    }

    /// Retorna a linha parcial atual (sem `\n` final) para exibição ao vivo.
    pub fn partial_line(&self) -> Option<&str> {
        if self.partial.is_empty() {
            None
        } else {
            std::str::from_utf8(&self.partial).ok()
        }
    }

    /// Número de linhas completas acumuladas.
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Remove todo o conteúdo (equivalente a `/clear`).
    pub fn clear(&mut self) {
        self.lines.clear();
        self.partial.clear();
    }

    /// Retorna as últimas `n` linhas (para renderização com scroll implícito).
    pub fn last_lines(&self, n: usize) -> impl Iterator<Item = &str> {
        let skip = self.lines.len().saturating_sub(n);
        self.lines.iter().skip(skip).map(String::as_str)
    }
}

impl Default for PtyBuffer {
    fn default() -> Self {
        Self::new(10_000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_single_line() {
        let mut buf = PtyBuffer::new(100);
        buf.push(b"hello\n");
        assert_eq!(buf.line_count(), 1);
        assert_eq!(buf.lines().next(), Some("hello"));
    }

    #[test]
    fn push_multiple_lines_in_one_chunk() {
        let mut buf = PtyBuffer::new(100);
        buf.push(b"linha1\nlinha2\nlinha3\n");
        assert_eq!(buf.line_count(), 3);
        let lines: Vec<_> = buf.lines().collect();
        assert_eq!(lines, ["linha1", "linha2", "linha3"]);
    }

    #[test]
    fn partial_line_without_newline() {
        let mut buf = PtyBuffer::new(100);
        buf.push(b"incompleto");
        assert_eq!(buf.line_count(), 0);
        assert_eq!(buf.partial_line(), Some("incompleto"));
    }

    #[test]
    fn partial_becomes_line_on_newline() {
        let mut buf = PtyBuffer::new(100);
        buf.push(b"parte1");
        buf.push(b" parte2\n");
        assert_eq!(buf.line_count(), 1);
        assert_eq!(buf.lines().next(), Some("parte1 parte2"));
        assert_eq!(buf.partial_line(), None);
    }

    #[test]
    fn crlf_stripped() {
        let mut buf = PtyBuffer::new(100);
        buf.push(b"linha\r\n");
        assert_eq!(buf.lines().next(), Some("linha"));
    }

    #[test]
    fn max_lines_evicts_oldest() {
        let mut buf = PtyBuffer::new(3);
        buf.push(b"a\nb\nc\nd\n");
        assert_eq!(buf.line_count(), 3);
        let lines: Vec<_> = buf.lines().collect();
        assert_eq!(lines, ["b", "c", "d"]);
    }

    #[test]
    fn clear_resets_all() {
        let mut buf = PtyBuffer::new(100);
        buf.push(b"linha\nincompleto");
        buf.clear();
        assert_eq!(buf.line_count(), 0);
        assert_eq!(buf.partial_line(), None);
    }

    #[test]
    fn last_lines_returns_tail() {
        let mut buf = PtyBuffer::new(100);
        buf.push(b"a\nb\nc\nd\ne\n");
        let tail: Vec<_> = buf.last_lines(3).collect();
        assert_eq!(tail, ["c", "d", "e"]);
    }

    #[test]
    fn last_lines_n_larger_than_count() {
        let mut buf = PtyBuffer::new(100);
        buf.push(b"a\nb\n");
        let tail: Vec<_> = buf.last_lines(10).collect();
        assert_eq!(tail.len(), 2);
    }

    #[test]
    fn empty_buffer_partial_is_none() {
        let buf = PtyBuffer::new(100);
        assert_eq!(buf.partial_line(), None);
    }

    #[test]
    fn chunked_push_assembles_lines() {
        let mut buf = PtyBuffer::new(100);
        buf.push(b"hel");
        buf.push(b"lo");
        buf.push(b"\nwor");
        buf.push(b"ld\n");
        let lines: Vec<_> = buf.lines().collect();
        assert_eq!(lines, ["hello", "world"]);
    }
}
