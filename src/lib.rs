//! The desktop client of aildb (`docs/desktop.md`): a window in which
//! a directory is indexed and searched and the file of an index is
//! built, checked and searched. `App` is its state and `update` what a
//! message does to it; the work itself is in `work`, on a thread of
//! its own, and comes back as a message. The window calls the library
//! of aildb and starts no command of it; the one program it starts is
//! the one of the system that opens a file (`work::opener`).

pub mod feed;
pub mod glow;
pub mod icons;
pub mod settings;
pub mod start;
pub mod theme;
mod view;
pub mod work;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use iced::Task;
use iced::futures::StreamExt;
use iced::widget::operation;
use iced::widget::scrollable::AbsoluteOffset;

use aildb::error::{Error, Result};
use aildb::index::Progress;
use settings::{Settings, Tab};
use work::{
    Asked, Browsed, Building, Commit, Engines, Found, Indexing, Kind, Origin, Ran, Repository, Row,
    Shown, Taken, Tended,
};

/// The version of this program, the revision of its sources, and the
/// revision of the engine that is built into it, as `build.rs` read
/// them; the version of the engine is `aildb::VERSION`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REVISION: &str = env!("AILDB_DESKTOP_REVISION");
pub const ENGINE_REVISION: &str = env!("AILDB_ENGINE_REVISION");

/// What `aildb-desktop --version` prints and the window shows: this
/// program and the engine in it, each with its version and the
/// revision of its sources.
pub fn versions() -> [String; 2] {
    [
        format!("aildb-desktop {VERSION} ({REVISION})"),
        format!("engine aildb {} ({ENGINE_REVISION})", aildb::VERSION),
    ]
}

/// The names by which the window finds two of its widgets.
pub const FEED: &str = "feed";
pub const COMPOSER: &str = "composer-input";

/// The space between two turns of the feed and the space after the
/// last.
pub(crate) const FEED_GAP: f32 = 22.0;
pub(crate) const FEED_END: f32 = 20.0;

/// What the status indicator says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Working(String),
    Done(String),
    Failed(String),
}

/// The outcome of one query turn in the main search feed.
#[derive(Clone, Debug, PartialEq)]
pub enum TurnOutcome {
    Searching,
    Results(Found),
    /// The directory has no index: nothing was searched.
    NoIndex,
    Error(String),
}

/// One prompt-and-results turn in the main text interaction feed.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub query: String,
    /// The picture searched for, if this turn was a search by picture.
    pub image: Option<work::QueryPicture>,
    /// What was asked beside the words, as `Asked::set` names it.
    pub set: Vec<(&'static str, String)>,
    /// Whether the records below the least score are shown too.
    pub below_shown: bool,
    /// Why the search was not on the device that was chosen, if it
    /// was not: `App::device_gone` as this search found it.
    pub note: Option<String>,
    pub outcome: TurnOutcome,
}

impl Turn {
    fn of(asked: &Asked, outcome: TurnOutcome) -> Turn {
        Turn {
            query: asked.query.clone(),
            image: asked.image.clone(),
            set: asked.set(),
            below_shown: false,
            note: None,
            outcome,
        }
    }

    /// The records of the turn that are shown.
    pub fn rows(&self) -> Vec<Row> {
        match &self.outcome {
            TurnOutcome::Results(found) => {
                let mut rows = found.rows.clone();
                if self.below_shown {
                    rows.extend(found.below.iter().cloned());
                }
                rows
            }
            _ => Vec::new(),
        }
    }
}

/// Where the feed is: how far it is scrolled, how high its window is
/// and how high what it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub offset: f32,
    pub height: f32,
    pub content: f32,
}

/// The questions asked of a source that is not the one in use, kept
/// until it is opened again.
#[derive(Clone, Debug, Default)]
struct Session {
    turns: Vec<Turn>,
    active_turn: Option<usize>,
    selected: Option<usize>,
    preview_open: bool,
    place: Option<Place>,
}

/// A picture search submitted while the attached picture's bytes and
/// thumbnail are still being read off the UI thread. Once
/// `QueryImageLoaded` arrives for `image_id`, the search either
/// dispatches with those exact bytes or fails cleanly with the
/// loader's error.
struct PendingSearch {
    session: u64,
    image_id: u64,
    target: PathBuf,
    asked: Asked,
}

/// The record a preview is read for: the state of the index it is
/// read from, by the number that is counted up whenever the index may
/// be another, the view it is in, the name of the record, and the
/// version of its file, which tells a record of an earlier search
/// from one of the same name of a later one. What was read for
/// another than the one in view is let go.
pub type Previewing = (u64, Tab, String, String);

#[derive(Clone, Debug)]
pub enum Message {
    Tab(Tab),
    Light(bool),
    ToggleSidebar,
    ToggleOptions,
    /// Every option of a search as it is when nothing was asked.
    ClearOptions,
    TogglePathEntry,
    NewSession,
    // the targets
    Entry(String),
    AddEntry,
    PickDirectory,
    PickFile,
    Picked(Option<PathBuf>),
    Open(PathBuf),
    Pin(PathBuf),
    Remove(PathBuf),
    // a search
    Query(String),
    PickSearchImage,
    PickedSearchImage(Option<PathBuf>),
    ClearSearchImage,
    /// A query picture read and decoded as a small thumbnail, with the
    /// attachment id it was requested for.
    QueryImageLoaded(
        u64,
        std::result::Result<(std::sync::Arc<[u8]>, work::Pixels), String>,
    ),
    /// A file dropped onto the window from the desktop.
    FileDropped(PathBuf),
    Limit(String),
    Filters(String),
    Recall(String),
    Least(String),
    Stale(bool),
    Search,
    /// A search ended: the session it was started in, and what it
    /// found.
    Found(u64, std::result::Result<Found, String>),
    /// The records of a turn that are below the least score, shown.
    ShowBelow(usize),
    /// The feed was scrolled, or is of another height.
    Scrolled(Place),
    Select(usize),
    SelectResult(usize, usize),
    ClosePreview,
    /// The record of the preview, copied with where it is from.
    CopyExcerpt,
    /// The file of the record of the preview, opened by the system.
    OpenFile,
    // the index of a directory
    Model(String),
    PickModel,
    PickedModel(Option<PathBuf>),
    Projector(String),
    PickProjector,
    PickedProjector(Option<PathBuf>),
    SpeechModel(String),
    PickSpeechModel,
    PickedSpeechModel(Option<PathBuf>),
    DocumentPrefix(String),
    QueryPrefix(String),
    Lines(String),
    Bytes(String),
    Store(bool),
    Groups(bool),
    Integers(bool),
    Device(work::Device),
    RunIndex,
    /// The popup that asks for the index of a repository, opened and
    /// put away.
    OpenRepository,
    CloseRepository,
    RepositoryFrom(String),
    RepositoryOut(String),
    PickRepositoryOut,
    PickedRepositoryOut(Option<PathBuf>),
    RepositoryModel(String),
    PickRepositoryModel,
    PickedRepositoryModel(Option<PathBuf>),
    RepositoryDocument(String),
    RepositoryQuery(String),
    RunRepository,
    /// The Index view opened and a run of it begun, from Search.
    IndexAgain,
    StopIndex,
    /// How far a run of the index is, and how it ended: the run, by
    /// its number, and what it said.
    Progress(u64, Progress),
    Indexed(u64, std::result::Result<Ran, String>),
    // the browser
    Browse,
    /// The page after the one that is shown, or the one before it.
    BrowsePage(bool),
    /// A check or a page of the browser ended: the target it was
    /// started for, by its number, and what it found.
    Browsed(u64, std::result::Result<Browsed, String>),
    SelectRecord(usize),
    /// Every file that the index keeps written to a directory, which
    /// is asked for first.
    PickRestore,
    PickedRestore(Option<PathBuf>),
    /// The index written again without what was taken out of it, and
    /// with `true` in the version whose files are compressed.
    Compact(bool),
    /// Whether to compress is asked before it is done: no older aildb
    /// reads the index then.
    AskCompress(bool),
    /// A restore or a compaction ended: the target it was started for,
    /// by its number, whether it wrote the index again, and what it
    /// did.
    Tended(u64, bool, std::result::Result<Tended, String>),
    /// What the preview of a record shows beside its text, read from
    /// the index: the record it was read for, and what was read.
    Previewed(Previewing, Shown),
    /// A preview that was told to end has ended, with nothing.
    PreviewStopped,
    /// A cell of the grid of the preview pressed, by the number of
    /// its row and its column from 0: its whole text is shown under
    /// the grid, and no more when it is pressed again.
    Cell(u64, usize),
    /// The text of that cell put away.
    CloseCell,
    /// The picture of the preview zoomed and panned, or fitted to
    /// the pane again.
    Zoom(bool),
    /// The pictures of the results made small, each by its path, from
    /// the index as it was at this number of `index_seen`.
    Thumbs(u64, Vec<(work::Filed, work::Pixels)>),
    // a build
    BuildOut(String),
    BuildRecords(String),
    BuildVectors(String),
    PickBuildRecords,
    PickedBuildRecords(Option<PathBuf>),
    PickBuildVectors,
    PickedBuildVectors(Option<PathBuf>),
    PickBuildOut,
    PickedBuildOut(Option<PathBuf>),
    BuildDimension(String),
    BuildMeasure(&'static str),
    BuildIntegers(bool),
    BuildGroups(bool),
    RunBuild,
    /// A build ended: the file it wrote and what it said.
    Built(std::result::Result<(PathBuf, String), String>),
    // the MCP server
    Copy(usize),
}

/// What the popup says of a run that was stopped before it published.
const STOPPED: &str = "The run was stopped before it wrote anything.";

/// The input of the popup that is written into first.
const REPOSITORY: &str = "repository-from";

/// The index of a repository that is asked for in the popup.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Naming {
    pub of: Repository,
    /// What it is made with: what is offered, or the model that was
    /// named with the prefixes that were written for it.
    pub asked: Indexing,
    /// Where the model that is offered comes from.
    pub origin: Origin,
    /// What is offered: what the file of the index was made with, where
    /// it is there, and otherwise what a new one gets. The projector
    /// and the prefixes are of its model and of no other.
    pub offered: Indexing,
    /// The file that `offered` was read for, as it is named.
    offered_for: Option<PathBuf>,
    /// The model that was named, if it is not the one that is offered.
    model: Option<String>,
    /// The prefixes that were written for another model than the one
    /// that is offered.
    prefixes: (String, String),
    /// Whether the file of the index was named by who uses the window,
    /// and does not follow the address.
    pub out_named: bool,
}

