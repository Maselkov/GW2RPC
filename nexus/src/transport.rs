//! Connections that can be interrupted while they wait for the server.
//!
//! The web request library brings its own, but on Windows those keep waiting until their timeout.
//! Unloading the addon would freeze the game for that long.

use std::{
    io::{self, Read, Write},
    net::{Shutdown, TcpStream},
    sync::{Arc, Weak},
    time::Duration,
};
use ureq::{
    Error,
    unversioned::transport::{
        Buffers, ConnectionDetails, Connector, LazyBuffers, NextTimeout, ShutdownHandle, Transport,
        time,
    },
};

#[derive(Debug)]
pub struct TcpConnector;

impl Connector for TcpConnector {
    type Out = TcpTransport;

    fn connect(
        &self,
        details: &ConnectionDetails,
        _chained: Option<()>,
    ) -> Result<Option<TcpTransport>, Error> {
        let mut result = Err(Error::HostNotFound);

        for address in &details.addrs {
            // Shared, so that several unreachable addresses do not add up.
            let timeout = remaining(details.timeout)?
                .map(|timeout| timeout / details.addrs.len() as u32)
                .unwrap_or(Duration::MAX);

            result = TcpStream::connect_timeout(address, timeout)
                .map_err(|e| to_error(e, details.timeout));

            if result.is_ok() {
                break;
            }
        }

        let stream = Arc::new(InterruptibleStream(result?));
        let handle: Weak<dyn ShutdownHandle> = Arc::<InterruptibleStream>::downgrade(&stream);
        (details.register_shutdown)(handle)?;

        let config = details.config;
        let buffers = LazyBuffers::new(config.input_buffer_size(), config.output_buffer_size());
        Ok(Some(TcpTransport { stream, buffers }))
    }
}

#[derive(Debug)]
struct InterruptibleStream(TcpStream);

impl ShutdownHandle for InterruptibleStream {
    fn shutdown(&self) {
        // Makes everything fail that starts from now on.
        let _ = self.0.shutdown(Shutdown::Both);

        // On Windows, something that is already waiting has to be cancelled as well.
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawSocket;
            use windows::Win32::{Foundation::HANDLE, System::IO::CancelIoEx};

            let socket = HANDLE(self.0.as_raw_socket() as _);
            // SAFETY: the socket is open as long as `self` exists.
            let _ = unsafe { CancelIoEx(socket, None) };
        }
    }
}

#[derive(Debug)]
pub struct TcpTransport {
    stream: Arc<InterruptibleStream>,
    buffers: LazyBuffers,
}

impl Transport for TcpTransport {
    fn buffers(&mut self) -> &mut dyn Buffers {
        &mut self.buffers
    }

    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), Error> {
        let mut stream = &self.stream.0;
        stream.set_write_timeout(remaining(timeout)?)?;

        stream
            .write_all(&self.buffers.output()[..amount])
            .map_err(|e| to_error(e, timeout))
    }

    fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, Error> {
        let mut stream = &self.stream.0;
        stream.set_read_timeout(remaining(timeout)?)?;

        let amount = stream
            .read(self.buffers.input_append_buf())
            .map_err(|e| to_error(e, timeout))?;

        self.buffers.input_appended(amount);
        Ok(amount > 0)
    }

    /// Whether a connection from an earlier request can still be used.
    fn is_open(&mut self) -> bool {
        let stream = &self.stream.0;

        // An idle connection has nothing to read, unless the server has closed it.
        let is_idle = stream.set_nonblocking(true).is_ok()
            && matches!(stream.peek(&mut [0]), Err(e) if e.kind() == io::ErrorKind::WouldBlock);

        stream.set_nonblocking(false).is_ok() && is_idle
    }
}

/// The time that is left, or nothing if there is no limit.
fn remaining(timeout: NextTimeout) -> Result<Option<Duration>, Error> {
    match timeout.after {
        time::Duration::Exact(Duration::ZERO) => Err(Error::Timeout(timeout.reason)),
        time::Duration::Exact(duration) => Ok(Some(duration)),
        time::Duration::NotHappening => Ok(None),
    }
}

fn to_error(error: io::Error, timeout: NextTimeout) -> Error {
    match error.kind() {
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => Error::Timeout(timeout.reason),
        _ => Error::Io(error),
    }
}
