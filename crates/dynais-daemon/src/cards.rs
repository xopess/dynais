//! One event-driven scheduler, no periodic poll or per-widget process. Qt
//! requests only the visible rows. Workers never share the GUI or search pool.
use crate::{
    activities::{self, Rate},
    ffi,
};
use dynais_core::{
    activity::CardData,
    boundary::{self, StateLock},
    widgets::{self, Installed, Review, Source, Store},
};
use serde_json::json;
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read},
    os::fd::{AsRawFd, FromRawFd},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        mpsc, Arc, LazyLock, Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};

static WAKE: OnceLock<File> = OnceLock::new();
static LOCAL_VISIBLE: AtomicBool = AtomicBool::new(false);
static REFRESH: AtomicBool = AtomicBool::new(false);
#[no_mangle]
extern "C" fn rust_refresh_widgets() {
    if RANGE.load(Ordering::Acquire) != 0 {
        REFRESH.store(true, Ordering::Release);
        reload();
    }
}
static RANGE: AtomicU32 = AtomicU32::new(0);
// Feed delivery must remain closed until the new permissions have been
// read from disk. A second invalidation during a reload must survive it.
static REQUESTED: AtomicU64 = AtomicU64::new(1);

pub fn start() {
    let fd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
    if fd < 0 {
        return;
    }
    if WAKE.set(unsafe { File::from_raw_fd(fd) }).is_ok() {
        crate::session_worker(run);
    }
}
pub fn wake() {
    if let Some(file) = WAKE.get() {
        let bytes = 1u64.to_ne_bytes();
        unsafe {
            libc::write(file.as_raw_fd(), bytes.as_ptr().cast(), 8);
        }
    }
}
pub fn reload() {
    REQUESTED.fetch_add(1, Ordering::Release);
    wake();
}
#[no_mangle]
extern "C" fn rust_activities_visible(show: bool) {
    if LOCAL_VISIBLE.swap(show, Ordering::AcqRel) != show {
        wake();
    }
}
#[no_mangle]
extern "C" fn rust_widgets_visible(first: u32, end: u32) {
    let range = (first.min(16) << 16) | end.min(16);
    if RANGE.swap(range, Ordering::AcqRel) != range {
        wake();
    }
}

struct Feed {
    revision: [u8; 32],
    review: Arc<Review>,
    rate: Rate,
    data: Option<CardData>,
}
#[derive(Default)]
struct Feeds {
    generation: u64,
    entries: HashMap<String, Feed>,
    rate: Rate,
}
static FORECAST: Mutex<String> = Mutex::new(String::new());
pub fn forecast(label:String){
    *FORECAST.state_guard()=label;
    wake();
}
static FEEDS: LazyLock<Mutex<Feeds>> = LazyLock::new(Default::default);

pub fn feed(id: &str, name: &str, payload: &str) -> Option<String> {
    let mut feeds = FEEDS.state_guard();
    let now = Instant::now();
    if !feeds.rate.allow(now, 20) || feeds.generation != REQUESTED.load(Ordering::Acquire) {
        return None;
    }
    if id=="horizon-weather" && name=="forecast" {return None;}
    let row = feeds.entries.get_mut(id)?;
    if !matches!(&row.review.manifest.source,Source::Ipc{feed} if feed==name)
        || !row.rate.allow(now, 4)
    {
        return None;
    }
    row.data = Some(row.review.project(payload.as_bytes(), None)?);
    drop(feeds);
    wake();
    Some("OK".into())
}