impl Naming {
    /// The file of the index, in the directory of those of repositories
    /// and with the name of this one, until another is named.
    fn offer_file(&mut self) {
        if self.out_named {
            return;
        }
        self.of.out = match (self.of.from.trim(), work::repositories()) {
            ("", _) | (_, None) => PathBuf::new(),
            (_, Some(dir)) => dir.join(self.of.file_name()),
        };
    }

    /// Whether the model is another than the one that is offered, whose
    /// prefixes are known.
    pub fn other_model(&self) -> bool {
        self.offered.model.is_empty() || self.asked.model.trim() != self.offered.model
    }

    /// What the index is made with, as the file and the model are named
    /// now. An index that is there keeps what it has, but for what was
    /// written over it here: that it is asked for again, as it is with
    /// a password that is not kept, changes nothing of it. The model
    /// that is offered comes with its projector and its prefixes, and
    /// another has no projector and the prefixes written for it.
    fn fit(&mut self, settings: &Settings) {
        if self.offered_for.as_ref() != Some(&self.of.out) {
            let file = Some(self.of.out.as_path()).filter(|f| f.is_file());
            (self.offered, self.origin) = Indexing::of(
                file.unwrap_or(Path::new("")),
                settings.model.as_ref(),
                settings.last.as_ref(),
            );
            self.offered_for = Some(self.of.out.clone());
        }
        self.asked = self.offered.clone();
        // one that is named back is the one that is offered
        self.model
            .take_if(|m| !self.offered.model.is_empty() && m.trim() == self.offered.model);
        if let Some(model) = &self.model {
            self.asked.model = model.clone();
            self.asked.projector.clear();
        }
        // also before any model is named, where none is offered: their
        // inputs are there
        if self.other_model() {
            (self.asked.document_prefix, self.asked.query_prefix) = self.prefixes.clone();
        }
    }

    /// What is asked of a run that begins now: an input that was
    /// emptied has what is offered, and the file is looked at again.
    fn settle(&mut self) {
        self.offer_file();
        self.model.take_if(|m| m.trim().is_empty());
        self.offered_for = None;
    }
}

pub struct App {
    pub settings: Settings,
    settings_path: Option<PathBuf>,
    engines: Engines,
    pub sidebar_open: bool,
    pub options_open: bool,
    pub path_input_open: bool,
    pub entry: String,
    pub asked: Asked,
    pub turns: Vec<Turn>,
    /// The turns of the sources that are not in use, each by its
    /// path: a source that is opened again has its own back.
    kept: HashMap<PathBuf, Session>,
    /// Counted up when the turns are cleared, for a new session or
    /// another target: a search belongs to the one it began in.
    pub session: u64,
    /// Whether a search of this session is running.
    searching: bool,
    /// The source that each search under way was begun for, by its
    /// session: a search of a session that was cleared is not shown,
    /// and has refreshed the index of its directory all the same.
    /// And the sources that were opened while it was under way and
    /// were then other names of the file of its index: a run that
    /// writes the index again as a new file, when it has published,
    /// leaves such a name with the file it wrote before, which is the
    /// index of the search no longer when the search ends.
    searches: HashMap<u64, (PathBuf, Vec<PathBuf>)>,
    pub active_turn: Option<usize>,
    pub preview_open: bool,
    pub results: Vec<Row>,
    pub selected: Option<usize>,
    /// Whether the record of the preview was copied.
    pub excerpt_copied: bool,
    /// Where the feed is, as it said last; nothing while all of it
    /// is seen.
    pub place: Option<Place>,
    /// The turn that the feed goes to when Search is opened next: that
    /// of a search which ended while another tool was in view.
    follow: Option<usize>,
    pub indexing: Indexing,
    /// Where the model of `indexing` is from.
    pub origin: Origin,
    /// The devices of the engine, once the Index view asked for them.
    pub devices: Vec<work::Device>,
    /// Why the device of the settings was let go, if it was: the
    /// engine of this executable does not compute on it. It is said
    /// until a device is chosen.
    pub device_gone: Option<String>,
    pub progress: Option<Progress>,
    /// How the last run of the Index view failed, which that view says
    /// until another begins, whatever is done in another view since.
    run_failed: Option<Status>,
    /// What ends the run of the index that is under way.
    pub stop: Option<work::Stop>,
    /// The number of the last run of the index that was started.
    /// What a run says belongs to the target it was started for:
    /// see `close_run`.
    pub run: u64,
    pub summary: Option<Ran>,
    pub browsed: Browsed,
    /// Counted up when the browser is emptied for another target:
    /// what it reads belongs to the target it was started for.
    pub opened: u64,
    /// Whether a check or a page of this target is being read.
    browsing: bool,
    /// Whether the index of this target is being restored, compacted or
    /// compressed.
    tending: bool,
    pub record: Option<usize>,
    /// What the last restore or compaction of this target did.
    pub tended: Option<Tended>,
    /// Whether the Browser view asks if the index is to be compressed.
    pub ask_compress: bool,
    /// The page and the record that the browser had when it was
    /// emptied for an index that may be another, by how many records
    /// are before the page and by the name of the record: it reads
    /// that page again and has that record selected if it is there
    /// still, so a search that changed nothing of the page changes
    /// nothing of what is selected.
    back: Option<(usize, String)>,
    /// The record whose preview is read from the index or was, and
    /// what was read of it; nothing of the two for a record whose
    /// text is its preview.
    previewing: Option<Previewing>,
    shown: Option<Shown>,
    /// The picture of the preview as the renderer takes it, and
    /// whether it is zoomed and panned and not fitted to the pane.
    picture: Option<iced::widget::image::Handle>,
    pub zoomed: bool,
    /// The cell of the grid of the preview whose whole text is shown
    /// under it, by the number of its row and its column from 0.
    pub cell: Option<(u64, usize)>,
    /// The pictures of the results that are drawn small on their
    /// cards, by their path, those that were asked for, and the
    /// state of the index they were read from.
    thumbs: std::collections::HashMap<work::Filed, iced::widget::image::Handle>,
    thumbs_asked: std::collections::HashSet<work::Filed>,
    thumbs_of: u64,
    /// Whether the active source's index has a model that embeds
    /// pictures (has a projector).
    pub directory_images: bool,
    /// Whether the source in use is asked in words: a directory, or
    /// the file of an index that names its model.
    pub in_words: bool,
    /// What `aildb mcp` is given for the source in use, as its index was
    /// when the window read it last: the lines that the MCP view shows
    /// are those it copies, and to draw them reads no file.
    served: Vec<String>,
    /// The repository that the index of the source in use is of.
    pub repository_of: Option<Commit>,
    /// What a run of the Index view reads, where the index of the source
    /// in use is of a repository.
    pub repository: Option<Repository>,
    /// The index of a repository that is asked for in the popup, while
    /// it is open.
    pub naming: Option<Naming>,
    /// Small thumbnails decoded for query pictures attached to the
    /// composer or shown in turns, keyed by attachment id and pruned
    /// with `thumbs`.
    query_thumbs: HashMap<u64, iced::widget::image::Handle>,
    /// Monotonic id assigned to each attached query picture so two
    /// attachments at the same path keep distinct thumbnails and bytes.
    query_image_seq: u64,
    /// The attachment id whose bytes and thumbnail are currently being
    /// read off the UI thread.
    loading_query_image: Option<u64>,
    /// The error reported by `QueryImageLoaded` for the currently
    /// attached picture, if loading failed before submission.
    query_image_error: Option<(u64, String)>,
    /// A search waiting for `loading_query_image` to deliver its bytes
    /// so the thumbnail and the search worker always share one read.
    pending_search: Option<PendingSearch>,
    /// Counted up whenever the index in view may be another: a target
    /// opened, a search done, which refreshes the index of a
    /// directory, a run of the Index view ended, a file checked. What
    /// was read of the index before is of that number, and is neither
    /// shown nor kept after it.
    index_seen: u64,
    /// Whether a preview is being read, and whether small pictures
    /// are being made: one of each at a time, so that records
    /// selected one after another quickly do not have as many
    /// pictures made their points at once. And how many previews
    /// were begun, for a test.
    reading: bool,
    /// What tells the preview that is being read to end: set when
    /// the record in view is another or none, so that the frame of a
    /// late scene of a long video does not keep the next preview
    /// waiting for the whole of it.
    let_go: std::sync::Arc<std::sync::atomic::AtomicBool>,
    making: bool,
    pub previews_begun: u64,
    pub building: Building,
    pub copied: Option<usize>,
    pub status: Status,
    /// The tool the status is of: what ended is said in its view
    /// alone, and what is under way in every view.
    pub status_of: Tab,
}

/// The points of a picture as the renderer takes them.
fn handle(pixels: &work::Pixels) -> iced::widget::image::Handle {
    iced::widget::image::Handle::from_rgba(pixels.width, pixels.height, pixels.rgba.to_vec())
}

