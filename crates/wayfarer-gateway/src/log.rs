//! A session's output log: every chunk on disk (`output.log`, JSON lines) and the most recent
//! ones in memory, answering history requests from either.
//!
//! One record per line: `{"seq":1,"ts":1760000000000,"text":"..."}` (`ts` in milliseconds since
//! the Unix epoch). JSON escapes every newline in the text, so a record is always one line;
//! start-up reads only the file's tail to find the last `seq`, and a disk lookup is a binary
//! search on byte offsets, since `seq` rises through the file.
//!
//! The logs are kept by day (C-152). A session's live files (`output.log` and the six beside
//! it, [`FILES`]) are one [`Segment`]: at the session's first write of a later UTC day they
//! all move into `<YYYY-MM-DD>/`, named for the day the segment began, and new ones start.
//! [`sweep`] gzips every day directory but the newest and deletes those past the window.

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use wayfarer_proto::Chunk;
use wayfarer_telnet::Capture;

use crate::replay::BrainRecord;

/// A session's log files, live in `logs/<id>/` and under the same names in each day directory.
pub const FILES: [&str; 7] = [
    "output.log",
    "raw.bin",
    "sent.bin",
    "sent.log",
    "brain.log",
    "notes.log",
    "position.log",
];

const DAY_MS: u64 = 86_400_000;

/// The time, in milliseconds since the Unix epoch: [`now_ms`], or a test's own.
pub type Clock = fn() -> u64;

/// Which chunks a history request wants (the wire's `history_request`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HistoryQuery {
    /// The chunks after this `seq`, oldest first.
    pub after_seq: Option<u64>,
    /// The chunks just before this `seq`.
    pub before_seq: Option<u64>,
    pub max_chunks: u32,
}

impl HistoryQuery {
    /// The latest `max_chunks` chunks.
    pub fn latest(max_chunks: u32) -> Self {
        Self {
            after_seq: None,
            before_seq: None,
            max_chunks,
        }
    }

    pub fn after(seq: u64, max_chunks: u32) -> Self {
        Self {
            after_seq: Some(seq),
            ..Self::latest(max_chunks)
        }
    }

    pub fn before(seq: u64, max_chunks: u32) -> Self {
        Self {
            before_seq: Some(seq),
            ..Self::latest(max_chunks)
        }
    }

    /// The `seq` range `lo..=hi` this asks for when the latest chunk is `last` (empty when
    /// `lo > hi`). With `after_seq` the range starts just after it; otherwise it ends just
    /// before `before_seq` (or at `last`).
    fn range(&self, last: u64) -> (u64, u64) {
        let max = u64::from(self.max_chunks);
        let hi = self.upper(last);
        match self.after_seq {
            Some(a) => {
                let lo = a.saturating_add(1);
                (lo, hi.min(a.saturating_add(max)))
            }
            None => ((hi + 1).saturating_sub(max).max(1), hi),
        }
    }

    /// The last `seq` this may return when the latest chunk is `last`.
    fn upper(&self, last: u64) -> u64 {
        self.before_seq
            .map_or(last, |b| b.saturating_sub(1))
            .min(last)
    }
}

/// The answer to a [`HistoryQuery`] (the wire's `history`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    /// The first chunk's `seq`, or where the range would have started if `chunks` is empty.
    pub from_seq: u64,
    /// Contiguous, in ascending `seq`.
    pub chunks: Vec<Chunk>,
}

#[derive(Serialize)]
struct RecordOut<'a> {
    seq: u64,
    ts: u64,
    text: &'a str,
}

#[derive(Deserialize)]
struct Record {
    seq: u64,
    text: String,
}

pub(crate) struct OutputLog {
    segment: Arc<Segment>,
    path: PathBuf,
    inner: Mutex<Inner>,
}

struct Inner {
    /// `None` once the files have moved, until the next chunk opens the new one.
    file: Option<File>,
    /// The segment's generation `file` was opened in.
    generation: u64,
    last_seq: u64,
    /// The most recent chunks, oldest first, contiguous and ending at `last_seq`.
    recent: VecDeque<Chunk>,
    recent_bytes: usize,
    memory_limit: usize,
    /// A write failed; warn once until one succeeds again.
    failing: bool,
}

impl OutputLog {
    /// Open (creating) the segment's `output.log`, continuing from its last record, or from
    /// the newest day directory's when it has none. A record cut short by a crash is dropped.
    pub fn open(segment: Arc<Segment>, memory_limit: usize) -> io::Result<Self> {
        let dir = segment.dir().to_path_buf();
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("output.log");
        let mut file = open_log(&path)?;
        let mut last_seq = recover(&mut file, &path)?;
        if last_seq == 0 {
            last_seq = closed_last_seq(&dir)?;
        }
        let generation = {
            let mut live = segment.hold();
            live.last_seq = last_seq;
            live.generation
        };
        Ok(Self {
            segment,
            path,
            inner: Mutex::new(Inner {
                file: Some(file),
                generation,
                last_seq,
                recent: VecDeque::new(),
                recent_bytes: 0,
                memory_limit,
                failing: false,
            }),
        })
    }

