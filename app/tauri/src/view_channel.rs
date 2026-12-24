//! The view channel: the scheme `view`, by which the window draws the file shown. The engine decides what may be served;
//! here it is asked off the main thread and answered with a policy. Nothing that is refused says why.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use commander_core::Event;
use commander_engine::{Engine, HUNG_VIEWERS, Served};
use tauri::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
};
use tauri::http::{HeaderValue, Method, Request, Response, StatusCode};
use tauri::{AppHandle, Builder, Manager, Runtime};

pub(crate) const SCHEME: &str = "view";

/// The one host of the scheme, with neither a port nor a user.
const HOST: &str = "localhost";

/// How many requests of one group are read at a time: what one disk that does not answer can hold.
const READ_OF_A_GROUP: usize = 4;

/// How many are read at a time in all: the groups of the viewers the engine lets hang.
const READ_IN_ALL: usize = HUNG_VIEWERS * READ_OF_A_GROUP;

/// How many requests wait, and how many of them of one group; the next is answered 503. A page may ask for hundreds of
/// pictures at once, and the web view does not ask again for one that was refused.
const WAITING: usize = 4_096;
const WAITING_OF_A_GROUP: usize = 2_048;

/// The policy of a page: its pictures and styles come by the channel, and nothing runs, is sent or is followed.
const PAGE_POLICY: &str = "default-src 'none'; img-src view: data:; style-src view: 'unsafe-inline'; \
                           form-action 'none'; base-uri 'none'; sandbox";

/// The policy of anything else, a refusal too.
const POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

/// What is asked of the core; the engine in the app, a fake in the tests.
pub(crate) trait Serves: Send + Sync + 'static {
    fn serve(&self, path: &str) -> Served;

    /// Whether an address with `token` may still be served; reads nothing.
    fn is_alive(&self, token: &str) -> bool;
}

/// Gives the web view its answer; dropped uncalled, the request would hang there.
pub(crate) type Respond = Box<dyn FnOnce(Response<Vec<u8>>) + Send>;

type Work = Box<dyn FnOnce() + Send>;

/// Starts a thread that does the work; injected, so that a test has one that cannot start.
type Start = fn(Work) -> io::Result<()>;

/// The engine in the app's state, which is not there before `setup` made it.
struct AppEngine<R: Runtime>(AppHandle<R>);

impl<R: Runtime> Serves for AppEngine<R> {
    fn serve(&self, path: &str) -> Served {
        self.0.try_state::<Engine>().map_or(Served::NotFound, |engine| engine.serve(path))
    }

    fn is_alive(&self, token: &str) -> bool {
        self.0.try_state::<Engine>().is_some_and(|engine| engine.is_token_alive(token))
    }
}

/// A request to be read. Its group is the first part of its path: the token, as it was asked.
struct Job {
    group: String,
    path: String,
    respond: Respond,
}

/// What becomes of a request.
enum Place {
    /// It is read now: its place is taken.
    Read(Job),
    /// It waits until a thread takes it.
    Waits,
    /// Too many wait.
    Full(Job),
    /// Its token ended.
    Ended(Job),
}

/// The waiting requests, and how many of each group are read: one thread each. While the lock is free no request waits
/// that may be read, so whoever gives a place back hands it to the first one that may have it.
#[derive(Default)]
struct Desk {
    waiting: VecDeque<Job>,
    reading: HashMap<String, usize>,
    /// The groups still read whose token ended; nothing waits for them.
    ended: HashSet<String>,
}

impl Desk {
    fn take(&mut self, job: Job) -> Place {
        if self.ended.contains(&job.group) {
            return Place::Ended(job);
        }
        if self.may_be_read(&job) {
            self.begin(&job);
            return Place::Read(job);
        }
        let of_the_group = self.waiting.iter().filter(|other| other.group == job.group).count();
        if self.waiting.len() >= WAITING || of_the_group >= WAITING_OF_A_GROUP {
            return Place::Full(job);
        }
        self.waiting.push_back(job);
        Place::Waits
    }