/// The pictures among the results of these turns, each by its path
/// and the version of its file.
fn pictures(turns: &[Turn]) -> impl Iterator<Item = work::Filed> + '_ {
    turns
        .iter()
        .filter_map(|t| match &t.outcome {
            TurnOutcome::Results(found) => Some(found),
            _ => None,
        })
        .flat_map(|f| f.rows.iter().chain(f.below.iter()))
        .filter(|r| r.kind() == Kind::Picture)
        .filter_map(Row::filed)
}

/// Whether two sources have one index: the same file, also where one
/// is the directory and the other the file of its index, or the two
/// are two names of one file, written in two ways, a symbolic link or
/// a hard link, which the system is asked. Where it cannot say, the
/// two are taken for two.
fn same_index(one: &Path, other: &Path) -> bool {
    let (one, other) = (work::file_of(one), work::file_of(other));
    one == other || same_file::is_same_file(&one, &other).unwrap_or(false)
}

/// Whether a search of this source wrote its index: one of a
/// directory refreshes it, unless it was told not to or another
/// writer had it. One that failed may have, and is taken to.
fn refreshed(source: &Option<PathBuf>, found: &std::result::Result<Found, String>) -> bool {
    source.as_deref().is_some_and(Path::is_dir)
        && !matches!(
            found,
            Ok(f) if matches!(f.refresh, work::Refresh::LeftOut | work::Refresh::Busy)
        )
}

/// `work` done on a thread of its own; its result is the message. The
/// thread is started when the task is run, so a task that is let go
/// did nothing.
fn job<T: Send + 'static>(
    work: impl FnOnce() -> std::result::Result<T, String> + Send + 'static,
    done: impl FnOnce(std::result::Result<T, String>) -> Message + Send + 'static,
) -> Task<Message> {
    Task::perform(
        async move {
            let (tx, rx) = iced::futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(work());
            });
            rx.await
                .unwrap_or_else(|_| Err("the work ended without a result".to_string()))
        },
        done,
    )
}

impl App {
    /// The window with the settings of the file `settings_path`, to
    /// which they are written when they change; without a path nothing
    /// is kept. Always opens on the main text interaction view.
    pub fn new(settings_path: Option<PathBuf>) -> App {
        let mut settings = settings_path
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        // Always launch directly into the text interaction screen.
        settings.tab = Tab::Search;
        let (indexing, origin) = Indexing::of(
            settings.selected.as_deref().unwrap_or(Path::new("")),
            settings.model.as_ref(),
            settings.last.as_ref(),
        );
        let mut app = App {
            settings,
            settings_path,
            engines: Engines::default(),
            sidebar_open: true,
            options_open: false,
            path_input_open: false,
            entry: String::new(),
            asked: Asked::default(),
            turns: Vec::new(),
            kept: HashMap::new(),
            session: 0,
            searches: HashMap::new(),
            searching: false,
            active_turn: None,
            preview_open: false,
            results: Vec::new(),
            selected: None,
            excerpt_copied: false,
            place: None,
            follow: None,
            indexing,
            origin,
            devices: Vec::new(),
            device_gone: None,
            progress: None,
            run_failed: None,
            stop: None,
            run: 0,
            summary: None,
            browsed: Browsed::default(),
            opened: 0,
            browsing: false,
            tending: false,
            record: None,
            tended: None,
            ask_compress: false,
            back: None,
            previewing: None,
            shown: None,
            picture: None,
            zoomed: false,
            cell: None,
            thumbs: Default::default(),
            thumbs_asked: Default::default(),
            thumbs_of: 0,
            directory_images: false,
            in_words: false,
            served: Vec::new(),
            repository_of: None,
            repository: None,
            naming: None,
            query_thumbs: HashMap::new(),
            query_image_seq: 0,
            loading_query_image: None,
            query_image_error: None,
            pending_search: None,
            index_seen: 0,
            reading: false,
            let_go: Default::default(),
            making: false,
            previews_begun: 0,
            building: Building::default(),
            copied: None,
            status: Status::Idle,
            status_of: Tab::Search,
        };
        app.read_taken();
        app
    }

    /// How the source in use is asked, read from its index.
    fn read_taken(&mut self) {
        let target = self.target().map(Path::to_path_buf);
        let Taken {
            words,
            pictures,
            repository,
            served,
        } = target.as_deref().map(work::taken).unwrap_or_default();
        let directory = target.as_deref().is_some_and(Path::is_dir);
        self.serve(served);
        self.directory_images = pictures;
        self.in_words = directory || words;
        // also where it lies in a directory as its own, which is open:
        // no run on a directory writes the index of a repository
        self.repository = match (&repository, &target) {
            (Some(of), Some(target)) => Some(Repository {
                from: of.url.clone(),
                out: work::file_of(target),
            }),
            _ => None,
        };
        self.repository_of = repository;
    }

    /// The lines of the MCP view made of `served`. One that was copied is
    /// not said to be, once it is another.
    fn serve(&mut self, served: Vec<String>) {
        if self.served != served {
            self.served = served;
            self.copied = None;
        }
    }

    /// Whether the file of the record in the preview can be opened: it
    /// is in the directory that was searched. The index of a repository
    /// is of a copy that is gone, wherever it lies, and a file of the
    /// same path beside it is another. That is asked of the search the
    /// record is of: the directory may have another index since.
    pub fn opens(&self) -> bool {
        self.selected_row().is_some_and(|row| row.path().is_some())
            && self.selected_found().is_some_and(|f| !f.of_repository)
            && self.target().is_some_and(Path::is_dir)
    }

    /// The status as the view in use shows it: what is under way, and
    /// what ended in this view.
    pub fn shown_status(&self) -> &Status {
        const IDLE: &Status = &Status::Idle;
        match &self.status {
            Status::Working(_) => &self.status,
            s if self.status_of == self.settings.tab && *s != Status::Idle => s,
            _ if self.settings.tab == Tab::Index => self.run_failed.as_ref().unwrap_or(IDLE),
            _ => IDLE,
        }
    }

    /// The device the engine computes on, as the list of the Index
    /// view has it.
    pub fn device(&self) -> Option<&work::Device> {
        self.devices.iter().find(|d| d.name == self.settings.device)
    }

    /// Whether the directory in use has no index.
    pub fn unindexed(&self) -> bool {
        self.target()
            .is_some_and(|t| t.is_dir() && !work::indexed(t))
    }

    /// The sources whose questions are kept while another is in use.
    pub fn kept_sources(&self) -> usize {
        self.kept.len()
    }

    fn load_devices(&mut self) {
        if self.devices.is_empty() {
            self.devices = work::devices();
        }
        self.fit_device();
    }

    /// The device of the settings let go where the engine of this
    /// executable does not compute on it, as after an installation
    /// of another variant, which keeps the settings: the engine then
    /// chooses, as it does where none was chosen, and `device_gone`
    /// says why. It is asked before the engine is given the device,
    /// by a search and by a run of the index, and when the Index view
    /// shows it; a device that the engine takes stays.
    fn fit_device(&mut self) {
        let Some(why) = self.settings.device.as_deref().and_then(work::unavailable) else {
            return;
        };
        self.settings.device = None;
        self.engines.forget();
        self.device_gone = Some(why);
        self.save();
    }

    /// The feed at the turn that was asked last.
    fn show_last_turn(&mut self) -> Task<Message> {
        let last = self.turns.len().checked_sub(1);
        if self.settings.tab != Tab::Search {
            self.follow = last;
            return Task::none();
        }
        self.follow = None;
        last.map_or_else(Task::none, feed::go)
    }

    /// The feed where it was, or at the turn that ended since, and the
    /// keys given to the composer.
    fn back_to_search(&mut self) -> Task<Message> {
        let focus = operation::focus(COMPOSER);
        if self.follow.is_some() {
            return Task::batch([self.show_last_turn(), focus]);
        }
        match self.place {
            Some(p) => Task::batch([
                operation::scroll_to(
                    FEED,
                    AbsoluteOffset {
                        x: 0.0,
                        y: p.offset,
                    },
                ),
                focus,
            ]),
            None => focus,
        }
    }

    /// The target in use.
    pub fn target(&self) -> Option<&Path> {
        self.settings.selected.as_deref()
    }

    pub fn busy(&self) -> bool {
        matches!(self.status, Status::Working(_))
    }

    /// The engine that searches of this window keep loaded, for a test
    /// that does the work of a message itself.
    pub fn engines(&self) -> &Engines {
        &self.engines
    }

    /// The record currently open in the search preview panel.
    pub fn selected_row(&self) -> Option<&Row> {
        let row = self.selected?;
        self.results.get(row)
    }

    /// What was found in the turn whose record is in the preview.
    pub fn selected_found(&self) -> Option<&Found> {
        match &self.turns.get(self.active_turn?)?.outcome {
            TurnOutcome::Results(found) => Some(found),
            _ => None,
        }
    }

    /// Whether any search option differs from its default.
    pub fn has_custom_options(&self) -> bool {
        !self.asked.set().is_empty()
    }

    fn save(&mut self) {
        if let Some(path) = &self.settings_path
            && let Err(e) = self.settings.save(path)
        {
            self.status = Status::Failed(format!("cannot write {}: {e}", path.display()));
        }
    }

    fn clear_search_session(&mut self) {
        // a search that is still running was of the target and the
        // turns that go now: what it finds is of another session and
        // is not shown, and the window does not wait for it
        self.session += 1;
        if let Some(pending) = self.pending_search.take() {
            // no worker was started for a deferred search, so Found
            // will never arrive to remove its session entry
            self.searches.remove(&pending.session);
        }
        if self.searching {
            self.searching = false;
            self.status = Status::Idle;
        }
        self.turns.clear();
        self.active_turn = None;
        self.preview_open = false;
        self.results.clear();
        self.selected = None;
        self.excerpt_copied = false;
        self.place = None;
        self.follow = None;
        self.prune_thumbs();
    }