    pub fn last_seq(&self) -> u64 {
        self.lock().last_seq
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // Nothing panics while holding the lock, but don't lose the log if something did.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Give `text` the next `seq`, write it to disk and keep it in memory; the first chunk of
    /// a later day moves the session's files first. A failed disk write is reported (once
    /// until writes work again) and does not stop the session: the chunk still gets its `seq`
    /// and stays in memory.
    pub fn append(&self, text: String) -> Chunk {
        let now = self.segment.now();
        let mut live = self.segment.hold_at(now);
        let mut inner = self.lock();
        if inner.generation != live.generation {
            inner.file = None;
            inner.generation = live.generation;
        }
        let seq = inner.last_seq + 1;
        let mut line = serde_json::to_vec(&RecordOut {
            seq,
            ts: now,
            text: &text,
        })
        .expect("a record always serializes");
        line.push(b'\n');
        if inner.file.is_none() {
            inner.file = open_log(&self.path)
                .inspect_err(|e| {
                    if !inner.failing {
                        tracing::warn!("{}: cannot open: {e}", self.path.display());
                    }
                })
                .ok();
        }
        match inner.file.as_mut().map(|f| f.write_all(&line)) {
            Some(Ok(())) => inner.failing = false,
            Some(Err(e)) => {
                if !inner.failing {
                    tracing::warn!("{}: write failed: {e}", self.path.display());
                }
                inner.failing = true;
            }
            None => inner.failing = true,
        }
        inner.last_seq = seq;
        live.last_seq = seq;
        let chunk = Chunk { seq, text };
        inner.recent_bytes += chunk.text.len();
        inner.recent.push_back(chunk.clone());
        while inner.recent_bytes > inner.memory_limit && inner.recent.len() > 1 {
            let old = inner.recent.pop_front().expect("not empty");
            inner.recent_bytes -= old.text.len();
        }
        chunk
    }

    /// Answer a history query: from memory where it can, the rest from disk (the live file,
    /// then the newest day's while it is not gzipped). Reading the disk blocks, so call this
    /// from a blocking context.
    ///
    /// Older output is not answered from here. A query for the chunks after a `seq` whose
    /// successors are gone gets the oldest that are still here instead, so a reader that has
    /// been away for days carries on from there and does not ask for ever.
    pub fn history(&self, query: HistoryQuery) -> io::Result<History> {
        let last = self.last_seq();
        let (lo, hi) = query.range(last);
        let mut chunks = self.chunks(lo, hi)?;
        if query.after_seq.is_some()
            && lo <= hi
            && chunks.first().is_none_or(|c| c.seq > lo)
            && let Some(oldest) = self.oldest().filter(|&o| o > lo)
        {
            let hi = query
                .upper(last)
                .min(oldest.saturating_add(u64::from(query.max_chunks) - 1));
            chunks = self.chunks(oldest, hi)?;
        }
        Ok(History {
            from_seq: chunks.first().map_or(lo, |c| c.seq),
            chunks,
        })
    }

    /// The chunks `lo..=hi` that are still in memory or in a file that is not gzipped.
    fn chunks(&self, lo: u64, hi: u64) -> io::Result<Vec<Chunk>> {
        if lo > hi {
            return Ok(Vec::new());
        }
        let (from_memory, memory_start) = {
            let inner = self.lock();
            let memory_start = inner.recent.front().map_or(inner.last_seq + 1, |c| c.seq);
            let start = inner.recent.partition_point(|c| c.seq < lo);
            let from_memory: Vec<Chunk> = inner
                .recent
                .range(start..)
                .take_while(|c| c.seq <= hi)
                .cloned()
                .collect();
            (from_memory, memory_start)
        };
        // Everything before `memory_start` was written to disk before it left memory.
        let mut chunks = if lo < memory_start {
            self.on_disk(lo, hi.min(memory_start - 1))?
        } else {
            Vec::new()
        };
        chunks.extend(from_memory);
        Ok(chunks)
    }

    /// `lo..=hi` from the live file, and what it lacks from the newest day's.
    fn on_disk(&self, lo: u64, hi: u64) -> io::Result<Vec<Chunk>> {
        let mut chunks = read_disk_if_there(&self.path, lo, hi)?;
        if chunks.first().is_none_or(|c| c.seq > lo)
            && let Some(closed) = newest_closed_output(self.segment.dir())
        {
            let hi = chunks.first().map_or(hi, |c| c.seq - 1);
            let mut older = read_disk_if_there(&closed, lo, hi)?;
            older.append(&mut chunks);
            chunks = older;
        }
        Ok(chunks)
    }

    /// The oldest `seq` [`OutputLog::chunks`] can still return.
    fn oldest(&self) -> Option<u64> {
        let on_disk = |path: &Path| first_record(path).map(|head| head.seq);
        let closed = newest_closed_output(self.segment.dir()).and_then(|p| on_disk(&p));
        // Memory may reach back past the newest day's first chunk, into one that is gzipped.
        let memory = self.lock().recent.front().map(|c| c.seq);
        [closed, on_disk(&self.path), memory]
            .into_iter()
            .flatten()
            .min()
    }

    /// How many chunks are in memory (tests check the disk path is used).
    #[cfg(test)]
    fn in_memory(&self) -> usize {
        self.lock().recent.len()
    }
}

fn open_log(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .open(path)
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// One line of `notes.log`: a notice or warning the brain sent about the session.
#[derive(Serialize)]
pub(crate) struct NoteRecord<'a> {
    /// The session's latest output `seq` then.
    pub seq: u64,
    pub ts: u64,
    /// `notice` or `warning`.
    pub kind: &'static str,
    pub text: &'a str,
}

/// A session's live log files as one unit: the UTC day they began in, and the move of all of
/// them into that day's directory when the session first writes on a later one.
///
/// Every writer writes under [`Segment::hold`], so nothing is written while the files move,
/// and opens its file again when the generation it opened it in has passed: a handle kept
/// across a move would go on writing into the day directory's file, which is gzipped and
/// removed a day later.
pub(crate) struct Segment {
    dir: PathBuf,
    clock: Clock,
    /// Told after every move: the gateway's sweep.
    moved: Arc<Notify>,
    live: Mutex<Live>,
}

/// The live files' state, held by whoever writes to one.
pub(crate) struct Live {
    /// The UTC day (days since the epoch) the live files began in; `None` until the session
    /// has written.
    day: Option<u64>,
    /// How many times the files have moved since the gateway started.
    generation: u64,
    /// A brain is attached: a new day's `brain.log` starts by saying so, which makes the day
    /// a recording by itself.
    attached: bool,
    last_seq: u64,
}

impl Segment {
    /// The live files in `dir` (`logs/<id>/`), of the day `output.log`'s first record says.
    pub fn open(dir: &Path, clock: Clock, moved: Arc<Notify>) -> Arc<Self> {
        let day = first_record(&dir.join("output.log")).map(|head| head.ts / DAY_MS);
        Arc::new(Self {
            dir: dir.to_path_buf(),
            clock,
            moved,
            live: Mutex::new(Live {
                day,
                generation: 0,
                attached: false,
                last_seq: 0,
            }),
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn now(&self) -> u64 {
        (self.clock)()
    }

    pub fn set_attached(&self, attached: bool) {
        self.hold().attached = attached;
    }

    /// For a write that follows the day (the line logs): the files stay put while it is held.
    fn hold(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// For the session task's own writes at `now` (output and the capture): the first of a
    /// later day moves the files before it is written.
    fn hold_at(&self, now: u64) -> MutexGuard<'_, Live> {
        let mut live = self.hold();
        let today = now / DAY_MS;
        match live.day {
            Some(day) if today > day => {
                self.close_day(&mut live, day, now);
                live.day = Some(today);
            }
            None => live.day = Some(today),
            Some(_) => {}
        }
        live
    }

    /// Move the live files into `day`'s directory. One that cannot be moved stays live and is
    /// written on; the next day's move takes it.
    fn close_day(&self, live: &mut Live, day: u64, now: u64) {
        let present: Vec<&str> = FILES
            .into_iter()
            .filter(|name| self.dir.join(name).exists())
            .collect();
        if present.is_empty() {
            return;
        }
        let target = match new_day_dir(&self.dir, &day_name(day)) {
            Ok(target) => target,
            Err(e) => {
                tracing::warn!(
                    "{}: no directory for the logs of {}: {e}",
                    self.dir.display(),
                    day_name(day)
                );
                return;
            }
        };
        for name in present {
            if let Err(e) = std::fs::rename(self.dir.join(name), target.join(name)) {
                tracing::warn!("{}: not moved: {e}", self.dir.join(name).display());
            }
        }
        live.generation += 1;
        if live.attached {
            let said = serde_json::to_vec(&BrainRecord {
                seq: live.last_seq,
                ts: now,
                attached: Some(true),
                msg: None,
            })
            .map(|mut line| {
                line.push(b'\n');
                line
            })
            .map_err(io::Error::other)
            .and_then(|line| open_log(&self.dir.join("brain.log"))?.write_all(&line));
            if let Err(e) = said {
                tracing::warn!(
                    "{}: write failed: {e}",
                    self.dir.join("brain.log").display()
                );
            }
        }
        tracing::info!("logs moved to {}", target.display());
        self.moved.notify_one();
    }
}

/// An append-only file of JSON lines beside `output.log` (`sent.log`, `brain.log`, `notes.log`,
/// `position.log`), made on the first record. A failed write is reported once until one works
/// again, and never stops the session.
pub(crate) struct LineLog {
    segment: Arc<Segment>,
    path: PathBuf,
    file: Mutex<Handle>,
}

#[derive(Default)]
struct Handle {
    file: Option<File>,
    /// The segment's generation `file` was opened in.
    generation: u64,
    failing: bool,
}

impl LineLog {
    /// The segment's file `name`.
    pub fn new(segment: &Arc<Segment>, name: &str) -> Self {
        Self {
            segment: Arc::clone(segment),
            path: segment.dir().join(name),
            file: Mutex::new(Handle::default()),
        }
    }

    pub fn append(&self, record: &impl Serialize) {
        let mut line = serde_json::to_vec(record).expect("a record always serializes");
        line.push(b'\n');
        let live = self.segment.hold();
        let mut handle = self.file.lock().unwrap_or_else(|e| e.into_inner());
        if handle.generation != live.generation {
            handle.file = None;
            handle.generation = live.generation;
        }
        if handle.file.is_none() {
            handle.file = OpenOptions::new()
                .append(true)
                .create(true)
                .open(&self.path)
                .inspect_err(|e| {
                    if !handle.failing {
                        tracing::warn!("{}: cannot open: {e}", self.path.display());
                    }
                })
                .ok();
        }
        match handle.file.as_mut().map(|f| f.write_all(&line)) {
            Some(Ok(())) => handle.failing = false,
            Some(Err(e)) => {
                if !handle.failing {
                    tracing::warn!("{}: write failed: {e}", self.path.display());
                }
                handle.failing = true;
            }
            None => handle.failing = true,
        }
        drop(live);
    }
}

/// The raw capture of a session's connection (`raw.bin`, `sent.bin`), opened again when the
/// session's files have moved. Its writes are the session task's, so they start a day as the
/// output does: the bytes and the text they became are in the same day.
pub(crate) struct DayCapture {
    segment: Arc<Segment>,
    capture: Option<Capture>,
    /// The segment's generation `capture` was opened in.
    generation: u64,
}

impl DayCapture {
    /// Open (creating, appending to) the segment's two files.
    pub fn create(segment: Arc<Segment>) -> io::Result<Self> {
        let (capture, generation) = {
            let live = segment.hold();
            (Self::open(&segment)?, live.generation)
        };
        Ok(Self {
            segment,
            capture: Some(capture),
            generation,
        })
    }

    fn open(segment: &Segment) -> io::Result<Capture> {
        Capture::create(
            segment.dir().join("raw.bin"),
            segment.dir().join("sent.bin"),
        )
    }

    pub fn record_received(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.record(|capture| capture.record_received(bytes))
    }

    pub fn record_sent(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.record(|capture| capture.record_sent(bytes))
    }

    fn record(&mut self, write: impl FnOnce(&mut Capture) -> io::Result<()>) -> io::Result<()> {
        let segment = Arc::clone(&self.segment);
        let live = segment.hold_at(segment.now());
        if self.generation != live.generation {
            self.capture = None;
            self.generation = live.generation;
        }
        let capture = match &mut self.capture {
            Some(capture) => capture,
            none => none.insert(Self::open(&segment)?),
        };
        let written = write(capture);
        drop(live);
        written
    }
}

/// `YYYY-MM-DD` for a count of days since 1970-01-01.
fn day_name(days: u64) -> String {
    // Howard Hinnant's `civil_from_days`.
    let z = days as i64 + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// A day directory's name taken apart: `2026-12-13` is `("2026-12-13", 1)` and `2026-12-13-2`
/// (made when the first was there already) `("2026-12-13", 2)`. `None` for any other name.
fn parse_day(name: &str) -> Option<(&str, u32)> {
    let date = name.get(..10)?;
    let shaped = date.bytes().enumerate().all(|(i, b)| match i {
        4 | 7 => b == b'-',
        _ => b.is_ascii_digit(),
    });
    if !shaped {
        return None;
    }
    match &name[10..] {
        "" => Some((date, 1)),
        rest => {
            let n: u32 = rest.strip_prefix('-')?.parse().ok()?;
            (n >= 2).then_some((date, n))
        }
    }
}

/// Whether `name` is a day directory's.
pub(crate) fn is_day(name: &str) -> bool {
    parse_day(name).is_some()
}

/// The day directories in a session's `dir`, oldest first.
fn day_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut days: Vec<(String, u32, PathBuf)> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let name = e.file_name();
            let (date, n) = parse_day(name.to_str()?)?;
            Some((date.to_owned(), n, e.path()))
        })
        .collect();
    days.sort();
    days.into_iter().map(|(_, _, path)| path).collect()
}

/// Make `dir/<name>`, or `<name>-2`, `-3`... when that is there already: a day directory is
/// never written over.
fn new_day_dir(dir: &Path, name: &str) -> io::Result<PathBuf> {
    for n in 1..1000 {
        let target = match n {
            1 => dir.join(name),
            n => dir.join(format!("{name}-{n}")),
        };
        match std::fs::create_dir(&target) {
            Ok(()) => return Ok(target),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other(format!("too many directories for {name}")))
}

/// The newest day directory's `output.log`, while it is not gzipped.
fn newest_closed_output(dir: &Path) -> Option<PathBuf> {
    let path = day_dirs(dir).pop()?.join("output.log");
    path.is_file().then_some(path)
}

/// The start of an output record.
#[derive(Deserialize)]
struct Head {
    seq: u64,
    ts: u64,
}

/// A file's first record, if it has a whole one.
fn first_record(path: &Path) -> Option<Head> {
    let mut line = Vec::new();
    BufReader::new(File::open(path).ok()?)
        .read_until(b'\n', &mut line)
        .ok()?;
    serde_json::from_slice(&line).ok()
}

/// The last `seq` in the day directories of `dir`, newest first (0 when no day has output):
/// where a session with no live output carries on from.
fn closed_last_seq(dir: &Path) -> io::Result<u64> {
    for day in day_dirs(dir).into_iter().rev() {
        let plain = day.join("output.log");
        let seq = match File::open(&plain) {
            Ok(mut file) => last_record(&mut file, &plain)?.0,
            Err(_) => 0,
        };
        if seq > 0 {
            return Ok(seq);
        }
        let gz = day.join("output.log.gz");
        if gz.is_file() {
            let seq = last_seq_gz(&gz)?;
            if seq > 0 {
                return Ok(seq);
            }
        }
    }
    Ok(0)
}

/// The last record's `seq` in a gzipped `output.log` (0 for one with no record).
fn last_seq_gz(path: &Path) -> io::Result<u64> {
    let mut reader = BufReader::new(GzDecoder::new(File::open(path)?));
    let (mut line, mut last) = (Vec::new(), Vec::new());
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if line.last() == Some(&b'\n') {
            std::mem::swap(&mut line, &mut last);
        }
    }
    if last.is_empty() {
        return Ok(0);
    }
    let head: Head = serde_json::from_slice(&last).map_err(|e| unreadable(path, e))?;
    Ok(head.seq)
}

fn unreadable(path: &Path, e: serde_json::Error) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("{}: last record unreadable: {e}", path.display()),
    )
}

