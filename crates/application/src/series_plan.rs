//! Con qué fuente se descarga cada episodio de una serie (HU-144, AD-188).

use crate::{ListStreams, ReadSource, SourceProbe, StreamsReport, Torrents};
use domain::{Episode, Language, Stream, StreamSource, Title};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// Cuántas fuentes se prueban por episodio.
const TRIES: usize = 6;
/// Cuántos episodios se preparan a la vez.
const AT_ONCE: usize = 3;

/// Un episodio con la fuente que lo entrega.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedEpisode {
    /// El episodio.
    pub episode: Episode,
    /// Su fuente, que ya respondió.
    pub stream: Stream,
    /// Tamaño del vídeo, si lo dice la fuente.
    pub size: Option<u64>,
    /// La elegida dice un idioma y esta dice otro.
    pub other_language: bool,
}

/// Lo que se descargaría de una serie.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeriesPlan {
    /// Los episodios con fuente, en orden.
    pub found: Vec<PlannedEpisode>,
    /// Los que no la tienen, en orden.
    pub missing: Vec<Episode>,
}

/// Busca para cada episodio de `rest` la fuente más parecida a la de `chosen` que responda y no
/// sea HLS (CA-144.3). Sin `torrents` no usa ninguno. `each` recibe el tamaño de cada episodio
/// resuelto, o `None` si falta. Bloquea; con `stop` acaba antes y lo que quede cuenta como que
/// falta.
pub fn plan_series(
    streams: &ListStreams,
    torrents: Option<&Torrents>,
    series: &Title,
    chosen: PlannedEpisode,
    rest: &[Episode],
    stop: &AtomicBool,
    each: impl Fn(Option<u64>) + Sync,
) -> SeriesPlan {
    let like = chosen.stream.clone();
    let find = |episode: &Episode| match streams.for_episode(series, episode) {
        Ok(report) => candidates(&report, &like, torrents.is_some()),
        Err(_) => Vec::new(),
    };
    let test = |source: &StreamSource| match source {
        StreamSource::Url(url) => streams.answers(url, None).ok().map(|(_, probe)| probe),
        StreamSource::Torrent(file) => {
            let (_, size, _) = torrents?.answers(file, false, stop).ok()?;
            Some(SourceProbe {
                size: Some(size),
                hls: false,
            })
        }
    };
    plan(chosen, rest, stop, find, test, each)
}

fn plan(
    chosen: PlannedEpisode,
    rest: &[Episode],
    stop: &AtomicBool,
    find: impl Fn(&Episode) -> Vec<Stream> + Sync,
    test: impl Fn(&StreamSource) -> Option<SourceProbe> + Sync,
    each: impl Fn(Option<u64>) + Sync,
) -> SeriesPlan {
    let languages = chosen.stream.languages();
    let used = Mutex::new(vec![chosen.stream.source.clone()]);
    let taken = |source: &StreamSource, claim: bool| {
        let mut used = used.lock().unwrap_or_else(PoisonError::into_inner);
        let taken = used.iter().any(|other| same_file(other, source));
        if claim && !taken {
            used.push(source.clone());
        }
        taken
    };
    let resolve = |episode: &Episode| {
        for stream in find(episode) {
            if stop.load(Ordering::SeqCst) {
                return None;
            }
            if taken(&stream.source, false) {
                continue;
            }
            let Some(probe) = test(&stream.source).filter(|probe| !probe.hls) else {
                continue;
            };
            // Otro episodio pudo quedársela mientras se probaba.
            if taken(&stream.source, true) {
                continue;
            }
            return Some(PlannedEpisode {
                episode: episode.clone(),
                other_language: language_gap(&languages, &stream.languages()) == 2,
                stream,
                size: probe.size,
            });
        }
        None
    };
    let next = AtomicUsize::new(0);
    let solved = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(rest.len()) {
            scope.spawn(|| {
                while let Some(episode) = rest.get(next.fetch_add(1, Ordering::SeqCst)) {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    let Some(planned) = resolve(episode) else {
                        each(None);
                        continue;
                    };
                    let size = planned.size;
                    (solved.lock().unwrap_or_else(PoisonError::into_inner)).push(planned);
                    each(Some(size.unwrap_or(0)));
                }
            });
        }
    });
    let mut found = solved.into_inner().unwrap_or_else(PoisonError::into_inner);
    let missing = (rest.iter())
        .filter(|episode| !found.iter().any(|of| of.episode == **episode))
        .cloned()
        .collect();
    found.push(chosen);
    found.sort_by_key(|of| (of.episode.season, of.episode.number));
    SeriesPlan { found, missing }
}