    /// The small pictures that no result has any more let go, and
    /// those that are asked for with them: a picture is kept for the
    /// turns in view and for those that are put away for a source,
    /// and for no longer, or the window would hold every picture it
    /// ever drew.
    fn prune_thumbs(&mut self) {
        let used: std::collections::HashSet<work::Filed> = self
            .kept
            .values()
            .flat_map(|s| pictures(&s.turns))
            .chain(pictures(&self.turns))
            .collect();
        self.thumbs.retain(|filed, _| used.contains(filed));
        self.thumbs_asked.retain(|filed| used.contains(filed));

        let keep: std::collections::HashSet<u64> = self
            .asked
            .image
            .iter()
            .map(|p| p.id)
            .chain(
                self.turns
                    .iter()
                    .filter_map(|t| t.image.as_ref().map(|p| p.id)),
            )
            .chain(self.kept.values().flat_map(|s| {
                s.turns
                    .iter()
                    .filter_map(|t| t.image.as_ref().map(|p| p.id))
            }))
            .collect();
        self.query_thumbs.retain(|id, _| keep.contains(id));
    }

    /// What the browser read of the index let go, since the index is
    /// another: it reads again now if it is in view and nothing else
    /// is under way, and when it is opened next otherwise. What it is
    /// still reading was begun before the index changed, and is not
    /// shown.
    fn browser_again(&mut self) -> Option<Task<Message>> {
        if self.browsing {
            self.opened += 1;
            self.browsing = false;
            self.status = Status::Idle;
        }
        let selected = self.record.and_then(|i| self.browsed.records.get(i));
        if let Some(row) = selected {
            self.back = Some((self.browsed.first, row.name.clone()));
        }
        self.browsed = Browsed::default();
        self.record = None;
        self.browser_wanted()
    }

    /// The browser read, if it is in view with nothing read and
    /// nothing is under way.
    fn browser_wanted(&mut self) -> Option<Task<Message>> {
        (self.settings.tab == Tab::Browser && self.browsed.report.is_empty() && !self.busy())
            .then(|| self.browse())
    }

    /// The turns of the source in use put away, for when it is opened
    /// again. A search that is still under way is not among them:
    /// what it finds is not shown.
    fn keep_session(&mut self) {
        let Some(target) = self.target().map(Path::to_path_buf) else {
            return;
        };
        let mut turns = std::mem::take(&mut self.turns);
        turns.retain(|t| t.outcome != TurnOutcome::Searching);
        if turns.is_empty() {
            self.kept.remove(&target);
            return;
        }
        let active_turn = self.active_turn.filter(|i| *i < turns.len());
        self.kept.insert(
            target,
            Session {
                turns,
                active_turn,
                selected: active_turn.and(self.selected),
                preview_open: active_turn.is_some() && self.preview_open,
                place: self.place,
            },
        );
    }

    /// The turns that were put away for the source in use, back.
    fn restore_session(&mut self) {
        let selected = self.settings.selected.as_deref();
        let Some(kept) = selected.and_then(|t| self.kept.remove(t)) else {
            return;
        };
        self.turns = kept.turns;
        self.active_turn = kept.active_turn;
        self.selected = kept.selected;
        self.preview_open = kept.preview_open;
        self.place = kept.place;
        self.results = self
            .active_turn
            .and_then(|i| self.turns.get(i))
            .map(Turn::rows)
            .unwrap_or_default();
    }

    /// The browser emptied for another target. What is still being
    /// read or done to its file was of the one before: it is not shown,
    /// and the window does not wait for it.
    fn close_browser(&mut self) {
        self.opened += 1;
        self.index_seen += 1;
        if self.browsing || self.tending {
            self.browsing = false;
            self.tending = false;
            self.status = Status::Idle;
        }
        self.browsed = Browsed::default();
        self.record = None;
        self.back = None;
        self.tended = None;
        self.ask_compress = false;
    }

    /// What the last run of the Index view said, let go when a
    /// search wrote the index since, or failed and may have: the
    /// index is not as that run left it, and the files it said it
    /// could not read may be read by now.
    fn report_let_go(&mut self, found: &std::result::Result<Found, String>) {
        if found.as_ref().map_or(true, |f| f.wrote) {
            self.summary = None;
        }
    }

    /// The run of the index let go for another target. One that is
    /// under way was of the target before: it is told to stop, since
    /// nothing in the window shows it or stops it from now on, and
    /// what it still says is not shown.
    fn close_run(&mut self) {
        self.run += 1;
        self.run_failed = None;
        if let Some(stop) = self.stop.take() {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            self.status = Status::Idle;
        }
        self.summary = None;
        self.progress = None;
    }

    /// What is written into the popup, unless its run is under way.
    fn name(&mut self, write: impl FnOnce(&mut Naming)) {
        if !self.busy()
            && let Some(n) = &mut self.naming
        {
            write(n);
            n.fit(&self.settings);
        }
    }

    /// A run of the index of the directory `dir`, or of the repository
    /// `of`.
    fn start(&mut self, dir: PathBuf, of: Option<Repository>, asked: Indexing) -> Task<Message> {
        if self.busy() {
            return Task::none();
        }
        self.fit_device();
        // the address may have a password in it
        self.status = Status::Working(match &of {
            Some(_) => "indexing the repository".to_string(),
            None => format!("indexing {}", dir.display()),
        });
        self.progress = None;
        self.run_failed = None;
        // what is said of the source in use stays until the popup's run
        // has written something
        if self.naming.is_none() {
            self.summary = None;
        }
        let device = self.settings.device.clone();
        let stop = work::Stop::default();
        self.stop = Some(stop.clone());
        self.run += 1;
        let run = self.run;
        // the messages of the run as they come: how far it is,
        // and at last what it did
        let run = async move {
            let (tx, rx) = iced::futures::channel::mpsc::unbounded();
            std::thread::spawn(move || {
                let during = tx.clone();
                let mut far = |p| {
                    let _ = during.unbounded_send(Message::Progress(run, p));
                };
                let device = device.as_deref();
                let done = match &of {
                    Some(of) => work::index_repository(of, &asked, device, &stop, &mut far),
                    None => work::index(&dir, &asked, device, &stop, &mut far),
                };
                let _ = tx.unbounded_send(Message::Indexed(run, done));
            });
            rx
        };
        Task::stream(iced::futures::stream::once(run).flatten())
    }

    /// The inputs of the Index view for the target in use.
    fn read_indexing(&mut self) {
        let dir = self.target().map(Path::to_path_buf).unwrap_or_default();
        self.read_taken();
        (self.indexing, self.origin) = Indexing::of(
            &dir,
            self.settings.model.as_ref(),
            self.settings.last.as_ref(),
        );
    }

    /// `path` as the target in use. The questions asked of the one
    /// before are kept for when it is opened again, and those of this
    /// one are back. A directory that has no index is opened in the
    /// Index view, since nothing of it can be searched yet.
    fn open(&mut self, path: &Path) -> Task<Message> {
        self.keep_session();
        self.settings.open(path);
        // whether it names the file that a search under way writes
        // is asked now: the search may put another file in the place
        // of its index before it ends
        for (source, shared) in self.searches.values_mut() {
            if source != path && same_index(source, path) {
                shared.push(path.to_path_buf());
            }
        }
        self.read_indexing();
        self.asked.image = None;
        self.loading_query_image = None;
        self.query_image_error = None;
        self.query_image_seq += 1;
        self.clear_search_session();
        self.restore_session();
        self.close_run();
        self.close_browser();
        self.copied = None;
        self.path_input_open = false;
        self.status = Status::Idle;
        if self.unindexed() {
            self.settings.tab = Tab::Index;
            self.load_devices();
        } else if self.settings.tab == Tab::Index && !path.is_dir() && self.repository.is_none() {
            self.settings.tab = Tab::Search;
        }
        self.save();
        match self.settings.tab {
            Tab::Search => self.back_to_search(),
            _ => Task::none(),
        }
    }

    fn browse(&mut self) -> Task<Message> {
        let Some(target) = self.target() else {
            return Task::none();
        };
        let file = work::file_of(target);
        self.status = Status::Working(format!("checking {}", file.display()));
        let opened = self.opened;
        self.browsing = true;
        // the page it had before it was emptied, or the first
        let first = self.back.as_ref().map_or(0, |(first, _)| *first);
        job(
            move || work::page(&file, first, true),
            move |done| Message::Browsed(opened, done),
        )
    }