/// What a [`sweep`] did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Swept {
    /// Files gzipped.
    pub compressed: usize,
    /// Day directories deleted.
    pub deleted: usize,
    /// Files and directories it could not do; the next sweep tries them again.
    pub failed: usize,
}

/// Go through every session's directory in `logs`: delete each day directory whose newest
/// file was last written more than `keep_days` days before `now_ms` (`0` deletes none), and
/// gzip the files of the rest. A session's newest day directory is left as it is (the
/// scroll-back reads it), and its newest with any output in it is never deleted: a session
/// with no live output carries its `seq` on from there. Nothing that is not a day directory
/// is touched. One file at a time; this blocks.
///
/// One sweep at a time over a directory, whoever runs it (`.sweep.lock` in `logs`): a second
/// gateway started on the same files would remove this one's `.gz.tmp` and write its own in
/// its place. A sweep that finds another running does nothing.
pub fn sweep(logs: &Path, keep_days: u32, now_ms: u64) -> Swept {
    let mut swept = Swept::default();
    let Ok(sessions) = std::fs::read_dir(logs) else {
        return swept;
    };
    let lock = OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs.join(SWEEP_LOCK));
    // A directory that cannot be locked (or a file system that has no locks) is swept anyway.
    if let Ok(lock) = &lock
        && let Err(std::fs::TryLockError::WouldBlock) = lock.try_lock()
    {
        tracing::info!("{}: another sweep is running", logs.display());
        return swept;
    }
    for session in sessions.flatten() {
        let mut days = day_dirs(&session.path());
        let newest = days.pop();
        let last_output = newest
            .iter()
            .chain(days.iter().rev())
            .find(|day| has_output(day))
            .cloned();
        for day in days {
            let kept_for_seq = last_output.as_ref() == Some(&day);
            if keep_days > 0 && !kept_for_seq && past(&day, keep_days, now_ms) {
                match std::fs::remove_dir_all(&day) {
                    Ok(()) => {
                        tracing::info!("{}: past {keep_days} days, deleted", day.display());
                        swept.deleted += 1;
                    }
                    Err(e) => {
                        tracing::warn!("{}: not deleted: {e}", day.display());
                        swept.failed += 1;
                    }
                }
            } else {
                compress_day(&day, &mut swept);
            }
        }
    }
    swept
}