type Answer = Result<CardData, u32>;
struct ResultMessage {
    ticket: u64,
    answer: Answer,
}
struct Job {
    ticket: u64,
    active: Arc<AtomicBool>,
    deadline: Instant,
    domain: String,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
    }
}
struct Card {
    review: Arc<Review>,
    revision: [u8; 32],
    needs_secret: bool,
    next: Instant,
    failures: u8,
    data: Option<CardData>,
    ticket: Option<u64>,
}
impl Card {
    fn new(item: Installed, now: Instant) -> Self {
        Self {
            revision: item.revision(),
            review: Arc::new(item.review),
            needs_secret: item.needs_secret,
            next: now,
            failures: 0,
            data: None,
            ticket: None,
        }
    }
    fn remote(&self) -> bool {
        !self.needs_secret && self.review.interval() > 0
    }
    fn finish(&mut self, result: Answer, now: Instant) {
        self.ticket = None;
        let interval = self.review.interval();
        let delay = match result {
            Ok(value) => {
                self.data = Some(value);
                self.failures = 0;
                interval
            }
            Err(retry) => {
                self.failures = (self.failures + 1).min(9);
                let mut backoff = interval;
                if self.failures >= 3 {
                    let jitter = dynais_core::activity::token()
                        .and_then(|s| u8::from_str_radix(&s[..2], 16).ok())
                        .unwrap_or(0)
                        % 11;
                    backoff = ((interval << (self.failures - 2)) + u32::from(jitter)).min(3600);
                }
                interval.max(backoff).max(retry.min(86400))
            }
        };
        self.next = now + Duration::from_secs(delay.into());
    }
    fn view(&self) -> serde_json::Value {
        json!({"id":self.review.manifest.id,"name":self.review.manifest.name,"domain":self.review.domain,
            "card":self.data,"error":self.failures>0,"needsSecret":self.needs_secret,"busy":self.ticket.is_some(),
            "ipc":self.review.interval()==0})
    }
}

#[derive(Default)]
struct Scheduler {
    generation: u64,
    cards: Vec<Card>,
    jobs: Vec<Job>,
    serial: u64,
}
impl Scheduler {
    fn reconcile(&mut self, now: Instant, generation: u64) {
        let items = Store::open().and_then(|s| s.list()).unwrap_or_default();
        let mut old = std::mem::take(&mut self.cards);
        for item in items.into_iter().filter(|item| item.enabled) {
            if let Some(i) = old.iter().position(|c| c.revision == item.revision()) {
                self.cards.push(old.swap_remove(i));
            } else {
                self.cards.push(Card::new(item, now));
            }
        }
        let mut feeds = FEEDS.state_guard();
        let mut previous = std::mem::take(&mut feeds.entries);
        for card in &self.cards {
            if card.review.interval() != 0 {
                continue;
            }
            let id = &card.review.manifest.id;
            let feed = previous
                .remove(id)
                .filter(|f| f.revision == card.revision)
                .unwrap_or_else(|| Feed {
                    revision: card.revision,
                    review: card.review.clone(),
                    rate: Rate::default(),
                    data: None,
                });
            feeds.entries.insert(id.clone(), feed);
        }
        feeds.generation = generation;
        self.generation = generation;
    }

