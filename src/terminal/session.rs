use portable_pty::{CommandBuilder, NativePtySystem, PtySystem};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

use super::{PtySize, Result, TerminalError};

/// Evento emitido pela sessão PTY para o consumidor (ex.: camada TUI).
#[derive(Debug)]
pub enum SessionEvent {
    /// Bytes recebidos do processo (saída do terminal).
    Output(Vec<u8>),
    /// Processo encerrou com o código dado.
    Exited(u32),
}

/// Uma sessão PTY ativa conectada a um processo filho.
///
/// Internamente mantém:
/// - Um par master/slave PTY
/// - Um processo filho rodando dentro do PTY
/// - Um canal `mpsc` para enviar eventos de saída ao consumidor
/// - Um writer compartilhado para injetar input no processo
pub struct PtySession {
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    master: Box<dyn portable_pty::MasterPty + Send>,
    event_rx: mpsc::Receiver<SessionEvent>,
    closed: bool,
}

impl PtySession {
    /// Abre um PTY e lança o comando especificado dentro dele.
    ///
    /// `event_tx` não é exposto diretamente; os eventos são lidos via `next_event()`.
    pub fn spawn(cmd: CommandBuilder, size: PtySize) -> Result<Self> {
        let pty_system = NativePtySystem::default();

        let pair = pty_system
            .openpty(size.to_portable())
            .map_err(|e| TerminalError::Pty(e.to_string()))?;

        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| TerminalError::Pty(e.to_string()))?;

        // O slave deve ser descartado no processo pai após o fork para que EOF
        // seja detectado corretamente quando o processo filho encerrar.
        drop(pair.slave);

        let writer = pair
            .master
            .take_writer()
            .map_err(|e| TerminalError::Pty(e.to_string()))?;

        let writer = Arc::new(Mutex::new(writer));

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| TerminalError::Pty(e.to_string()))?;

        let (event_tx, event_rx) = mpsc::channel::<SessionEvent>(256);

        // Thread de leitura: lê bytes do PTY master e os envia pelo canal.
        let tx_clone = event_tx.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => {
                        debug!("PTY reader: EOF");
                        break;
                    }
                    Ok(n) => {
                        let data = buf[..n].to_vec();
                        debug!(bytes = n, "PTY reader: dados recebidos");
                        if tx_clone.blocking_send(SessionEvent::Output(data)).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        warn!(error = %e, "PTY reader: erro de leitura");
                        break;
                    }
                }
            }
        });

        // Thread de espera: aguarda o processo encerrar e emite SessionEvent::Exited.
        std::thread::spawn(move || {
            let exit_status = child.wait();
            let code = exit_status
                .map(|s| if s.success() { 0u32 } else { 1u32 })
                .unwrap_or(1);
            info!(exit_code = code, "processo filho encerrou");
            let _ = event_tx.blocking_send(SessionEvent::Exited(code));
        });

        Ok(Self {
            writer,
            master: pair.master,
            event_rx,
            closed: false,
        })
    }

    /// Envia bytes para o processo (input do usuário).
    pub fn write(&self, data: &[u8]) -> Result<()> {
        if self.closed {
            return Err(TerminalError::SessionClosed);
        }
        self.writer
            .lock()
            .unwrap()
            .write_all(data)
            .map_err(TerminalError::Io)
    }

    /// Redimensiona o PTY. Deve ser chamado ao redimensionar a janela TUI.
    pub fn resize(&self, size: PtySize) -> Result<()> {
        self.master
            .resize(size.to_portable())
            .map_err(|e| TerminalError::Pty(e.to_string()))
    }

    /// Recebe o próximo evento da sessão (não-bloqueante via `try_recv`).
    pub fn try_next_event(&mut self) -> Option<SessionEvent> {
        self.event_rx.try_recv().ok()
    }

    /// Recebe o próximo evento aguardando de forma assíncrona.
    pub async fn next_event(&mut self) -> Option<SessionEvent> {
        self.event_rx.recv().await
    }

    /// Marca a sessão como encerrada. Chamadas subsequentes a `write` retornam erro.
    pub fn close(&mut self) {
        self.closed = true;
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn echo_cmd(msg: &str) -> CommandBuilder {
        let mut cmd = CommandBuilder::new("sh");
        cmd.args(["-c", &format!("echo {msg}")]);
        cmd
    }

    #[test]
    fn spawn_echo_and_receive_output() {
        let mut session =
            PtySession::spawn(echo_cmd("ola-ais-cage"), PtySize::default()).expect("spawn falhou");

        // Aguarda saída com timeout simples via loop
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let mut output = Vec::new();

        while std::time::Instant::now() < deadline {
            while let Some(event) = session.try_next_event() {
                match event {
                    SessionEvent::Output(data) => output.extend_from_slice(&data),
                    SessionEvent::Exited(_) => {}
                }
            }
            if !output.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }

        let text = String::from_utf8_lossy(&output);
        assert!(
            text.contains("ola-ais-cage"),
            "saída esperada não encontrada, recebido: {text:?}"
        );
    }

    #[test]
    fn write_to_closed_session_is_error() {
        let mut session =
            PtySession::spawn(echo_cmd("x"), PtySize::default()).expect("spawn falhou");
        session.close();
        let err = session.write(b"qualquer coisa").unwrap_err();
        assert!(matches!(err, TerminalError::SessionClosed));
    }

    #[test]
    fn is_closed_reflects_state() {
        let mut session =
            PtySession::spawn(echo_cmd("x"), PtySize::default()).expect("spawn falhou");
        assert!(!session.is_closed());
        session.close();
        assert!(session.is_closed());
    }

    #[test]
    fn resize_does_not_error_on_active_session() {
        let session = PtySession::spawn(echo_cmd("x"), PtySize::default()).expect("spawn falhou");
        session
            .resize(PtySize::new(120, 40))
            .expect("resize falhou");
    }

    #[test]
    fn write_sends_input_to_process() {
        // Processo que lê stdin e ecoa de volta
        let mut cmd = CommandBuilder::new("sh");
        cmd.args(["-c", "read line; echo got:$line"]);

        let mut session = PtySession::spawn(cmd, PtySize::default()).expect("spawn falhou");

        session.write(b"hello\n").expect("write falhou");

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let mut output = Vec::new();

        while std::time::Instant::now() < deadline {
            while let Some(event) = session.try_next_event() {
                if let SessionEvent::Output(data) = event {
                    output.extend_from_slice(&data);
                }
            }
            if output.windows(b"got:".len()).any(|w| w == b"got:") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }

        let text = String::from_utf8_lossy(&output);
        assert!(
            text.contains("got:hello") || text.contains("got:"),
            "echo de input não encontrado, recebido: {text:?}"
        );
    }

    // Testes que requerem ambiente Unix (PTY não disponível em contextos sem tty no Windows CI)
    #[cfg(unix)]
    #[test]
    fn spawn_invalid_command_is_error() {
        let cmd = CommandBuilder::new("comando-que-nao-existe-ais-cage-xyz");
        let result = PtySession::spawn(cmd, PtySize::default());
        assert!(result.is_err(), "spawn de comando inválido deveria falhar");
    }
}