/// Held for the length of a [`sweep`], in the logs directory.
const SWEEP_LOCK: &str = ".sweep.lock";

/// Whether `day` holds any output: a record in its `output.log`, gzipped or not.
fn has_output(day: &Path) -> bool {
    let plain = std::fs::metadata(day.join("output.log")).is_ok_and(|m| m.len() > 0);
    plain
        || File::open(day.join("output.log.gz"))
            .is_ok_and(|gz| GzDecoder::new(gz).read(&mut [0]).is_ok_and(|n| n > 0))
}

/// Whether `day`'s newest file (the directory itself, if it is empty) was last written more
/// than `keep_days` days before `now_ms`.
fn past(day: &Path, keep_days: u32, now_ms: u64) -> bool {
    let modified = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let newest = std::fs::read_dir(day)
        .ok()
        .and_then(|files| files.flatten().filter_map(|f| modified(&f.path())).max())
        .or_else(|| modified(day));
    let Some(newest) = newest.and_then(|t| t.duration_since(UNIX_EPOCH).ok()) else {
        return false;
    };
    let window = u128::from(keep_days) * u128::from(DAY_MS);
    u128::from(now_ms) > newest.as_millis() + window
}

/// Gzip every file of `day` that is not gzipped yet.
fn compress_day(day: &Path, swept: &mut Swept) {
    let Ok(files) = std::fs::read_dir(day) else {
        return;
    };
    let mut plain = Vec::new();
    for file in files.flatten() {
        let path = file.path();
        match path.extension().and_then(|e| e.to_str()) {
            // Cut short by a crash: its plain file is still there to do again.
            Some("tmp") => {
                let _ = std::fs::remove_file(&path);
            }
            Some("gz") => {}
            _ if file.file_type().is_ok_and(|t| t.is_file()) => plain.push(path),
            _ => {}
        }
    }
    plain.sort();
    for path in plain {
        match compress(&path) {
            Ok(()) => swept.compressed += 1,
            Err(e) => {
                tracing::warn!("{}: not gzipped: {e}", path.display());
                swept.failed += 1;
            }
        }
    }
}

/// `path` becomes `path.gz` with the same modified time: written beside it as `.gz.tmp`,
/// synced, renamed, and only then is the plain file removed.
fn compress(path: &Path) -> io::Result<()> {
    let with = |suffix: &str| {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        PathBuf::from(name)
    };
    let (gz, tmp) = (with(".gz"), with(".gz.tmp"));
    // Renamed before a crash and the plain file not yet removed: the `.gz` is whole.
    if !gz.exists() {
        let mut plain = File::open(path)?;
        let modified = plain.metadata()?.modified()?;
        let mut encoder =
            GzEncoder::new(BufWriter::new(File::create(&tmp)?), Compression::default());
        io::copy(&mut plain, &mut encoder)?;
        let file = encoder.finish()?.into_inner().map_err(|e| e.into_error())?;
        file.set_modified(modified)?;
        file.sync_all()?;
        std::fs::rename(&tmp, &gz)?;
    }
    std::fs::remove_file(path)
}

/// Run [`sweep`] over `logs` now and again each time `wake` is told (a session's files
/// moved), never two at once.
///
/// Each sweep has a thread of its own, not one of the runtime's blocking pool: a runtime
/// that is dropped waits for that pool's tasks, and stopping the gateway must not wait out a
/// long pass (the first after an update gzips weeks of logs). Cut short by the process
/// ending, a file is left as `.gz.tmp` beside its plain one and done again.
pub(crate) async fn sweeper(logs: PathBuf, keep_days: u32, clock: Clock, wake: Arc<Notify>) {
    loop {
        let (dir, now) = (logs.clone(), clock());
        let started = std::time::Instant::now();
        let (done, swept) = tokio::sync::oneshot::channel();
        let thread = std::thread::Builder::new()
            .name("log-sweep".to_owned())
            .spawn(move || {
                let _ = done.send(sweep(&dir, keep_days, now));
            });
        match thread {
            Ok(_) => match swept.await {
                Ok(swept) if swept != Swept::default() => tracing::info!(
                    compressed = swept.compressed,
                    deleted = swept.deleted,
                    failed = swept.failed,
                    "logs swept in {:.1?}",
                    started.elapsed()
                ),
                Ok(_) => {}
                Err(_) => tracing::warn!("the log sweep stopped"),
            },
            Err(e) => tracing::warn!("no thread for the log sweep: {e}"),
        }
        wake.notified().await;
    }
}

/// The last record's `seq` (0 for an empty file), cutting off a partial last line.
fn recover(file: &mut File, path: &Path) -> io::Result<u64> {
    let len = file.metadata()?.len();
    let (seq, keep) = last_record(file, path)?;
    truncate(file, path, keep, len)?;
    Ok(seq)
}

/// The last whole record's `seq` and where it ends (both 0 for a file with none).
fn last_record(file: &mut File, path: &Path) -> io::Result<(u64, u64)> {
    let len = file.metadata()?.len();
    let mut take = 4096u64;
    loop {
        let start = len.saturating_sub(take);
        let mut tail = vec![0; (len - start) as usize];
        file.seek(SeekFrom::Start(start))?;
        file.read_exact(&mut tail)?;
        let Some(end) = tail.iter().rposition(|&b| b == b'\n') else {
            if start == 0 {
                return Ok((0, 0));
            }
            take *= 2;
            continue;
        };
        let line_start = match tail[..end].iter().rposition(|&b| b == b'\n') {
            Some(i) => i + 1,
            None if start == 0 => 0,
            None => {
                take *= 2;
                continue;
            }
        };
        let record: Head =
            serde_json::from_slice(&tail[line_start..end]).map_err(|e| unreadable(path, e))?;
        return Ok((record.seq, start + end as u64 + 1));
    }
}

fn truncate(file: &File, path: &Path, keep: u64, len: u64) -> io::Result<()> {
    if keep < len {
        tracing::warn!(
            "{}: dropping {} bytes of an unfinished last record",
            path.display(),
            len - keep
        );
        file.set_len(keep)?;
    }
    Ok(())
}