    /// Gives back a place of `group`; the first waiting request that may be read has its place already.
    fn end(&mut self, group: &str) -> Option<Job> {
        if let Some(count) = self.reading.get_mut(group) {
            *count -= 1;
            if *count == 0 {
                self.reading.remove(group);
                self.ended.remove(group);
            }
        }
        let next = self.waiting.iter().position(|job| self.may_be_read(job))?;
        let job = self.waiting.remove(next)?;
        self.begin(&job);
        Some(job)
    }

    /// Every group that waits or is read.
    fn groups(&self) -> HashSet<String> {
        self.waiting.iter().map(|job| &job.group).chain(self.reading.keys()).cloned().collect()
    }

    /// Takes out what waits for the groups `ended`; what comes for them while they are read does not wait either.
    fn let_go(&mut self, ended: &HashSet<String>) -> Vec<Job> {
        self.ended.extend(self.reading.keys().filter(|group| ended.contains(*group)).cloned());
        let (gone, stay) = self.waiting.drain(..).partition(|job| ended.contains(&job.group));
        self.waiting = stay;
        Vec::from(gone)
    }

    fn begin(&mut self, job: &Job) {
        *self.reading.entry(job.group.clone()).or_default() += 1;
    }

    fn may_be_read(&self, job: &Job) -> bool {
        let of_the_group = self.reading.get(&job.group).copied().unwrap_or_default();
        of_the_group < READ_OF_A_GROUP && self.reading.values().sum::<usize>() < READ_IN_ALL
    }
}

/// What the threads share with the channel.
struct Shared {
    source: Arc<dyn Serves>,
    desk: Mutex<Desk>,
}

impl Shared {
    /// Held for a moment, never over a read or an answer.
    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The body of `commander-view`: reads `job` and whatever may be read after it, then ends.
    fn read_from(&self, job: Job) {
        let mut next = Some(job);
        while let Some(Job { group, path, respond }) = next {
            // The responder stays outside, so that a panic is answered too.
            let answered = catch_unwind(AssertUnwindSafe(|| answer(self.source.serve(&path))))
                .unwrap_or_else(|_| answer(Served::NotFound));
            // One that panics must still give its place back.
            let _ = catch_unwind(AssertUnwindSafe(|| respond(answered)));
            next = self.desk().end(&group);
        }
    }
}

/// Answers the requests of the scheme on threads of its own. They are never joined: a disk that does not answer holds
/// its thread until the process ends, and the quit does not wait for it.
pub(crate) struct ViewChannel {
    shared: Arc<Shared>,
    start: Start,
}

impl ViewChannel {
    pub(crate) fn new(source: Arc<dyn Serves>) -> Self {
        Self::with_threads(source, start_thread)
    }

    fn with_threads(source: Arc<dyn Serves>, start: Start) -> Self {
        Self { shared: Arc::new(Shared { source, desk: Mutex::default() }), start }
    }

    /// Answers through `respond`, exactly once, always from another thread but for 503 and what is refused unread.
    pub(crate) fn ask(&self, request: &Request<Vec<u8>>, respond: Respond) {
        let Some(path) = asked_path(request) else { return respond(answer(Served::NotFound)) };
        let group = path.split('/').nth(1).unwrap_or_default().to_owned();
        let place = self.shared.desk().take(Job { group, path: path.to_owned(), respond });
        match place {
            Place::Read(job) => self.read(job),
            Place::Waits => {}
            Place::Full(job) => (job.respond)(busy()),
            Place::Ended(job) => (job.respond)(answer(Served::NotFound)),
        }
    }

    /// Refuses at once whatever waits for a token that ended, also while its disk still holds its reads. Called when the
    /// file shown changed.
    pub(crate) fn let_go_of_the_ended(&self) {
        let mut groups = self.shared.desk().groups();
        // Asked without the desk's lock: the core takes one of its own.
        groups.retain(|group| !self.shared.source.is_alive(group));
        let refused = self.shared.desk().let_go(&groups);
        for job in refused {
            // This is the thread of the events: one that panics must stop neither them nor the others here.
            let _ = catch_unwind(AssertUnwindSafe(|| (job.respond)(answer(Served::NotFound))));
        }
    }