    fn step(
        &mut self,
        now: Instant,
        range: u32,
        tx: &mpsc::Sender<ResultMessage>,
        rx: &mpsc::Receiver<ResultMessage>,
    ) -> Option<Instant> {
        let visible = (range >> 16) as usize..(range & 65535) as usize;
        for (i, card) in self.cards.iter_mut().enumerate() {
            if matches!(&card.review.manifest.source,Source::Ipc{feed} if feed=="forecast") && card.review.manifest.id=="horizon-weather"{
                let value=FORECAST.state_guard();
                card.data=if value.is_empty(){None}else{
                    card.review.project(json!({"title":"Open-Meteo","value":*value}).to_string().as_bytes(),None)
                };
            }
            if !visible.contains(&i) {
                card.ticket = None;
            }
        }
        for job in &self.jobs {
            let card = self.cards.iter_mut().find(|c| c.ticket == Some(job.ticket));
            if card.is_none() || now >= job.deadline {
                job.active.store(false, Ordering::Release);
                if let Some(card) = card {
                    card.finish(Err(0), now);
                }
            }
        }
        for reply in rx.try_iter() {
            self.jobs.retain(|j| j.ticket != reply.ticket);
            if let Some(card) = self
                .cards
                .iter_mut()
                .find(|c| c.ticket == Some(reply.ticket))
            {
                card.finish(reply.answer, now);
            }
        }
        {
            let mut feeds = FEEDS.state_guard();
            for card in &mut self.cards {
                if let Some(entry) = feeds.entries.get_mut(&card.review.manifest.id) {
                    if let Some(data) = entry.data.take() {
                        card.data = Some(data);
                    }
                }
            }
        }
        let mut next = None;
        for (i, card) in self.cards.iter_mut().enumerate() {
            if !visible.contains(&i) || !card.remote() || card.ticket.is_some() {
                continue;
            }
            if card.next > now {
                next = next.into_iter().chain(Some(card.next)).min();
                continue;
            }
            if self.jobs.len() >= 3
                || self
                    .jobs
                    .iter()
                    .filter(|j| j.domain == card.review.domain)
                    .count()
                    >= 2
            {
                continue;
            }
            if RANGE.load(Ordering::Acquire) != range
                || self.generation != REQUESTED.load(Ordering::Acquire)
            {
                break;
            }
            self.serial = self.serial.wrapping_add(1);
            let ticket = self.serial;
            let active = Arc::new(AtomicBool::new(true));
            let permitted = active.clone();
            let id = card.review.manifest.id.clone();
            let revision = card.revision;
            let tx = tx.clone();
            if thread::Builder::new()
                .name("widget-fetch".into())
                .spawn(move || {
                    let answer = std::panic::catch_unwind(|| {
                        match Store::open().and_then(|s| s.load(&id)) {
                            Ok(item) if item.revision() == revision => {
                                widgets::fetch_worker(item, permitted)
                            }
                            _ => Err(0),
                        }
                    })
                    .unwrap_or(Err(0));
                    let _ = tx.send(ResultMessage { ticket, answer });
                    wake();
                })
                .is_ok()
            {
                card.ticket = Some(ticket);
                card.next = now + Duration::from_secs(card.review.interval().into());
                self.jobs.push(Job {
                    ticket,
                    active,
                    deadline: now + Duration::from_secs(8),
                    domain: card.review.domain.clone(),
                });
            } else {
                card.finish(Err(0), now);
                next = next.into_iter().chain(Some(card.next)).min();
            }
        }
        next.into_iter()
            .chain(
                self.jobs
                    .iter()
                    .filter(|j| j.active.load(Ordering::Acquire))
                    .map(|j| j.deadline),
            )
            .min()
    }
}

fn publish(widgets: bool, bytes: Vec<u8>, previous: &mut Vec<u8>) {
    if *previous != bytes {
        unsafe { ffi::qt_cards_changed(widgets, bytes.as_ptr(), bytes.len()) };
        *previous = bytes;
    }
}