/// Las fuentes que se prueban, de la más a la menos parecida a `like` (AD-188).
fn candidates(report: &StreamsReport, like: &Stream, engine_on: bool) -> Vec<Stream> {
    let usable = |stream: &Stream| engine_on || matches!(stream.source, StreamSource::Url(_));
    let next = report.continuation(like).filter(usable);
    let like = ReadSource::new((0, 0), like);
    let mut rest: Vec<_> = (report.streams().filter(|stream| usable(stream)))
        .map(|stream| ReadSource::new((0, 0), stream))
        .filter(|source| source.seeders != Some(0))
        .collect();
    // Estable: a igualdad queda el orden de siempre.
    rest.sort_by_key(|source| {
        let gap = language_gap(&like.audio, &source.audio);
        (gap, source.resolution.abs_diff(like.resolution))
    });
    let rest = (rest.into_iter().map(|source| source.stream))
        .filter(|stream| next.as_ref() != Some(stream))
        .collect::<Vec<_>>();
    next.into_iter().chain(rest).take(TRIES).collect()
}

/// 0 si dicen los mismos idiomas, 2 si no comparten ninguno y 1 si no se sabe o solo coinciden en
/// parte. Un español sin precisar puede ser cualquiera de sus variantes.
fn language_gap(wanted: &[Language], found: &[Language]) -> u8 {
    let either = |a: &Language, b: &Language| {
        *a == Language::Spanish && Language::SPANISH_VARIANTS.contains(b)
    };
    let shares =
        (found.iter()).any(|a| (wanted.iter()).any(|b| a == b || either(a, b) || either(b, a)));
    if wanted.len() == found.len() && wanted.iter().all(|language| found.contains(language)) {
        0
    } else if shares || wanted.is_empty() || found.is_empty() {
        1
    } else {
        2
    }
}

