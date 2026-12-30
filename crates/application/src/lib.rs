//! Casos de uso y puertos. No conoce ninguna implementación concreta.
#![forbid(unsafe_code)]

mod addons;
mod browse;
mod collections;
mod details;
mod downloads;
mod home;
mod images;
mod intros;
mod library;
mod link;
mod playback_defaults;
mod player;
pub use playback_defaults::{PlaybackDefaults, format_limit, parse_limit};
mod profiles;
mod progress;
mod search;
mod series_plan;
mod settings;
mod storage;
mod streams;
mod torrents;

pub use addons::{
    ADDON_WARNING, AddonError, AddonFile, AddonLink, AddonSource, AddonStore, Imported,
    ManageAddons,
};
pub use browse::{
    AddonCatalog, AddonCatalogSource, AddonCatalogs, AddonPage, AddonTitle, BrowseCatalog, Catalog,
    CatalogEntry, CatalogPage, CatalogProvider, DiscoverCatalog, Genre, Home,
};
pub use collections::{
    Collection, CollectionError, CollectionId, CollectionStore, ManageCollections,
};
pub use details::{MetadataError, MetadataProvider};
pub use downloads::{
    DOWNLOAD_RESERVE, Download, DownloadError, DownloadState, DownloadStatus, DownloadStore,
    DownloadedEpisode, Extras, LinkDownloader, LiveReader, ManageDownloads, NewDownload, OpenFilm,
    Progress, Received,
};
pub use home::{HomeCache, SavedHome};
pub use images::{IMAGE_CHOICES_MB, ImageCache, ImageSpace};
pub use intros::{Credits, Intro, IntroFinder, Timings};
pub use library::{LibraryError, LibraryList, LibraryStore, ManageLibrary, SavedTitle};
pub use link::{
    ConnectionMonitor, LinkProbe, MIN_SAMPLE_BYTES, SAMPLE_BYTES, SLOW_AT_OR_BELOW_MBPS,
    SpeedSample,
};
pub use player::{
    Adjustment, Aspect, AudioInfo, ExternalSubtitle, FALLBACK_ORIGIN, MediaMenu, MediaSource,
    PlaybackInfo, PlaybackState, Player, PlayerError, PreferredAudio, SubtitlePreference, Track,
    TrackPreferences, Transfer, TransferStats, VideoFrame, VideoStats, preferred_audio,
    preferred_subtitle,
};
pub use profiles::{MAX_PROFILES, ManageProfiles, ProfileError, ProfileStore};
pub use progress::{ManageProgress, ProgressEntry, ProgressError, ProgressStore};
pub use search::{
    SearchError, SearchFilter, SearchProvider, SearchRequest, SearchResponse, SearchResult,
    SearchTitles,
};
pub use series_plan::{PlannedEpisode, SeriesPlan, plan_series};
pub use settings::{
    DEFAULT_TEST_COUNT, DisplayMode, HiddenGroups, MAX_TEST_COUNT, ManageSettings, NavPlace,
    SettingsError, SettingsStore, SourcePrefs, SourceTab, VideoPath,
};
pub use storage::{
    Contents, Disk, ManageStorage, Places, Stalled, StorageError, StoragePlaces, Unwiped, Usage,
};
pub use streams::{
    AddonStreams, AddonSubtitles, Connection, FoundSubtitle, ListStreams, ReadSource, ReadSources,
    Rest, SourceProbe, StreamError, StreamProvider, StreamTarget, StreamsError, StreamsQuery,
    StreamsReport, SubtitleFinder, TabSources, language_rank, vague_spanish,
};
pub use torrents::{
    CACHE_CHOICES_GB, LanguageMemory, SourceCodes, SourceLanguages, TORRENT_WARNING, TorrentEngine,
    TorrentError, Torrents, TrackInfo, Tracks, code_languages, source_codes, track_codes,
};