/// [`read_disk`], with nothing from a file that is not there (just moved, or just gzipped).
fn read_disk_if_there(path: &Path, lo: u64, hi: u64) -> io::Result<Vec<Chunk>> {
    match read_disk(path, lo, hi) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        other => other,
    }
}

/// The records with `seq` in `lo..=hi` from the file.
fn read_disk(path: &Path, lo: u64, hi: u64) -> io::Result<Vec<Chunk>> {
    let mut reader = BufReader::new(File::open(path)?);
    let len = reader.get_ref().metadata()?.len();
    // The smallest offset whose next record has seq >= lo.
    let (mut a, mut b) = (0u64, len);
    while a < b {
        let mid = a + (b - a) / 2;
        match record_from(&mut reader, mid, len)? {
            Some((_, seq)) if seq < lo => a = mid + 1,
            _ => b = mid,
        }
    }
    let mut out = Vec::new();
    seek_line(&mut reader, a)?;
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 || line.last() != Some(&b'\n') {
            break;
        }
        let Ok(record) = serde_json::from_slice::<Record>(&line) else {
            continue;
        };
        if record.seq > hi {
            break;
        }
        if record.seq >= lo {
            out.push(Chunk {
                seq: record.seq,
                text: record.text,
            });
        }
    }
    Ok(out)
}

/// Position `reader` at the first line starting at or after `pos`.
fn seek_line(reader: &mut BufReader<File>, pos: u64) -> io::Result<u64> {
    if pos == 0 {
        reader.seek(SeekFrom::Start(0))?;
        return Ok(0);
    }
    reader.seek(SeekFrom::Start(pos - 1))?;
    let skipped = reader.skip_until(b'\n')?;
    Ok(pos - 1 + skipped as u64)
}