/// Si las dos pueden ser el mismo archivo. Sin índice, el motor elige el vídeo más grande del
/// torrent, que puede ser cualquiera.
fn same_file(a: &StreamSource, b: &StreamSource) -> bool {
    match (a, b) {
        (StreamSource::Torrent(a), StreamSource::Torrent(b)) => {
            let indexes = a.file_index.zip(b.file_index);
            a.info_hash == b.info_hash && indexes.is_none_or(|(a, b)| a == b)
        }
        (a, b) => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AddonStreams, Connection};
    use domain::TorrentFile;

    fn episode(number: u16) -> Episode {
        Episode {
            season: 1,
            number,
            name: String::new(),
            runtime_minutes: None,
            thumbnail: None,
            aired: true,
        }
    }

    fn stream(text: &str, url: &str) -> Stream {
        Stream {
            addon: "A".into(),
            name: text.into(),
            description: String::new(),
            size_bytes: None,
            file_name: None,
            binge_group: None,
            source: StreamSource::Url(url.into()),
            subtitles: vec![],
        }
    }

    fn torrent(index: Option<u32>) -> Stream {
        Stream {
            source: StreamSource::Torrent(TorrentFile {
                info_hash: "a".repeat(40),
                file_index: index,
                trackers: vec![],
            }),
            ..stream("1080p Latino", "")
        }
    }

    fn chosen(stream: Stream) -> PlannedEpisode {
        PlannedEpisode {
            episode: episode(1),
            stream,
            size: Some(10),
            other_language: false,
        }
    }

    /// CA-144.3 y CA-144.4: la primera que responde y no es HLS, y se sabe cuáles faltan.
    #[test]
    fn each_episode_takes_the_first_source_that_answers() {
        let find = |episode: &Episode| match episode.number {
            2 => vec![
                stream("1080p Latino", "muerta"),
                stream("1080p Latino", "hls"),
                stream("1080p English", "dos"),
            ],
            3 => vec![stream("1080p Latino", "tres")],
            _ => vec![],
        };
        let test = |source: &StreamSource| {
            let StreamSource::Url(url) = source else {
                return None;
            };
            (url != "muerta").then(|| SourceProbe {
                size: Some(5),
                hls: url == "hls",
            })
        };
        let told = AtomicUsize::new(0);
        let plan = plan(
            chosen(stream("1080p Latino", "uno")),
            &[episode(2), episode(3), episode(4)],
            &AtomicBool::new(false),
            find,
            test,
            |_| {
                told.fetch_add(1, Ordering::SeqCst);
            },
        );
        let found: Vec<_> = (plan.found.iter())
            .map(|of| (of.episode.number, of.size, of.other_language))
            .collect();
        let expected = [
            (1, Some(10), false),
            (2, Some(5), true),
            (3, Some(5), false),
        ];
        assert_eq!(found, expected);
        assert_eq!(plan.missing, [episode(4)]);
        assert_eq!(told.into_inner(), 3);
    }

    /// CA-144.6: un torrent sin índice daría siempre el mismo vídeo.
    #[test]
    fn two_episodes_never_take_the_same_file() {
        let probe = |_: &StreamSource| Some(SourceProbe::default());
        let stop = AtomicBool::new(false);
        let rest = [episode(2), episode(3)];
        let same = plan(
            chosen(torrent(None)),
            &rest,
            &stop,
            |_| vec![torrent(None)],
            probe,
            |_| {},
        );
        assert_eq!((same.found.len(), same.missing.len()), (1, 2));
        let pack = |of: &Episode| vec![torrent(Some(u32::from(of.number)))];
        let pack = plan(chosen(torrent(Some(1))), &rest, &stop, pack, probe, |_| {});
        assert_eq!((pack.found.len(), pack.missing.len()), (3, 0));
    }

    /// CA-144.3: primero el mismo torrent, después el idioma y después la resolución.
    /// Un «Español» a secas no es otro idioma que «Castellano» o «Latino».
    #[test]
    fn a_plain_spanish_is_not_another_language_than_its_variants() {
        use Language::{English, Spanish, SpanishLatam, SpanishSpain};
        for (a, b, gap) in [
            (Spanish, SpanishSpain, 1),
            (Spanish, SpanishLatam, 1),
            (SpanishLatam, SpanishSpain, 2),
            (Spanish, English, 2),
            (Spanish, Spanish, 0),
        ] {
            assert_eq!(language_gap(&[a], &[b]), gap, "{a:?} {b:?}");
            assert_eq!(language_gap(&[b], &[a]), gap, "{b:?} {a:?}");
        }
    }

    #[test]
    fn the_most_similar_source_goes_first() {
        let list = vec![
            stream("1080p English", "ingles"),
            stream("480p Latino", "baja"),
            stream("720p Latino", "cerca"),
            torrent(Some(2)),
        ];
        let report = StreamsReport {
            addons: vec![AddonStreams {
                addon: "A".into(),
                result: Ok(list.clone()),
            }],
            installed: 1,
            connection: Connection::Stable,
            mbps: None,
        };
        let order = candidates(&report, &torrent(Some(1)), true);
        let expected = [&list[3], &list[2], &list[1], &list[0]];
        assert_eq!(order.iter().collect::<Vec<_>>(), expected);
        assert_eq!(candidates(&report, &torrent(Some(1)), false).len(), 3);
    }
}