    /// What a message does to the window. A status that the message
    /// set is of the tool the message is of, whichever view is open
    /// when it comes.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        let of = match &message {
            Message::Search | Message::Found(..) | Message::FileDropped(_) => Some(Tab::Search),
            Message::RunIndex
            | Message::RunRepository
            | Message::StopIndex
            | Message::Indexed(..) => Some(Tab::Index),
            Message::Browse
            | Message::BrowsePage(_)
            | Message::Browsed(..)
            | Message::PickedRestore(_)
            | Message::Compact(_)
            | Message::Tended(..) => Some(Tab::Browser),
            Message::RunBuild | Message::Built(_) => Some(Tab::Build),
            _ => None,
        };
        let before = self.status.clone();
        let task = self.step(message);
        if self.status != before {
            self.status_of = of.unwrap_or(self.settings.tab);
        }
        // whatever the message did, the record in view may be another
        // and the results may have other pictures
        let tasks: Vec<Task<Message>> = [Some(task), self.preview(), self.small()]
            .into_iter()
            .flatten()
            .collect();
        Task::batch(tasks)
    }

    /// The number of the state of the index in view, which what is
    /// read of it is of.
    pub fn index_seen(&self) -> u64 {
        self.index_seen
    }

    /// The picture of the preview, as the renderer takes it.
    pub fn picture(&self) -> Option<&iced::widget::image::Handle> {
        self.picture.as_ref()
    }

    /// The picture of a result made small, by its path.
    pub fn thumb(&self, row: &Row) -> Option<&iced::widget::image::Handle> {
        self.thumbs.get(&row.filed()?)
    }

    /// The decoded thumbnail of a query picture attachment, if loaded.
    pub fn query_thumb(&self, id: u64) -> Option<&iced::widget::image::Handle> {
        self.query_thumbs.get(&id)
    }

    /// The latest query picture attachment id, for tests.
    pub fn query_image_seq(&self) -> u64 {
        self.query_image_seq
    }

    /// How many query thumbnails the window holds, for tests.
    pub fn query_thumbs_held(&self) -> usize {
        self.query_thumbs.len()
    }

    /// Whether a submitted picture search is waiting for its attached
    /// picture's single read to finish, for tests.
    pub fn search_pending(&self) -> bool {
        self.pending_search.is_some()
    }

    /// How many in-flight search sessions are tracked, for tests.
    pub fn searches_tracked(&self) -> usize {
        self.searches.len()
    }

    /// Attach a picture file to the Search composer, read its bytes
    /// and decode its thumbnail off the UI thread under a fresh id.
    fn attach_search_image(&mut self, path: PathBuf) -> Task<Message> {
        self.asked.query.clear();
        self.query_image_seq += 1;
        let id = self.query_image_seq;
        self.asked.image = Some(work::QueryPicture::new(id, path.clone()));
        self.loading_query_image = Some(id);
        self.query_image_error = None;
        self.prune_thumbs();
        job(
            move || Ok(work::load_query_picture(&path)),
            move |made| {
                let outcome = match made {
                    Ok(res) => res,
                    Err(e) => Err(e),
                };
                Message::QueryImageLoaded(id, outcome)
            },
        )
    }

    /// Start the search worker for `asked` against `target` in
    /// `session`, using the already-loaded query picture bytes when
    /// searching by picture.
    fn run_search_job(&self, session: u64, target: PathBuf, asked: Asked) -> Task<Message> {
        let engines = self.engines.clone();
        let device = self.settings.device.clone();
        job(
            move || work::search_target(&engines, &target, &asked, device.as_deref()),
            move |found| Message::Found(session, found),
        )
    }

    /// Fail an in-progress search turn cleanly (for example when its
    /// attached picture could not be read).
    fn fail_pending_search(&mut self, session: u64, error: String) {
        self.searches.remove(&session);
        self.searching = false;
        if let Some(last) = self.turns.last_mut()
            && matches!(last.outcome, TurnOutcome::Searching)
        {
            last.outcome = TurnOutcome::Error(error.clone());
        }
        self.status = Status::Failed(error);
        self.results.clear();
        self.selected = None;
        self.preview_open = false;
    }

    /// Window subscriptions: files dropped onto the window, and the key
    /// that puts a popup away.
    pub fn subscription(&self) -> iced::Subscription<Message> {
        iced::event::listen_with(|event, _status, _window| match event {
            iced::Event::Window(iced::window::Event::FileDropped(path)) => {
                Some(Message::FileDropped(path))
            }
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                ..
            }) => Some(Message::CloseRepository),
            _ => None,
        })
    }

    /// How many small pictures the window holds, for a test.
    pub fn thumbs_held(&self) -> usize {
        self.thumbs.len()
    }

    /// The paths of the pictures that are being made small, for a
    /// test that does the work of the task itself.
    pub fn thumbs_asked(&self) -> Vec<work::Filed> {
        let mut asked: Vec<work::Filed> = self.thumbs_asked.iter().cloned().collect();
        asked.sort();
        asked
    }

    /// The pictures of the results in view that no card has yet,
    /// made small on a thread of their own.
    fn small(&mut self) -> Option<Task<Message>> {
        if self.thumbs_of != self.index_seen {
            // a picture of a version that is known stays that of its
            // version, whatever the index has now; one of no version
            // may be another
            self.thumbs.retain(|(_, version), _| !version.is_empty());
            self.thumbs_asked.clear();
            self.thumbs_of = self.index_seen;
        }
        let mut wanted: Vec<work::Filed> = pictures(&self.turns)
            .filter(|p| !self.thumbs.contains_key(p) && !self.thumbs_asked.contains(p))
            .collect();
        wanted.sort();
        wanted.dedup();
        if wanted.is_empty() || self.making {
            return None;
        }
        let file = work::file_of(self.target()?);
        self.thumbs_asked.extend(wanted.iter().cloned());
        self.making = true;
        let seen = self.index_seen;
        Some(job(
            move || Ok(work::thumbs(&file, &wanted)),
            move |made| Message::Thumbs(seen, made.unwrap_or_default()),
        ))
    }

    /// The record whose preview is in view: that of the search, or
    /// that of the browser.
    pub fn previewed_row(&self) -> Option<&Row> {
        match self.settings.tab {
            Tab::Search if self.preview_open => self.selected_row(),
            Tab::Browser => self.record.and_then(|i| self.browsed.records.get(i)),
            _ => None,
        }
    }

    /// The record whose preview is read from the index, for a test
    /// that does the work of the task itself.
    /// What tells the preview that was begun last to end, for a
    /// test, which reads that preview itself as the thread would.
    pub fn let_go(&self) -> std::sync::Arc<std::sync::atomic::AtomicBool> {
        self.let_go.clone()
    }

    pub fn previewing(&self) -> Option<&Previewing> {
        self.previewing.as_ref()
    }

    /// What was read for the preview of the record in view; nothing
    /// while it is read and for a record whose text is its preview.
    pub fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// The preview of the record in view read from the index, on a
    /// thread of its own, if it is another record than the one that
    /// was read: a picture, the cells of a sheet or the rows of a
    /// table, of which the record has the place alone.
    fn preview(&mut self) -> Option<Task<Message>> {
        let wanted = self
            .previewed_row()
            .filter(|r| {
                matches!(
                    r.kind(),
                    Kind::Picture | Kind::Cells | Kind::Table | Kind::Scene
                )
            })
            .map(|r| {
                (
                    self.index_seen,
                    self.settings.tab,
                    r.name.clone(),
                    r.version.clone(),
                )
            });
        if wanted != self.previewing {
            // what is being read is of a record that is not in view
            self.let_go
                .store(true, std::sync::atomic::Ordering::Relaxed);
            self.previewing = wanted;
            self.shown = None;
            self.picture = None;
            self.zoomed = false;
            self.cell = None;
        }
        // one is read at a time: the record in view when that one
        // ends is read then, and those between the two never are
        if self.reading || self.shown.is_some() {
            return None;
        }
        let key = self.previewing.clone()?;
        let file = work::file_of(self.target()?);
        let row = self.previewed_row()?.clone();
        self.reading = true;
        self.previews_begun += 1;
        // a flag of its own, which the one before it does not set
        self.let_go = Default::default();
        let stop = self.let_go.clone();
        Some(job(
            move || {
                let reading = work::Reading {
                    stop: &stop,
                    summed: &|| {},
                };
                Ok(work::shown_until(&file, &row, &reading))
            },
            move |read| match read {
                Ok(Some(shown)) => Message::Previewed(key, shown),
                Ok(None) => Message::PreviewStopped,
                Err(why) => Message::Previewed(key, Shown::Missing(why)),
            },
        ))
    }

    fn step(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tab(tab) => {
                self.settings.tab = tab;
                self.save();
                match tab {
                    Tab::Browser if self.browsed.report.is_empty() && !self.busy() => {
                        return self.browse();
                    }
                    Tab::Index => self.load_devices(),
                    // another program may have written the index since
                    Tab::Mcp => {
                        let served = self.target().map(work::served);
                        self.serve(served.unwrap_or_default());
                    }
                    Tab::Search => return self.back_to_search(),
                    _ => {}
                }
            }
            Message::Light(light) => {
                self.settings.light = light;
                self.save();
            }
            Message::ToggleSidebar => {
                self.sidebar_open = !self.sidebar_open;
            }
            Message::ToggleOptions => {
                self.options_open = !self.options_open;
            }
            Message::ClearOptions => {
                self.asked.clear();
                return operation::focus(COMPOSER);
            }
            Message::TogglePathEntry => {
                self.path_input_open = !self.path_input_open;
            }
            Message::NewSession => {
                self.settings.tab = Tab::Search;
                self.asked.query.clear();
                self.asked.image = None;
                self.loading_query_image = None;
                self.query_image_error = None;
                self.query_image_seq += 1;
                self.clear_search_session();
                if !self.busy() {
                    self.status = Status::Idle;
                }
                self.save();
                return operation::focus(COMPOSER);
            }
            Message::Entry(text) => self.entry = text,
            Message::AddEntry => {
                let path = PathBuf::from(self.entry.trim());
                if path.as_os_str().is_empty() {
                    return Task::none();
                }
                if !path.exists() {
                    self.status = Status::Failed(format!("{} is not there", path.display()));
                    return Task::none();
                }
                self.entry.clear();
                return self.open(&path);
            }
            Message::PickDirectory => {
                return Task::perform(rfd::AsyncFileDialog::new().pick_folder(), |h| {
                    Message::Picked(h.map(|h| h.path().to_path_buf()))
                });
            }
            Message::PickFile => {
                return Task::perform(rfd::AsyncFileDialog::new().pick_file(), |h| {
                    Message::Picked(h.map(|h| h.path().to_path_buf()))
                });
            }
            Message::Picked(path) => {
                if let Some(path) = path {
                    return self.open(&path);
                }
            }
            Message::Open(path) => {
                if self.target() != Some(path.as_path()) {
                    return self.open(&path);
                }
            }
            Message::Pin(path) => {
                self.settings.pin(&path);
                self.save();
            }
            Message::Remove(path) => {
                let was_active = self.target() == Some(path.as_path());
                self.settings.remove(&path);
                self.kept.remove(&path);
                self.prune_thumbs();
                if was_active {
                    self.clear_search_session();
                    self.close_run();
                    self.close_browser();
                    self.read_indexing();
                    if !self.busy() {
                        self.status = Status::Idle;
                    }
                }
                self.save();
            }
            Message::Query(text) => {
                if !text.is_empty() && self.asked.image.is_some() {
                    self.asked.image = None;
                    self.loading_query_image = None;
                    self.query_image_error = None;
                    self.query_image_seq += 1;
                    self.prune_thumbs();
                }
                self.asked.query = text;
            }
            Message::PickSearchImage => {
                if !self.busy() && self.directory_images {
                    return Task::perform(
                        rfd::AsyncFileDialog::new()
                            .add_filter("Pictures", &["png", "jpg", "jpeg"])
                            .add_filter("Every file", &["*"])
                            .pick_file(),
                        |h| Message::PickedSearchImage(h.map(|h| h.path().to_path_buf())),
                    );
                }
            }
            Message::PickedSearchImage(path) => {
                if let Some(path) = path {
                    return self.attach_search_image(path);
                }
            }
            Message::ClearSearchImage => {
                self.asked.image = None;
                self.loading_query_image = None;
                self.query_image_error = None;
                self.query_image_seq += 1;
                self.prune_thumbs();
            }
            Message::QueryImageLoaded(id, outcome) => {
                if self.loading_query_image == Some(id) {
                    self.loading_query_image = None;
                }
                let mut needed = self.asked.image.as_ref().is_some_and(|p| p.id == id)
                    || self
                        .pending_search
                        .as_ref()
                        .is_some_and(|p| p.image_id == id);
                if !needed {
                    needed = self
                        .turns
                        .iter()
                        .any(|t| t.image.as_ref().is_some_and(|p| p.id == id))
                        || self.kept.values().any(|s| {
                            s.turns
                                .iter()
                                .any(|t| t.image.as_ref().is_some_and(|p| p.id == id))
                        });
                }
                match outcome {
                    Ok((bytes, pixels)) => {
                        if needed {
                            self.query_thumbs.insert(id, handle(&pixels));
                            if let Some(pic) = self.asked.image.as_mut().filter(|p| p.id == id) {
                                pic.bytes = Some(std::sync::Arc::clone(&bytes));
                            }
                            for turn in &mut self.turns {
                                if let Some(pic) = turn.image.as_mut().filter(|p| p.id == id) {
                                    pic.bytes = Some(std::sync::Arc::clone(&bytes));
                                }
                            }
                            for session in self.kept.values_mut() {
                                for turn in &mut session.turns {
                                    if let Some(pic) = turn.image.as_mut().filter(|p| p.id == id) {
                                        pic.bytes = Some(std::sync::Arc::clone(&bytes));
                                    }
                                }
                            }
                        }
                        if self
                            .pending_search
                            .as_ref()
                            .is_some_and(|p| p.image_id == id)
                            && let Some(mut pending) = self.pending_search.take()
                            && pending.session == self.session
                        {
                            if let Some(pic) = pending.asked.image.as_mut() {
                                pic.bytes = Some(bytes);
                            }
                            return self.run_search_job(
                                pending.session,
                                pending.target,
                                pending.asked,
                            );
                        }
                    }
                    Err(err) => {
                        if self.asked.image.as_ref().is_some_and(|p| p.id == id) {
                            self.query_image_error = Some((id, err.clone()));
                        }
                        if self
                            .pending_search
                            .as_ref()
                            .is_some_and(|p| p.image_id == id)
                            && let Some(pending) = self.pending_search.take()
                            && pending.session == self.session
                        {
                            self.fail_pending_search(pending.session, err);
                            return self.show_last_turn();
                        }
                    }
                }
            }
            Message::FileDropped(path) => {
                if self.settings.tab != Tab::Search || self.busy() || self.naming.is_some() {
                    return Task::none();
                }
                if !self.in_words {
                    self.status =
                        Status::Failed("open an indexed directory to search by picture".into());
                    return Task::none();
                }
                if !self.directory_images {
                    self.status = Status::Failed(
                        "this directory has no model of images: add a projector in Index".into(),
                    );
                    return Task::none();
                }
                let supported = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                    matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg")
                });
                if !supported {
                    self.status =
                        Status::Failed("only PNG and JPEG pictures can be searched here".into());
                    return Task::none();
                }
                return self.attach_search_image(path);
            }
            Message::Limit(text) => self.asked.limit = text,
            Message::Filters(text) => self.asked.filters = text,
            Message::Recall(text) => self.asked.recall = text,
            Message::Least(text) => self.asked.least = text,
            Message::Stale(stale) => self.asked.stale = stale,
            Message::Search => {
                let Some(target) = self.target().map(Path::to_path_buf) else {
                    // When no target is open yet, pasting an existing path directly
                    // into the composer opens it immediately.
                    let candidate = PathBuf::from(self.asked.query.trim());
                    if !candidate.as_os_str().is_empty() && candidate.exists() {
                        self.asked.query.clear();
                        return self.open(&candidate);
                    }
                    self.status = Status::Failed("no directory or file is open".into());
                    return Task::none();
                };
                if self.busy() {
                    return Task::none();
                }
                if self.asked.query.trim().is_empty()
                    && self.asked.image.is_none()
                    && let Some(prev) = self.turns.last()
                {
                    self.asked.query = prev.query.clone();
                    self.asked.image = prev.image.clone();
                }
                let asked = self.asked.clone();
                if target.is_dir() && !work::indexed(&target) {
                    // nothing of it can be searched, and the engine
                    // is not asked: the window says so itself
                    self.turns.push(Turn::of(&asked, TurnOutcome::NoIndex));
                    self.asked.query.clear();
                    self.asked.image = None;
                    self.loading_query_image = None;
                    self.query_image_error = None;
                    self.status = Status::Idle;
                    return self.show_last_turn();
                }
                // of a source that is asked in words: any other file
                // is searched with a vector, and no device is asked
                let fitted = self.in_words && self.settings.device.is_some();
                if fitted {
                    self.fit_device();
                }
                self.status = Status::Working("searching".into());
                let mut turn = Turn::of(&asked, TurnOutcome::Searching);
                if fitted && self.settings.device.is_none() {
                    turn.note = self.device_gone.clone();
                }
                self.turns.push(turn);
                // whoever asks is shown the question, wherever the
                // feed was, and then what was found for it
                let to_turn = self.show_last_turn();
                let session = self.session;
                self.searching = true;
                self.searches.insert(session, (target.clone(), Vec::new()));
                // When searching by picture whose single read has not
                // finished yet, defer dispatching the search worker
                // until QueryImageLoaded delivers the exact bytes (or
                // fails cleanly), so the thumbnail and worker never
                // read different versions of the same file.
                if let Some(pic) = &asked.image
                    && pic.bytes.is_none()
                {
                    if self.loading_query_image == Some(pic.id) {
                        self.pending_search = Some(PendingSearch {
                            session,
                            image_id: pic.id,
                            target,
                            asked,
                        });
                        return to_turn;
                    }
                    if let Some((err_id, err)) = &self.query_image_error
                        && *err_id == pic.id
                    {
                        self.fail_pending_search(session, err.clone());
                        return to_turn;
                    }
                    // Re-running an earlier image turn whose initial
                    // load had failed: reload under a fresh id so the
                    // pending search never waits on a finished load.
                    let path = pic.path.clone();
                    let load = self.attach_search_image(path);
                    let Some(new_pic) = self.asked.image.clone() else {
                        return to_turn;
                    };
                    let mut asked = asked;
                    asked.image = Some(new_pic.clone());
                    if let Some(last) = self.turns.last_mut() {
                        last.image = Some(new_pic.clone());
                    }
                    self.pending_search = Some(PendingSearch {
                        session,
                        image_id: new_pic.id,
                        target,
                        asked,
                    });
                    return Task::batch([to_turn, load]);
                }
                return Task::batch([to_turn, self.run_search_job(session, target, asked)]);
            }
            // of a target that was closed or a session that was
            // cleared since: what it found is not shown. If the index
            // of its source is that of the one in use, which a
            // directory and the file of its index both are sources
            // of, it was refreshed all the same, and what was read of
            // it is of before then
            Message::Found(session, found) if session != self.session => {
                let (source, shared) = self.searches.remove(&session).unzip();
                let same = match (source.as_deref(), self.target()) {
                    (Some(of), Some(open)) => {
                        same_index(of, open) || shared.is_some_and(|s| s.iter().any(|p| p == open))
                    }
                    _ => false,
                };
                if same && refreshed(&source, &found) {
                    self.report_let_go(&found);
                    self.index_seen += 1;
                    return self.browser_again().unwrap_or_else(Task::none);
                }
            }
            Message::Found(session, found) => {
                let source = self.searches.remove(&session).map(|(source, _)| source);
                let source = source.or_else(|| self.target().map(Path::to_path_buf));
                self.index_seen += 1;
                self.searching = false;
                let refreshed = refreshed(&source, &found);
                if refreshed {
                    self.report_let_go(&found);
                    self.directory_images = self.target().is_some_and(work::directory_images);
                }
                match found {
                    Ok(found) => {
                        self.status = Status::Done(match found.rows.len() {
                            0 => "no record".to_string(),
                            n => work::counted(n as u64, "record"),
                        });
                        let rows = found.rows.clone();
                        let turn_idx = if let Some(last) = self.turns.last_mut()
                            && matches!(last.outcome, TurnOutcome::Searching)
                        {
                            last.outcome = TurnOutcome::Results(found);
                            self.turns.len() - 1
                        } else {
                            self.turns
                                .push(Turn::of(&self.asked, TurnOutcome::Results(found)));
                            self.turns.len() - 1
                        };
                        self.active_turn = Some(turn_idx);
                        self.selected = (!rows.is_empty()).then_some(0);
                        self.preview_open = !rows.is_empty();
                        self.excerpt_copied = false;
                        self.results = rows;
                        self.asked.query.clear();
                        self.asked.image = None;
                        self.loading_query_image = None;
                        self.query_image_error = None;
                    }
                    Err(e) => {
                        if let Some(last) = self.turns.last_mut()
                            && matches!(last.outcome, TurnOutcome::Searching)
                        {
                            last.outcome = TurnOutcome::Error(e.clone());
                        }
                        self.status = Status::Failed(e);
                        self.results.clear();
                        self.selected = None;
                        self.preview_open = false;
                    }
                }
                // the browser reads the index again: now if it is in
                // view, and when it is opened next otherwise
                let mut tasks = Vec::new();
                tasks.extend(match refreshed {
                    true => self.browser_again(),
                    // or it was emptied while this search was under
                    // way, by one of a session before
                    false => self.browser_wanted(),
                });
                // the turn is higher now than it was while it was
                // searched, so its top can be at that of the feed
                tasks.push(self.show_last_turn());
                return Task::batch(tasks);
            }
            Message::ShowBelow(turn_idx) => {
                if let Some(turn) = self.turns.get_mut(turn_idx) {
                    turn.below_shown = true;
                    if self.active_turn == Some(turn_idx) {
                        self.results = turn.rows();
                    }
                }
            }
            Message::Scrolled(place) => self.place = Some(place),
            Message::Select(i) => {
                self.excerpt_copied = false;
                if i < self.results.len() {
                    self.selected = Some(i);
                    self.preview_open = true;
                } else {
                    self.selected = None;
                }
            }
            Message::SelectResult(turn_idx, row_idx) => {
                let rows = self.turns.get(turn_idx).map(Turn::rows).unwrap_or_default();
                if row_idx < rows.len() {
                    self.active_turn = Some(turn_idx);
                    self.results = rows;
                    self.selected = Some(row_idx);
                    self.preview_open = true;
                    self.excerpt_copied = false;
                }
            }
            Message::ClosePreview => {
                self.preview_open = false;
            }
            Message::CopyExcerpt => {
                if let Some(row) = self.selected_row() {
                    let text = row.excerpt();
                    self.excerpt_copied = true;
                    return iced::clipboard::write(text);
                }
            }
            Message::OpenFile => {
                if let (Some(dir), Some(row)) = (self.target(), self.selected_row())
                    && self.opens()
                    && let Err(e) = work::open_file(dir, row)
                {
                    self.status = Status::Failed(e);
                }
            }
            Message::Model(text) => self.indexing.model = text,
            Message::PickModel => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .add_filter("GGUF", &["gguf"])
                        .add_filter("Every file", &["*"])
                        .pick_file(),
                    |h| Message::PickedModel(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedModel(path) => {
                if let Some(path) = path {
                    self.indexing.model = path.display().to_string();
                }
            }
            Message::Projector(text) => self.indexing.projector = text,
            Message::PickProjector => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .add_filter("GGUF", &["gguf"])
                        .add_filter("Every file", &["*"])
                        .pick_file(),
                    |h| Message::PickedProjector(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedProjector(path) => {
                if let Some(path) = path {
                    self.indexing.projector = path.display().to_string();
                }
            }
            Message::SpeechModel(text) => self.indexing.speech_model = text,
            Message::PickSpeechModel => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .add_filter("Model of whisper.cpp", &["bin"])
                        .add_filter("Every file", &["*"])
                        .pick_file(),
                    |h| Message::PickedSpeechModel(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedSpeechModel(path) => {
                if let Some(path) = path {
                    self.indexing.speech_model = path.display().to_string();
                }
            }
            Message::DocumentPrefix(text) => self.indexing.document_prefix = text,
            Message::QueryPrefix(text) => self.indexing.query_prefix = text,
            Message::Lines(text) => self.indexing.lines = text,
            Message::Bytes(text) => self.indexing.bytes = text,
            Message::Store(on) => self.indexing.store = on,
            Message::Groups(on) => self.indexing.groups = on,
            Message::Integers(on) => self.indexing.integers = on,
            Message::Device(device) => {
                self.device_gone = None;
                if self.settings.device != device.name {
                    self.settings.device = device.name;
                    // the model that is loaded is on the device of
                    // before: it goes now if no search has it, and
                    // otherwise when the next search finds it on
                    // another device than its own
                    self.engines.forget();
                    self.save();
                }
            }
            Message::IndexAgain => {
                let shown = self.update(Message::Tab(Tab::Index));
                return Task::batch([shown, self.update(Message::RunIndex)]);
            }
            Message::OpenRepository => {
                if self.busy() || self.naming.is_some() {
                    return Task::none();
                }
                let mut naming = Naming::default();
                naming.fit(&self.settings);
                self.naming = Some(naming);
                // what failed before is not of it, and is said again in
                // the Index view if it is put away
                self.status = Status::Idle;
                self.load_devices();
                return iced::widget::operation::focus(REPOSITORY);
            }
            // while it runs it is stopped, and not put away
            Message::CloseRepository => {
                if self.naming.is_some() && !self.busy() {
                    self.naming = None;
                    self.status = Status::Idle;
                }
            }
            Message::RepositoryFrom(text) => self.name(|n| {
                n.of.from = text;
                n.offer_file();
            }),
            Message::RepositoryOut(text) => self.name(|n| {
                n.out_named = !text.trim().is_empty();
                n.of.out = text.into();
            }),
            Message::RepositoryModel(text) => self.name(|n| n.model = Some(text)),
            Message::RepositoryDocument(text) => self.name(|n| n.prefixes.0 = text),
            Message::RepositoryQuery(text) => self.name(|n| n.prefixes.1 = text),
            Message::PickRepositoryOut => {
                let name = self.naming.as_ref().map(|n| n.of.file_name());
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .add_filter("aildb index", &["aildb"])
                        .set_file_name(name.unwrap_or_default())
                        .save_file(),
                    |h| Message::PickedRepositoryOut(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedRepositoryOut(path) => {
                if let Some(path) = path {
                    self.name(|n| {
                        n.out_named = true;
                        n.of.out = path;
                    });
                }
            }
            Message::PickRepositoryModel => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .add_filter("GGUF", &["gguf"])
                        .add_filter("Every file", &["*"])
                        .pick_file(),
                    |h| Message::PickedRepositoryModel(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedRepositoryModel(path) => {
                if let Some(path) = path {
                    self.name(|n| n.model = Some(path.display().to_string()));
                }
            }
            Message::RunRepository => {
                self.name(Naming::settle);
                if let Some(n) = self.naming.clone() {
                    return self.start(PathBuf::new(), Some(n.of), n.asked);
                }
            }
            Message::RunIndex => {
                let of = self.repository.clone();
                let dir = self.target().filter(|t| t.is_dir()).map(Path::to_path_buf);
                let Some(dir) = dir.or_else(|| of.as_ref().map(|_| PathBuf::new())) else {
                    self.status =
                        Status::Failed("an index is of a directory or of a repository".into());
                    return Task::none();
                };
                return self.start(dir, of, self.indexing.clone());
            }
            Message::StopIndex => {
                if let Some(stop) = &self.stop {
                    stop.store(true, std::sync::atomic::Ordering::Relaxed);
                    self.status = Status::Working("stopping the run".into());
                }
            }
            // of a run that was let go for another target: its counts
            // are not those of the run that is shown
            Message::Progress(run, _) | Message::Indexed(run, _) if run != self.run => {}
            Message::Progress(_, p) => self.progress = Some(p),
            Message::Indexed(_, done) => {
                self.index_seen += 1;
                self.progress = None;
                self.stop = None;
                match done {
                    // the popup stays, with what is under it as it was
                    Ok(ran) if ran.nothing && self.naming.is_some() => {
                        self.status = Status::Done(STOPPED.into());
                    }
                    Ok(ran) => {
                        let said = match (ran.summary.stopped, &ran.repository) {
                            (true, _) => "the run was stopped: the index is what it published",
                            (false, Some(_)) => "the index is of the last commit",
                            (false, None) => "the index is as the directory is",
                        };
                        // the index of a repository is a source of its
                        // own: the one in use after the run that made
                        // it. One that was stopped before it published
                        // made none
                        let file = ran.repository.as_ref().map(|(_, file)| file.clone());
                        let mut shown = Task::none();
                        if let Some(file) = file {
                            if !file.is_file() {
                                self.status = Status::Done(said.into());
                                self.summary = Some(ran);
                                return Task::none();
                            }
                            // what the popup asked for is there, and its
                            // run is said in the Index view
                            if self.naming.take().is_some() {
                                self.settings.tab = Tab::Index;
                            }
                            // a directory that has the file as its
                            // index stays in use
                            let same = self.target().is_some_and(|t| same_index(t, &file));
                            if !same {
                                self.settings.tab = match self.settings.tab {
                                    // what is read elsewhere stays
                                    Tab::Search => Tab::Index,
                                    tab => tab,
                                };
                                shown = self.open(&file);
                            }
                        }
                        self.status = Status::Done(said.into());
                        self.summary = Some(ran);
                        // a directory that has no index yet is
                        // offered what this one was indexed with:
                        // what its index says, as it is published,
                        // and not the inputs, which may have been
                        // written in while the run went, or be of a
                        // run that was stopped before it published
                        self.read_indexing();
                        if self.origin == Origin::Index
                            && self.target().is_some_and(|t| work::file_of(t).is_file())
                        {
                            self.settings.last = Some(self.indexing.model());
                            self.save();
                        }
                        // Browser may have been opened while the run went,
                        // when it could not read the index
                        let again = self.browser_again().unwrap_or_else(Task::none);
                        return Task::batch([shown, again]);
                    }
                    Err(e) => {
                        // one of the index in use may have written a part
                        // of it before it failed
                        let of_target =
                            |n: &Naming| self.target().is_some_and(|t| same_index(t, &n.of.out));
                        if self.naming.as_ref().is_some_and(of_target) {
                            self.summary = None;
                        }
                        self.status = Status::Failed(e);
                        // Browser reads the index that is there, as after
                        // a run that ended well: it waited for the run,
                        // or this one wrote a part before it failed. The
                        // popup says itself why its run failed
                        let there = self.target().is_some_and(|t| work::file_of(t).is_file());
                        if self.naming.is_none() {
                            self.run_failed = Some(self.status.clone());
                            if there {
                                return self.browser_again().unwrap_or_else(Task::none);
                            }
                        }
                    }
                }
            }
            Message::PickRestore => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .set_title("A new or an empty directory for the files")
                        .pick_folder(),
                    |h| Message::PickedRestore(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedRestore(to) => {
                if let (Some(to), Some(target), false) = (to, self.target(), self.busy()) {
                    let file = work::file_of(target);
                    self.status = Status::Working("restoring the files".into());
                    self.tended = None;
                    self.tending = true;
                    let opened = self.opened;
                    return job(
                        move || work::restore(&file, &to),
                        move |done| Message::Tended(opened, false, done),
                    );
                }
            }
            Message::AskCompress(ask) => self.ask_compress = ask,
            Message::Compact(compress) => {
                self.ask_compress = false;
                if let (Some(target), false) = (self.target(), self.busy()) {
                    let file = work::file_of(target);
                    self.status = Status::Working("compacting the index".into());
                    self.tended = None;
                    self.tending = true;
                    let opened = self.opened;
                    return job(
                        move || work::compact(&file, compress),
                        move |done| Message::Tended(opened, true, done),
                    );
                }
            }
            // of a target that was closed since: what was done to its
            // file is not said of the one that is open
            Message::Tended(opened, ..) if opened != self.opened => {}
            Message::Tended(_, wrote, done) => {
                self.tending = false;
                match done {
                    Ok(tended) => {
                        self.status = Status::Done(
                            match wrote {
                                true => "the index was written again",
                                false => "the files were restored",
                            }
                            .into(),
                        );
                        self.tended = Some(tended);
                        if wrote {
                            // another file has the name of the index
                            self.index_seen += 1;
                            return self.browser_again().unwrap_or_else(Task::none);
                        }
                    }
                    Err(e) => self.status = Status::Failed(e),
                }
            }
            Message::Browse => {
                if !self.busy() {
                    return self.browse();
                }
            }
            Message::BrowsePage(next) => {
                let Some(target) = self.target().filter(|_| !self.busy()) else {
                    return Task::none();
                };
                let first = match next {
                    true => self.browsed.first + work::BROWSED,
                    false => self.browsed.first.saturating_sub(work::BROWSED),
                };
                let file = work::file_of(target);
                self.status = Status::Working(format!("reading {}", file.display()));
                let opened = self.opened;
                self.browsing = true;
                return job(
                    move || work::page(&file, first, false),
                    move |done| Message::Browsed(opened, done),
                );
            }
            // of a target that was closed since: its records are not
            // those of the one that is open
            Message::Browsed(opened, _) if opened != self.opened => {}
            Message::Browsed(_, done) => {
                self.index_seen += 1;
                self.browsing = false;
                let back = self.back.take();
                match done {
                    Ok(mut b) => {
                        // a page that was read without a check keeps the
                        // report of the check before it
                        self.status = Status::Done(
                            match b.report.is_empty() {
                                true => "the records were read",
                                false => "the file is valid",
                            }
                            .into(),
                        );
                        if b.report.is_empty() {
                            b.report = std::mem::take(&mut self.browsed.report);
                        }
                        self.record = back
                            .and_then(|(_, name)| b.records.iter().position(|r| r.name == name))
                            .or((!b.records.is_empty()).then_some(0));
                        self.browsed = b;
                    }
                    Err(e) => {
                        self.status = Status::Failed(e);
                        self.browsed = Browsed::default();
                        self.record = None;
                    }
                }
            }
            Message::SelectRecord(i) => {
                self.record = (i < self.browsed.records.len()).then_some(i);
            }
            // what was read for a record that is not in view any more
            // is let go
            Message::Previewed(of, shown) => {
                self.reading = false;
                if Some(&of) == self.previewing.as_ref() {
                    self.picture = match &shown {
                        Shown::Picture(p) => Some(handle(p)),
                        _ => None,
                    };
                    self.shown = Some(shown);
                }
            }
            // the record in view is read next, by `preview`
            Message::PreviewStopped => self.reading = false,
            Message::Zoom(zoomed) => self.zoomed = zoomed,
            Message::Cell(row, column) => {
                let pressed = Some((row, column));
                self.cell = (self.cell != pressed).then_some(pressed).flatten();
            }
            Message::CloseCell => self.cell = None,
            // the pictures of a target that is not open any more are
            // let go
            Message::Thumbs(seen, made) => {
                self.making = false;
                if seen == self.index_seen {
                    for (filed, pixels) in made {
                        self.thumbs.insert(filed, handle(&pixels));
                    }
                    // one whose result was cleared while it was made
                    // is of no card
                    self.prune_thumbs();
                }
            }
            Message::BuildOut(text) => self.building.out = text,
            Message::BuildRecords(text) => self.building.records = text,
            Message::BuildVectors(text) => self.building.vectors = text,
            Message::PickBuildRecords => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .add_filter("JSON Lines", &["jsonl", "ndjson"])
                        .add_filter("Every file", &["*"])
                        .pick_file(),
                    |h| Message::PickedBuildRecords(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedBuildRecords(path) => {
                if let Some(path) = path {
                    self.building.records = path.display().to_string();
                }
            }
            Message::PickBuildVectors => {
                return Task::perform(rfd::AsyncFileDialog::new().pick_file(), |h| {
                    Message::PickedBuildVectors(h.map(|h| h.path().to_path_buf()))
                });
            }
            Message::PickedBuildVectors(path) => {
                if let Some(path) = path {
                    self.building.vectors = path.display().to_string();
                }
            }
            Message::PickBuildOut => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .add_filter("aildb index", &["aildb"])
                        .save_file(),
                    |h| Message::PickedBuildOut(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedBuildOut(path) => {
                if let Some(path) = path {
                    self.building.out = path.display().to_string();
                }
            }
            Message::BuildDimension(text) => self.building.dimension = text,
            Message::BuildMeasure(name) => self.building.measure = name,
            Message::BuildIntegers(on) => self.building.integers = on,
            Message::BuildGroups(on) => self.building.groups = on,
            Message::RunBuild => {
                if self.busy() {
                    return Task::none();
                }
                self.status = Status::Working("building".into());
                let asked = self.building.clone();
                // the file as the form named it when the build began:
                // the field can be typed in while the build runs
                let out = PathBuf::from(asked.out.trim());
                return job(
                    move || work::build(&asked).map(|said| (out, said)),
                    Message::Built,
                );
            }
            Message::Built(done) => match done {
                Ok((out, said)) => {
                    // the file that was built is the target in use
                    let task = self.open(&out);
                    self.status = Status::Done(said);
                    return task;
                }
                Err(e) => self.status = Status::Failed(e),
            },
            Message::Copy(i) => {
                if let Some((_, text)) = self.exports().into_iter().nth(i) {
                    self.copied = Some(i);
                    return iced::clipboard::write(text);
                }
            }
        }
        Task::none()
    }

    /// How the MCP server of the target is added to each client.
    pub fn exports(&self) -> Vec<(&'static str, String)> {
        match self.target() {
            Some(_) => work::export_of(&self.served, &work::engine()),
            None => Vec::new(),
        }
    }

    /// Whether a client that is given those lines finds the command
    /// they name.
    pub fn engine_found(&self) -> bool {
        work::engine_found(&work::engine())
    }

    pub fn theme(&self) -> iced::Theme {
        theme::iced_theme(self.settings.light)
    }
}

/// The name the window gives of itself to the desktop of Linux, which
/// is the name of the desktop entry that the installer writes
/// (`aildb-desktop.desktop`): a shell finds the entry of a window by
/// it, and with the entry the icon it shows in its dock and its list
/// of windows. A window without it is shown with no icon.
pub const APPLICATION_ID: &str = "aildb-desktop";

/// The icon of the window, decoded from the embedded PNG asset, so
/// Windows and X11 show it on the title bar, taskbar and switcher.
pub fn window_icon() -> Option<iced::window::Icon> {
    const PNG: &[u8] = include_bytes!("../installer/assets/aildb.png");
    let rgba = image::load_from_memory_with_format(PNG, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    let (width, height) = rgba.dimensions();
    iced::window::icon::from_rgba(rgba.into_raw(), width, height).ok()
}

/// The settings of the window: its size, its icon, and on Linux its name.
pub fn window_settings() -> iced::window::Settings {
    iced::window::Settings {
        size: iced::Size::new(1200.0, 780.0),
        icon: window_icon(),
        #[cfg(target_os = "linux")]
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: APPLICATION_ID.to_string(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// The window opened; it returns when the window is closed.
pub fn run() -> Result<()> {
    iced::application(
        || App::new(Settings::default_path()),
        App::update,
        App::view,
    )
    .settings(theme::settings())
    .title("aildb")
    .theme(App::theme)
    .subscription(App::subscription)
    .window(window_settings())
    .run()
    .map_err(|e| {
        Error::io(
            "cannot open the window",
            std::io::Error::other(e.to_string()),
        )
    })
}