/// The first readable record starting at or after `pos` (its offset and `seq`), or `None` at
/// the end of the file.
fn record_from(reader: &mut BufReader<File>, pos: u64, len: u64) -> io::Result<Option<(u64, u64)>> {
    let mut at = seek_line(reader, pos)?;
    let mut line = Vec::new();
    while at < len {
        line.clear();
        let n = reader.read_until(b'\n', &mut line)?;
        if n == 0 || line.last() != Some(&b'\n') {
            break;
        }
        if let Ok(record) = serde_json::from_slice::<Record>(&line) {
            return Ok(Some((at, record.seq)));
        }
        at += n as u64;
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use super::*;

    thread_local! {
        /// The test's time: each test is its own thread, and the logs ask on it.
        static NOW: Cell<u64> = const { Cell::new(DAY_MS * 20_000) };
    }

    fn clock() -> u64 {
        NOW.with(Cell::get)
    }

    /// Set the time to `ms` into day `day` (days since the epoch).
    fn at(day: u64, ms: u64) {
        NOW.with(|now| now.set(day * DAY_MS + ms));
    }

    fn segment(dir: &Path) -> Arc<Segment> {
        Segment::open(dir, clock, Arc::new(Notify::new()))
    }

    fn open(dir: &Path, memory_limit: usize) -> OutputLog {
        OutputLog::open(segment(dir), memory_limit).unwrap()
    }

    fn texts(chunks: &[Chunk]) -> Vec<(u64, &str)> {
        chunks.iter().map(|c| (c.seq, c.text.as_str())).collect()
    }

    /// The chunks `lo..=hi` of `all` (seq n is all[n-1]).
    fn expected(all: &[Chunk], lo: u64, hi: u64) -> Vec<Chunk> {
        all.iter()
            .filter(|c| c.seq >= lo && c.seq <= hi)
            .cloned()
            .collect()
    }

    #[test]
    fn ranges() {
        let r = |q: HistoryQuery| q.range(10);
        assert_eq!(r(HistoryQuery::after(0, 3)), (1, 3));
        assert_eq!(r(HistoryQuery::after(8, 5)), (9, 10));
        assert_eq!(r(HistoryQuery::after(10, 5)), (11, 10));
        assert_eq!(r(HistoryQuery::after(50, 5)), (51, 10));
        assert_eq!(r(HistoryQuery::before(5, 2)), (3, 4));
        assert_eq!(r(HistoryQuery::before(3, 9)), (1, 2));
        assert_eq!(r(HistoryQuery::before(1, 9)), (1, 0));
        assert_eq!(r(HistoryQuery::before(99, 3)), (8, 10));
        assert_eq!(r(HistoryQuery::latest(4)), (7, 10));
        assert_eq!(r(HistoryQuery::latest(0)), (11, 10));
        let both = HistoryQuery {
            after_seq: Some(2),
            before_seq: Some(6),
            max_chunks: 9,
        };
        assert_eq!(r(both), (3, 5));
        assert_eq!(HistoryQuery::latest(5).range(0), (1, 0));
    }

    #[test]
    fn every_query_across_the_memory_disk_boundary() {
        let dir = tempfile::tempdir().unwrap();
        // 40 bytes of memory: the last four or five chunks.
        let log = open(dir.path(), 40);
        let mut all = Vec::new();
        for i in 1..=60u64 {
            // Newlines, quotes and non-ASCII must survive the JSON line.
            let text = format!("l{i}\r\n\"█\"{}", "x".repeat((i % 7) as usize));
            let chunk = log.append(text);
            assert_eq!(chunk.seq, i);
            all.push(chunk);
        }
        assert!(log.in_memory() < 10, "{}", log.in_memory());
        for max in [0u32, 1, 3, 7, 100] {
            for seq in 0..=63u64 {
                let q = HistoryQuery::after(seq, max);
                let (lo, hi) = q.range(60);
                let h = log.history(q).unwrap();
                assert_eq!(h.from_seq, seq + 1);
                assert_eq!(h.chunks, expected(&all, lo, hi), "after {seq} max {max}");
                let q = HistoryQuery::before(seq, max);
                let (lo, hi) = q.range(60);
                let h = log.history(q).unwrap();
                assert_eq!(h.from_seq, lo);
                assert_eq!(h.chunks, expected(&all, lo, hi), "before {seq} max {max}");
            }
        }
        let h = log.history(HistoryQuery::latest(100)).unwrap();
        assert_eq!((h.from_seq, h.chunks), (1, all.clone()));

        // Reopened, everything comes from disk and seq continues.
        drop(log);
        let log = open(dir.path(), 40);
        assert_eq!(log.last_seq(), 60);
        assert_eq!(log.in_memory(), 0);
        assert_eq!(
            log.history(HistoryQuery::after(55, 3)).unwrap().chunks,
            all[55..58]
        );
        assert_eq!(log.append("next".into()).seq, 61);
    }

    #[test]
    fn a_partial_last_record_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let log = open(dir.path(), 1 << 20);
        log.append("one".into());
        log.append("two".into());
        drop(log);
        let path = dir.path().join("output.log");
        let mut f = OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(br#"{"seq":3,"ts":1,"te"#).unwrap();
        drop(f);
        let log = open(dir.path(), 1 << 20);
        assert_eq!(log.last_seq(), 2);
        assert_eq!(log.append("three".into()).seq, 3);
        let h = log.history(HistoryQuery::after(0, 10)).unwrap();
        assert_eq!(
            texts(&h.chunks),
            [(1, "one"), (2, "two"), (3, "three")],
            "{:?}",
            std::fs::read_to_string(&path)
        );
    }

    #[test]
    fn long_records_and_an_empty_file() {
        let dir = tempfile::tempdir().unwrap();
        let log = open(dir.path(), 0);
        assert_eq!(log.last_seq(), 0);
        assert_eq!(
            log.history(HistoryQuery::latest(10)).unwrap(),
            History {
                from_seq: 1,
                chunks: vec![]
            }
        );
        // Longer than the 4 KiB first read at start-up.
        let big = "y".repeat(10_000);
        log.append(big.clone());
        log.append(big.clone());
        drop(log);
        let log = open(dir.path(), 0);
        assert_eq!(log.last_seq(), 2);
        let h = log.history(HistoryQuery::before(3, 1)).unwrap();
        assert_eq!(texts(&h.chunks), [(2, big.as_str())]);
    }

    #[test]
    fn a_single_oversized_chunk_stays_in_memory() {
        let dir = tempfile::tempdir().unwrap();
        let log = open(dir.path(), 4);
        log.append("0123456789".into());
        assert_eq!(log.in_memory(), 1);
        log.append("abcdefghij".into());
        assert_eq!(log.in_memory(), 1);
    }
    /// A day count for the tests: 2024-10-04.
    const DAY: u64 = 20_000;

    /// Everything a session writes to, on the test clock.
    struct Session {
        segment: Arc<Segment>,
        log: OutputLog,
        sent: LineLog,
        brain: LineLog,
        notes: LineLog,
        position: LineLog,
        capture: DayCapture,
    }

    fn session(dir: &Path) -> Session {
        let segment = segment(dir);
        Session {
            log: OutputLog::open(Arc::clone(&segment), 1 << 20).unwrap(),
            sent: LineLog::new(&segment, "sent.log"),
            brain: LineLog::new(&segment, "brain.log"),
            notes: LineLog::new(&segment, "notes.log"),
            position: LineLog::new(&segment, "position.log"),
            capture: DayCapture::create(Arc::clone(&segment)).unwrap(),
            segment,
        }
    }

    impl Session {
        /// One write to each of the seven files, each saying `what`.
        fn write(&mut self, what: &str) -> Chunk {
            self.capture.record_received(what.as_bytes()).unwrap();
            let chunk = self.log.append(what.to_owned());
            self.capture.record_sent(what.as_bytes()).unwrap();
            for log in [&self.sent, &self.brain, &self.notes, &self.position] {
                log.append(&serde_json::json!({ "text": what }));
            }
            chunk
        }
    }

    fn read(path: PathBuf) -> String {
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    fn gunzip(path: &Path) -> Vec<u8> {
        let mut bytes = Vec::new();
        GzDecoder::new(File::open(path).unwrap())
            .read_to_end(&mut bytes)
            .unwrap();
        bytes
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn days_are_named_and_told_from_other_directories() {
        assert_eq!(day_name(0), "1970-01-01");
        assert_eq!(day_name(19_782), "2024-02-29");
        assert_eq!(day_name(19_783), "2024-03-01");
        assert_eq!(day_name(20_758), "2026-11-01");
        assert_eq!(day_name(20_453), "2025-12-31");
        assert_eq!(parse_day("2026-12-13"), Some(("2026-12-13", 1)));
        assert_eq!(parse_day("2026-12-13-2"), Some(("2026-12-13", 2)));
        assert_eq!(parse_day("2026-12-13-12"), Some(("2026-12-13", 12)));
        for other in [
            "2026-12-13-1",
            "2026-12-13-",
            "2026-12-13x",
            "2026-12-1",
            "20261213",
            "hung-up",
            "2026_12_13",
            "",
        ] {
            assert_eq!(parse_day(other), None, "{other:?}");
        }
    }

    #[test]
    fn the_first_write_of_a_later_day_moves_every_file() {
        let dir = tempfile::tempdir().unwrap();
        let live = dir.path().join("kasimir");
        at(DAY, 1_000);
        let mut s = session(&live);
        s.segment.set_attached(true);
        assert_eq!(s.write("one").seq, 1);
        assert_eq!(s.write("two").seq, 2);
        // A hang-up's marker lives beside the logs and is no part of a day.
        std::fs::write(live.join("hung-up"), "1\n").unwrap();

        // The next day, and the bytes off the socket are its first write.
        at(DAY + 1, 5);
        assert_eq!(s.write("three").seq, 3, "seq carries on");

        let day = live.join(day_name(DAY));
        assert_eq!(names(&day), {
            let mut all = FILES.map(str::to_owned).to_vec();
            all.sort();
            all
        });
        assert_eq!(
            names(&live),
            [
                "2024-10-04",
                "brain.log",
                "hung-up",
                "notes.log",
                "output.log",
                "position.log",
                "raw.bin",
                "sent.bin",
                "sent.log"
            ]
        );
        // Nothing is in neither place, and nothing in both.
        for name in ["raw.bin", "sent.bin"] {
            assert_eq!(read(day.join(name)), "onetwo", "{name}");
            assert_eq!(read(live.join(name)), "three", "{name}");
        }
        for name in ["sent.log", "notes.log", "position.log"] {
            let line = |what: &str| format!("{{\"text\":\"{what}\"}}\n");
            assert_eq!(read(day.join(name)), line("one") + &line("two"), "{name}");
            assert_eq!(read(live.join(name)), line("three"), "{name}");
        }
        let seqs = |path: PathBuf| -> Vec<u64> {
            read(path)
                .lines()
                .map(|l| serde_json::from_str::<Head>(l).unwrap().seq)
                .collect()
        };
        assert_eq!(seqs(day.join("output.log")), [1, 2]);
        assert_eq!(seqs(live.join("output.log")), [3]);
        // A brain was attached: the new day's brain.log starts by saying so, so the day is a
        // recording by itself.
        let brain = read(live.join("brain.log"));
        let mut lines = brain.lines();
        assert_eq!(
            serde_json::from_str::<BrainRecord>(lines.next().unwrap()).unwrap(),
            BrainRecord {
                seq: 2,
                ts: (DAY + 1) * DAY_MS + 5,
                attached: Some(true),
                msg: None
            }
        );
        assert_eq!(lines.next(), Some(r#"{"text":"three"}"#));
        assert_eq!(lines.next(), None);
        assert_eq!(read(day.join("brain.log")).lines().count(), 2);

        // Later the same day nothing moves.
        at(DAY + 1, DAY_MS - 1);
        s.write("four");
        assert_eq!(seqs(live.join("output.log")), [3, 4]);
        assert_eq!(day_dirs(&live), [day]);
    }

    #[test]
    fn only_the_session_s_own_writes_start_a_day() {
        let dir = tempfile::tempdir().unwrap();
        at(DAY, 0);
        let mut s = session(dir.path());
        s.write("one");
        // A notice from the brain after midnight, the session silent: it joins the live file.
        at(DAY + 1, 0);
        s.notes.append(&serde_json::json!({ "text": "late" }));
        assert!(day_dirs(dir.path()).is_empty());
        assert_eq!(read(dir.path().join("notes.log")).lines().count(), 2);
        // No brain attached: the new brain.log says nothing by itself.
        s.capture.record_sent(b"x").unwrap();
        assert_eq!(day_dirs(dir.path()).len(), 1);
        assert!(!dir.path().join("brain.log").exists());
        // The clock going back moves nothing.
        at(DAY, 0);
        s.write("two");
        assert_eq!(day_dirs(dir.path()).len(), 1);
    }

    #[test]
    fn a_day_directory_is_never_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let taken = dir.path().join(day_name(DAY));
        std::fs::create_dir(&taken).unwrap();
        std::fs::write(taken.join("output.log"), "theirs").unwrap();
        at(DAY, 0);
        let mut s = session(dir.path());
        s.write("one");
        at(DAY + 1, 0);
        s.write("two");
        assert_eq!(read(taken.join("output.log")), "theirs");
        let second = dir.path().join(format!("{}-2", day_name(DAY)));
        assert_eq!(read(second.join("raw.bin")), "one");
        assert_eq!(day_dirs(dir.path()), [taken, second]);
    }

    #[test]
    fn history_reads_the_newest_day_and_starts_at_the_oldest_chunk_left() {
        let logs = tempfile::tempdir().unwrap();
        let live = logs.path().join("kasimir");
        at(DAY, 0);
        // No memory to speak of: the answers come from the files.
        let log = open(&live, 0);
        let mut all = Vec::new();
        for i in 1..=5 {
            all.push(log.append(format!("a{i}")));
        }
        at(DAY + 1, 0);
        for i in 6..=8 {
            all.push(log.append(format!("b{i}")));
        }
        let history = |q: HistoryQuery| {
            let h = log.history(q).unwrap();
            (
                h.from_seq,
                h.chunks.iter().map(|c| c.seq).collect::<Vec<_>>(),
            )
        };
        // Yesterday is one day directory, not gzipped: everything is still there.
        assert_eq!(sweep(logs.path(), 0, clock()), Swept::default());
        let h = log.history(HistoryQuery::latest(100)).unwrap();
        assert_eq!((h.from_seq, h.chunks), (1, all.clone()));
        assert_eq!(history(HistoryQuery::before(4, 2)), (2, vec![2, 3]));
        assert_eq!(
            history(HistoryQuery::after(3, 10)),
            (4, vec![4, 5, 6, 7, 8])
        );
        assert_eq!(history(HistoryQuery::before(8, 3)), (5, vec![5, 6, 7]));

        // A day on, the first day is gzipped and no longer answered from.
        at(DAY + 2, 0);
        all.push(log.append("c9".into()));
        assert_eq!(
            sweep(logs.path(), 0, clock()),
            Swept {
                compressed: 1,
                ..Swept::default()
            }
        );
        assert_eq!(names(&live.join(day_name(DAY))), ["output.log.gz"]);
        assert_eq!(history(HistoryQuery::latest(100)), (6, vec![6, 7, 8, 9]));
        assert_eq!(history(HistoryQuery::before(8, 3)), (6, vec![6, 7]));
        assert_eq!(history(HistoryQuery::before(4, 10)), (1, vec![]));
        // After a `seq` whose successors are gone: on from the oldest that is left.
        assert_eq!(history(HistoryQuery::after(0, 3)), (6, vec![6, 7, 8]));
        assert_eq!(history(HistoryQuery::after(2, 100)), (6, vec![6, 7, 8, 9]));
        assert_eq!(history(HistoryQuery::after(4, 1)), (6, vec![6]));
        assert_eq!(history(HistoryQuery::after(5, 2)), (6, vec![6, 7]));
        assert_eq!(history(HistoryQuery::after(8, 5)), (9, vec![9]));
        assert_eq!(history(HistoryQuery::after(9, 5)), (10, vec![]));
        assert_eq!(history(HistoryQuery::after(1, 0)), (2, vec![]));
        let both = HistoryQuery {
            after_seq: Some(1),
            before_seq: Some(8),
            max_chunks: 10,
        };
        assert_eq!(history(both), (6, vec![6, 7]));
        // The texts are the ones written.
        assert_eq!(
            log.history(HistoryQuery::after(0, 100)).unwrap().chunks,
            all[5..]
        );
    }

    #[test]
    fn seq_carries_on_from_the_newest_day_with_output() {
        let dir = tempfile::tempdir().unwrap();
        at(DAY, 0);
        let mut s = session(dir.path());
        s.write("one");
        s.write("two");
        s.write("three");
        // The day turns on bytes that made no text (telnet options), and the gateway stops.
        at(DAY + 1, 0);
        s.capture.record_received(&[255, 251, 1]).unwrap();
        drop(s);
        assert!(!dir.path().join("output.log").exists());
        let day = dir.path().join(day_name(DAY));

        // Restarted: from the day's plain file.
        assert_eq!(open(dir.path(), 0).last_seq(), 3);
        // A later day with no output in it is passed over.
        std::fs::create_dir(dir.path().join(day_name(DAY + 1))).unwrap();
        std::fs::write(dir.path().join(day_name(DAY + 1)).join("brain.log"), "").unwrap();
        assert_eq!(open(dir.path(), 0).last_seq(), 3);
        // And from the gzipped one.
        compress(&day.join("output.log")).unwrap();
        assert_eq!(
            names(&day).iter().filter(|n| !n.ends_with(".gz")).count(),
            6
        );
        let log = open(dir.path(), 0);
        assert_eq!(log.last_seq(), 3);
        assert_eq!(log.append("four".into()).seq, 4);
        // No output anywhere: from the start.
        let empty = tempfile::tempdir().unwrap();
        std::fs::create_dir(empty.path().join("2026-01-01")).unwrap();
        assert_eq!(open(empty.path(), 0).last_seq(), 0);
    }

    /// `logs/kasimir/<day>/<name>` for each, holding `bytes`.
    fn days(logs: &Path, days: &[&str], files: &[(&str, &[u8])]) -> PathBuf {
        let session = logs.join("kasimir");
        for day in days {
            std::fs::create_dir_all(session.join(day)).unwrap();
            for (name, bytes) in files {
                std::fs::write(session.join(day).join(name), bytes).unwrap();
            }
        }
        session
    }

    fn set_modified(path: &Path, time: SystemTime) {
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(time)
            .unwrap();
    }

    #[test]
    fn the_sweep_gzips_every_day_but_the_newest() {
        let logs = tempfile::tempdir().unwrap();
        let output = "{\"seq\":1,\"ts\":1,\"text\":\"\u{2588} hello\\r\\n\"}\n".repeat(300);
        let raw: Vec<u8> = (0..=255u8).cycle().take(70_000).collect();
        let files: [(&str, &[u8]); 3] = [
            ("output.log", output.as_bytes()),
            ("raw.bin", &raw),
            ("brain.log", b""),
        ];
        let session = days(
            logs.path(),
            &["2026-12-10", "2026-12-11", "2026-12-11-2", "2026-12-12"],
            &files,
        );
        // Not days, so not the sweep's: the live files, a directory of the player's, and a
        // file beside the sessions.
        std::fs::write(session.join("output.log"), "live").unwrap();
        std::fs::create_dir(session.join("kept")).unwrap();
        std::fs::write(session.join("kept/raw.bin"), "mine").unwrap();
        std::fs::write(logs.path().join("note.txt"), "x").unwrap();
        // A sweep cut short while it gzipped a file.
        std::fs::write(session.join("2026-12-10/raw.bin.gz.tmp"), "half").unwrap();
        let written = UNIX_EPOCH + Duration::from_secs(1_790_000_000);
        set_modified(&session.join("2026-12-10/output.log"), written);

        let swept = sweep(logs.path(), 0, now_ms());
        assert_eq!(
            swept,
            Swept {
                compressed: 9,
                deleted: 0,
                failed: 0
            }
        );
        for day in ["2026-12-10", "2026-12-11", "2026-12-11-2"] {
            let day = session.join(day);
            assert_eq!(names(&day), ["brain.log.gz", "output.log.gz", "raw.bin.gz"]);
            assert_eq!(gunzip(&day.join("output.log.gz")), output.as_bytes());
            assert_eq!(gunzip(&day.join("raw.bin.gz")), raw);
            assert_eq!(gunzip(&day.join("brain.log.gz")), b"");
        }
        let gz = session.join("2026-12-10/output.log.gz");
        assert!(gz.metadata().unwrap().len() < output.len() as u64 / 10);
        assert_eq!(gz.metadata().unwrap().modified().unwrap(), written);
        assert_eq!(
            names(&session.join("2026-12-12")),
            ["brain.log", "output.log", "raw.bin"]
        );
        assert_eq!(read(session.join("output.log")), "live");
        assert_eq!(read(session.join("kept/raw.bin")), "mine");
        assert_eq!(read(logs.path().join("note.txt")), "x");
        // Done: a second sweep finds nothing to do.
        assert_eq!(sweep(logs.path(), 0, now_ms()), Swept::default());
    }

    #[test]
    fn a_gz_beside_its_plain_file_was_finished() {
        // Renamed into place, and the gateway stopped before the plain file was removed.
        let logs = tempfile::tempdir().unwrap();
        let session = days(logs.path(), &["2026-12-10", "2026-12-11"], &[]);
        let day = session.join("2026-12-10");
        std::fs::write(day.join("sent.log"), "plain").unwrap();
        std::fs::write(day.join("sent.log.gz"), "whole").unwrap();
        assert_eq!(sweep(logs.path(), 0, now_ms()).compressed, 1);
        assert_eq!(names(&day), ["sent.log.gz"]);
        assert_eq!(read(day.join("sent.log.gz")), "whole");
    }

    #[test]
    fn days_past_the_window_are_deleted() {
        let ago = |days: u64| SystemTime::now() - Duration::from_secs(days * 86_400 + 3_600);
        let make = || {
            let logs = tempfile::tempdir().unwrap();
            let session = days(
                logs.path(),
                &["2026-01-01", "2026-01-02", "2026-01-03", "2026-01-04"],
                &[("output.log", b"o"), ("raw.bin", b"r")],
            );
            // Named for its first day and written to long after: its newest file counts.
            set_modified(&session.join("2026-01-01/output.log"), ago(30));
            set_modified(&session.join("2026-01-01/raw.bin"), ago(1));
            for name in ["output.log", "raw.bin"] {
                set_modified(&session.join("2026-01-02").join(name), ago(3));
                set_modified(&session.join("2026-01-03").join(name), ago(2));
                // The newest day stays whatever its age: `seq` may carry on from it.
                set_modified(&session.join("2026-01-04").join(name), ago(40));
            }
            std::fs::create_dir(session.join("kept")).unwrap();
            std::fs::write(session.join("kept/x"), "x").unwrap();
            set_modified(&session.join("kept/x"), ago(400));
            std::fs::write(session.join("notes.log"), "live").unwrap();
            set_modified(&session.join("notes.log"), ago(400));
            (logs, session)
        };

        let (logs, session) = make();
        let swept = sweep(logs.path(), 2, now_ms());
        assert_eq!((swept.deleted, swept.compressed, swept.failed), (2, 2, 0));
        assert_eq!(
            names(&session),
            ["2026-01-01", "2026-01-04", "kept", "notes.log"]
        );

        // 0 keeps every day.
        let (logs, session) = make();
        let swept = sweep(logs.path(), 0, now_ms());
        assert_eq!((swept.deleted, swept.compressed, swept.failed), (0, 6, 0));
        assert_eq!(names(&session).len(), 6);

        // 90 days, the default, keeps these.
        let (logs, _session) = make();
        assert_eq!(sweep(logs.path(), 90, now_ms()).deleted, 0);
    }

    #[test]
    fn an_answer_past_a_gap_starts_at_the_oldest_chunk_wherever_it_is() {
        let logs = tempfile::tempdir().unwrap();
        let live = logs.path().join("kasimir");
        at(DAY, 0);
        // Memory holds the last six chunks: further back than the newest day's first.
        let log = open(&live, 12);
        let mut next = 0;
        for (day, chunks) in [(0, 5), (1, 3), (2, 2), (3, 1)] {
            at(DAY + day, 0);
            for _ in 0..chunks {
                next += 1;
                assert_eq!(log.append(format!("{next:02}")).seq, next);
            }
        }
        assert_eq!(log.in_memory(), 6);
        // The first two days are gzipped; the third (9 and 10) is the newest and plain.
        assert_eq!(sweep(logs.path(), 0, clock()).compressed, 2);
        let seqs = |q: HistoryQuery| {
            let h = log.history(q).unwrap();
            (
                h.from_seq,
                h.chunks.iter().map(|c| c.seq).collect::<Vec<_>>(),
            )
        };
        assert_eq!(seqs(HistoryQuery::after(0, 3)), (6, vec![6, 7, 8]));
        assert_eq!(
            seqs(HistoryQuery::after(2, 100)),
            (6, vec![6, 7, 8, 9, 10, 11])
        );
        assert_eq!(
            seqs(HistoryQuery::latest(100)),
            (6, vec![6, 7, 8, 9, 10, 11])
        );
    }

    #[test]
    fn one_sweep_at_a_time_over_a_directory() {
        let logs = tempfile::tempdir().unwrap();
        let session = days(
            logs.path(),
            &["2026-12-10", "2026-12-11"],
            &[("raw.bin", b"r")],
        );
        // Another gateway on the same files is in the middle of its sweep.
        let theirs = File::options()
            .create(true)
            .append(true)
            .open(logs.path().join(SWEEP_LOCK))
            .unwrap();
        theirs.try_lock().unwrap();
        assert_eq!(sweep(logs.path(), 1, now_ms()), Swept::default());
        assert_eq!(names(&session.join("2026-12-10")), ["raw.bin"]);
        drop(theirs);
        assert_eq!(sweep(logs.path(), 0, now_ms()).compressed, 1);
        assert_eq!(names(&session.join("2026-12-10")), ["raw.bin.gz"]);
        // The lock is no session's directory.
        assert_eq!(sweep(logs.path(), 0, now_ms()), Swept::default());
    }

    #[test]
    fn the_newest_day_with_output_outlives_the_window() {
        // The last output was long ago, and the days since hold only bytes that made no text.
        let logs = tempfile::tempdir().unwrap();
        let live = logs.path().join("kasimir");
        at(DAY, 0);
        let mut s = session(&live);
        s.write("one");
        s.write("two");
        for day in 1..=3 {
            at(DAY + day, 0);
            s.capture.record_received(&[255, 251, 1]).unwrap();
        }
        drop(s);
        let dirs = day_dirs(&live);
        assert_eq!(dirs.len(), 3);
        for day in &dirs {
            for name in names(day) {
                set_modified(
                    &day.join(name),
                    SystemTime::now() - Duration::from_secs(40 * 86_400),
                );
            }
        }
        let swept = sweep(logs.path(), 7, now_ms());
        assert_eq!((swept.deleted, swept.failed), (1, 0));
        // The first day has the output (kept, gzipped); the last is the newest (kept as it is).
        assert_eq!(day_dirs(&live), [dirs[0].clone(), dirs[2].clone()]);
        assert!(names(&dirs[0]).contains(&"output.log.gz".to_owned()));
        assert!(!live.join("output.log").exists());
        assert_eq!(open(&live, 0).last_seq(), 2, "seq carries on");
        // And again, with it gzipped.
        assert_eq!(sweep(logs.path(), 7, now_ms()).deleted, 0);
        assert_eq!(open(&live, 0).last_seq(), 2);
    }
}
