//! A Wayland desktop's screens and windows. Wayland lets no program look at another's window, so
//! the desktop is asked, through its portal, to let the person choose one to share: its dialog
//! is the desktop's own, and what it gives is a PipeWire stream of what was chosen.
use super::{pipewire, InputKind, LiveInput, Newest, Opens, NOT_CHOSEN};
use anyhow::{anyhow, ensure, Context, Result};
use ashpd::{
    desktop::{
        screencast::{CursorMode, PersistMode, Screencast, SourceType},
        ResponseError, Session,
    },
    enumflags2::BitFlags,
    WindowIdentifier,
};
use futures_channel::oneshot;
use futures_util::{
    future::{select, Either},
    StreamExt,
};
use std::{
    os::fd::OwnedFd,
    pin::pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread::JoinHandle,
    time::Duration,
};

/// The desktop's leave to show what was chosen again without asking, while the app runs.
#[derive(Clone, Debug, Default)]
pub struct Leave(Arc<Mutex<Option<String>>>);

/// How long the desktop may take to say what it can share: long enough for its portal to start.
const PATIENCE: Duration = Duration::from_secs(8);

/// What this Wayland session can share, as the one choice that opens its dialog.
pub fn shared() -> Vec<LiveInput> {
    if !session() {
        return vec![];
    }
    // Asked from a thread of its own, since a portal that has hung never answers.
    let (send, answer) = mpsc::channel();
    std::thread::spawn(move || {
        let kinds =
            pollster::block_on(async { Screencast::new().await?.available_source_types().await });
        let _ = send.send(kinds);
    });
    let Ok(Ok(kinds)) = answer.recv_timeout(PATIENCE) else {
        return vec![];
    };
    let windows = kinds.contains(SourceType::Window);
    let name = match (kinds.contains(SourceType::Monitor), windows) {
        (true, true) => "Screen or window",
        (true, false) => "Screen",
        (false, true) => "Window",
        (false, false) => return vec![],
    };
    vec![LiveInput {
        name: name.into(),
        kind: InputKind::Shared,
        opens: Opens::Portal(Leave::default()),
    }]
}

/// Whether this is a Wayland session, whose windows X11's capture does not see.
pub fn session() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}

/// Something being shared. Dropping it stops the sharing, or takes its dialog away.
pub struct Shared {
    /// Dropped to stop.
    stop: Option<oneshot::Sender<()>>,
    asking: Option<JoinHandle<()>>,
    /// Whether the desktop, or the person through it, has stopped sharing.
    closed: Arc<AtomicBool>,
    stream: Option<pipewire::Stream>,
}

impl Shared {
    /// Asks what to share and starts showing it into `newest`, unless `cancel`led first.
    pub fn open(leave: &Leave, newest: &Newest, cancel: &AtomicBool) -> Result<Self> {
        let (stop, stopped) = oneshot::channel();
        let (send, chosen) = mpsc::channel();
        let closed = Arc::new(AtomicBool::new(false));
        let (end, leave) = (closed.clone(), leave.clone());
        // The portal is spoken to from its own thread, which holds the session open.
        let asking = std::thread::spawn(move || {
            pollster::block_on(share(&leave, stopped, |answer| drop(send.send(answer))));
            end.store(true, Ordering::Relaxed);
        });
        let mut shared = Self {
            stop: Some(stop),
            asking: Some(asking),
            closed,
            stream: None,
        };
        let (remote, node) = loop {
            ensure!(!cancel.load(Ordering::Relaxed), "Stopped");
            match chosen.recv_timeout(Duration::from_millis(50)) {
                Ok(answer) => break answer?,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    anyhow::bail!("The desktop did not say what to share")
                }
            }
        };
        shared.stream = Some(pipewire::Stream::open(remote, node, newest.clone())?);
        Ok(shared)
    }

    /// An error once nothing is shared any more.
    pub fn check(&self) -> Result<()> {
        if let Some(problem) = self.stream.as_ref().and_then(pipewire::Stream::problem) {
            anyhow::bail!("The live input has ended: {problem}");
        }
        ensure!(
            !self.closed.load(Ordering::Relaxed),
            "The live input has ended"
        );
        Ok(())
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.stream = None;
        self.stop = None;
        if let Some(asking) = self.asking.take() {
            let _ = asking.join();
        }
    }
}

/// Shares what a person chooses, telling `answer` of it, until `stopped` or the desktop stops.
async fn share(
    leave: &Leave,
    stopped: oneshot::Receiver<()>,
    answer: impl FnOnce(Result<(OwnedFd, u32)>),
) {
    let mut stopped = pin!(stopped);
    let begun = async {
        let portal = Screencast::new().await?;
        let session = portal.create_session().await?;
        Ok::<_, ashpd::Error>((portal, session))
    };
    let (portal, session) = match select(pin!(begun), stopped.as_mut()).await {
        Either::Left((Ok(begun), _)) => begun,
        Either::Left((Err(error), _)) => {
            return answer(Err(error).context("Cannot ask the desktop what to share"))
        }
        Either::Right(_) => return,
    };
    let choosing = pin!(choose(&portal, &session, leave));
    let shares = match select(choosing, stopped.as_mut()).await {
        Either::Left((chosen, _)) => {
            let shares = chosen.is_ok();
            answer(chosen);
            shares
        }
        Either::Right(_) => false,
    };
    if shares {
        if let Ok(closed) = session.receive_closed().await {
            let mut closed = pin!(closed);
            select(closed.next(), stopped.as_mut()).await;
        } else {
            let _ = stopped.await;
        }
    }
    // Takes the desktop's own sign of sharing away, or its dialog if that is still up.
    let _ = session.close().await;
}

/// What the person chooses in the desktop's dialog: PipeWire's end of it, and the stream there.
async fn choose(
    portal: &Screencast<'_>,
    session: &Session<'_>,
    leave: &Leave,
) -> Result<(OwnedFd, u32)> {
    let offered = portal.available_source_types().await?;
    let kinds: BitFlags<SourceType> = offered & (SourceType::Monitor | SourceType::Window);
    let last = leave.0.lock().unwrap_or_else(|e| e.into_inner()).take();
    let selected = portal
        .select_sources(
            session,
            CursorMode::Hidden,
            kinds,
            false,
            last.as_deref(),
            PersistMode::Application,
        )
        .await?;
    // Some desktops ask here, and others once started.
    answered(selected.response())?;
    let asked = portal.start(session, &WindowIdentifier::default()).await?;
    let streams = answered(asked.response())?;
    *leave.0.lock().unwrap_or_else(|e| e.into_inner()) = streams.restore_token().map(str::to_owned);
    let stream = streams.streams().first().context(NOT_CHOSEN)?;
    let remote = portal.open_pipe_wire_remote(session).await?;
    Ok((remote, stream.pipe_wire_node_id()))
}

/// What the desktop answered, or why it gave nothing in words a person can use.
fn answered<T>(answer: Result<T, ashpd::Error>) -> Result<T> {
    answer.map_err(|error| match error {
        ashpd::Error::Response(ResponseError::Cancelled) => anyhow!(NOT_CHOSEN),
        ashpd::Error::Response(ResponseError::Other) => {
            anyhow!("The desktop could not share its screen")
        }
        error => error.into(),
    })
}