fn run() {
    let Some(mut wake) = WAKE.get() else { return };
    let mut scheduler = Scheduler::default();
    let mut last_local = b"[]".to_vec();
    let mut last_remote = last_local.clone();
    let (tx, rx) = mpsc::channel();
    let mut shown = false;
    loop {
        let now = Instant::now();
        let (local, expiry) = if LOCAL_VISIBLE.load(Ordering::Acquire) {
            activities::snapshot(now)
        } else {
            (b"[]".to_vec(), None)
        };
        publish(false, local, &mut last_local);
        let range = RANGE.load(Ordering::Acquire);
        let generation = REQUESTED.load(Ordering::Acquire);
        if scheduler.generation != generation || (!shown && range != 0) {
            let had_widgets = !scheduler.cards.is_empty();
            scheduler.reconcile(now, generation);
            // Publish availability without exposing or fetching any hidden card data.
            let has_widgets = !scheduler.cards.is_empty();
            if had_widgets != has_widgets {
                ffi::push_patch_to_qt(ffi::SIG_CC_LAYOUT, 0, &json!({"hasWidgets": has_widgets}));
            }
        }
        if REFRESH.swap(false, Ordering::AcqRel) {
            let visible = (range >> 16) as usize..(range & 65535) as usize;
            for (i, card) in scheduler.cards.iter_mut().enumerate() {
                // Preserve Retry-After and backoff. step() still checks visibility,
                // permissions, outstanding jobs and the per-host concurrency limit.
                if visible.contains(&i) && card.failures == 0 && card.ticket.is_none() {
                    card.next = now;
                }
            }
        }
        shown = range != 0;
        let next = scheduler
            .step(now, range, &tx, &rx)
            .into_iter()
            .chain(expiry)
            .min();
        let rows: Vec<_> = if shown
            && REQUESTED.load(Ordering::Acquire) == generation
            && RANGE.load(Ordering::Acquire) != 0
        {
            scheduler.cards.iter().map(Card::view).collect()
        } else {
            Vec::new()
        };
        publish(
            true,
            serde_json::to_vec(&rows).unwrap_or_default(),
            &mut last_remote,
        );
        let mut fds = [boundary::stop_fd(), wake.as_raw_fd()].map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        let timeout = next.map_or(-1, |at| {
            at.saturating_duration_since(Instant::now()).as_millis() as i32 + 1
        });
        if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout) } < 0 {
            if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            break;
        }
        if fds[0].revents != 0 {
            break;
        }
        if fds[1].revents != 0 {
            let _ = wake.read_exact(&mut [0; 8]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(now: Instant) -> Card {
        let raw = br##"{"schema":1,"id":"sample","name":"Status","version":"1.0.0",
         "source":{"kind":"https","url":"https://api.example.org/status","refresh_seconds":30},
         "view":{"template":"status","icon":"server","color":"#38bdf8","title":"$.title"}}"##;
        Card {
            review: Arc::new(Review::parse(raw).unwrap()),
            revision: [0; 32],
            needs_secret: false,
            next: now,
            failures: 0,
            data: None,
            ticket: None,
        }
    }
    #[test]
    fn failures_keep_last_card_and_honor_retry_after() {
        let now = Instant::now();
        let mut row = sample(now);
        row.finish(
            Ok(CardData {
                title: "last".into(),
                ..Default::default()
            }),
            now,
        );
        assert_eq!(row.next - now, Duration::from_secs(30));
        for _ in 0..3 {
            row.finish(Err(0), now);
        }
        assert!(row.next - now >= Duration::from_secs(60));
        assert_eq!(row.view()["card"]["title"], "last");
        assert_eq!(row.view()["error"], true);
        row.finish(Err(3600), now);
        assert_eq!(row.next - now, Duration::from_secs(3600));
    }
    #[test]
    fn hiding_cancels_work_and_rejects_late_answers() {
        let now = Instant::now();
        let mut s = Scheduler::default();
        let mut row = sample(now);
        row.ticket = Some(7);
        row.next = now + Duration::from_secs(30);
        let active = Arc::new(AtomicBool::new(true));
        s.cards.push(row);
        s.jobs.push(Job {
            ticket: 7,
            domain: "api.example.org".into(),
            active: active.clone(),
            deadline: now + Duration::from_secs(8),
        });
        let (tx, rx) = mpsc::channel();
        assert_eq!(s.step(now, 0, &tx, &rx), None);
        assert!(!active.load(Ordering::Acquire));
        tx.send(ResultMessage {
            ticket: 7,
            answer: Ok(CardData::default()),
        })
        .unwrap();
        assert_eq!(
            s.step(now, 1, &tx, &rx),
            Some(now + Duration::from_secs(30))
        );
        assert!(s.cards[0].data.is_none() && s.jobs.is_empty());
        assert_eq!(s.step(now + Duration::from_secs(31), 0, &tx, &rx), None);
    }
}
