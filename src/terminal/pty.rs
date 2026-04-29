/// Dimensões do terminal em colunas e linhas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PtySize {
    pub cols: u16,
    pub rows: u16,
}

impl PtySize {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self { cols, rows }
    }

    /// Converte para o tipo nativo do `portable-pty`.
    pub fn to_portable(&self) -> portable_pty::PtySize {
        portable_pty::PtySize {
            cols: self.cols,
            rows: self.rows,
            pixel_width: 0,
            pixel_height: 0,
        }
    }
}

impl Default for PtySize {
    fn default() -> Self {
        Self {
            cols: 220,
            rows: 50,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pty_size_default_values() {
        let s = PtySize::default();
        assert_eq!(s.cols, 220);
        assert_eq!(s.rows, 50);
    }

    #[test]
    fn pty_size_custom() {
        let s = PtySize::new(120, 40);
        assert_eq!(s.cols, 120);
        assert_eq!(s.rows, 40);
    }

    #[test]
    fn pty_size_to_portable_preserves_dimensions() {
        let s = PtySize::new(80, 24);
        let p = s.to_portable();
        assert_eq!(p.cols, 80);
        assert_eq!(p.rows, 24);
        assert_eq!(p.pixel_width, 0);
        assert_eq!(p.pixel_height, 0);
    }

    #[test]
    fn pty_size_eq() {
        assert_eq!(PtySize::new(80, 24), PtySize::new(80, 24));
        assert_ne!(PtySize::new(80, 24), PtySize::new(120, 40));
    }
}