    /// Hands `job` to a new thread. When none starts it is answered 503, and so is each that would have its place.
    fn read(&self, job: Job) {
        let mut next = Some(job);
        while let Some(job) = next {
            let (hand, handed) = channel::<Job>();
            let shared = Arc::clone(&self.shared);
            let started = (self.start)(Box::new(move || {
                if let Ok(job) = handed.recv() {
                    shared.read_from(job);
                }
            }));
            // Handed over only once the thread is there: a thread that cannot start drops all it was given.
            let left = match started {
                Ok(()) => hand.send(job).err().map(|unsent| unsent.0),
                Err(_) => Some(job),
            };
            next = left.and_then(|job| {
                (job.respond)(busy());
                self.shared.desk().end(&job.group)
            });
        }
    }

    /// How many requests are read and how many wait.
    #[cfg(test)]
    fn counts(&self) -> (usize, usize) {
        let desk = self.shared.desk();
        (desk.reading.values().sum(), desk.waiting.len())
    }
}

fn start_thread(work: Work) -> io::Result<()> {
    thread::Builder::new().name("commander-view".to_owned()).spawn(work).map(drop)
}

/// Pure: the path to ask for, its escapes as they came, or `None` for a request the channel refuses unread.
pub(crate) fn asked_path(request: &Request<Vec<u8>>) -> Option<&str> {
    let uri = request.uri();
    let is_ours =
        uri.scheme_str() == Some(SCHEME) && uri.authority().is_some_and(|authority| authority.as_str() == HOST);
    (is_ours && request.method() == Method::GET && uri.query().is_none()).then(|| uri.path())
}

/// Pure: the answer with its headers.
pub(crate) fn answer(served: Served) -> Response<Vec<u8>> {
    match served {
        Served::Found { bytes, media, page } => {
            let mut response = response(StatusCode::OK, if page { PAGE_POLICY } else { POLICY }, bytes);
            response.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static(media));
            response
        }
        Served::NotFound => response(StatusCode::NOT_FOUND, POLICY, Vec::new()),
    }
}

/// Pure: the answer to a request there is no place for.
fn busy() -> Response<Vec<u8>> {
    response(StatusCode::SERVICE_UNAVAILABLE, POLICY, Vec::new())
}

/// Pure: a response with the headers every answer has.
fn response(status: StatusCode, policy: &'static str, body: Vec<u8>) -> Response<Vec<u8>> {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    for (name, value) in [
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (CACHE_CONTROL, "no-store"),
        (REFERRER_POLICY, "no-referrer"),
        (CONTENT_SECURITY_POLICY, policy),
    ] {
        response.headers_mut().insert(name, HeaderValue::from_static(value));
    }
    response
}

/// Every event of the engine, after it was forwarded: the end of a token is followed by a change of its viewer,
/// the full one or the quick view.
pub(crate) fn hear<R: Runtime>(app: &AppHandle<R>, event: &Event) {
    if matches!(event, Event::ViewerChanged { .. } | Event::QuickViewChanged { .. })
        && let Some(channel) = app.try_state::<ViewChannel>()
    {
        channel.let_go_of_the_ended();
    }
}

/// The channel of the app, for its state.
pub(crate) fn channel_of<R: Runtime>(app: &AppHandle<R>) -> ViewChannel {
    ViewChannel::new(Arc::new(AppEngine(app.clone())))
}

/// Registers the scheme, which Tauri takes only before `setup`. The channel is looked up in the app's state at each
/// request; before it is there everything is refused.
pub(crate) fn register<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.register_asynchronous_uri_scheme_protocol(SCHEME, move |context, request, responder| {
        match context.app_handle().try_state::<ViewChannel>() {
            Some(channel) => channel.ask(&request, Box::new(move |response| responder.respond(response))),
            None => responder.respond(answer(Served::NotFound)),
        }
    })
}

#[cfg(test)]
mod tests;
