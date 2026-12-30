//! Foreground job lifecycle. The desktop adapter only receives taskbar events.
use super::{
    desktop::{Desktop, Event},
    texture, App,
};
use crate::engine::{
    batch, export, inspect, list, playlist_link, BatchResult, ExportOptions, Info, Playlist,
    Source, State,
};
use eframe::egui::Context;
use std::{
    path::PathBuf,
    sync::{atomic::Ordering, Arc},
    thread,
    time::{Duration, Instant},
};
enum Output {
    Playlist(Playlist),
    Batch(BatchResult),
    Loaded(Arc<Info>),
    Saved(Vec<PathBuf>),
}

pub(super) struct Job {
    state: State,
    started: Instant,
    worker: thread::JoinHandle<anyhow::Result<Output>>,
}
impl Job {
    fn spawn(
        desktop: &Desktop,
        notify: bool,
        message: &str,
        work: impl FnOnce(State) -> anyhow::Result<Output> + Send + 'static,
    ) -> Self {
        let mut state = State::default();
        let started = Instant::now();
        desktop.watch(&mut state);
        state.set(message, -1.);
        let desktop = desktop.clone();
        let worker_state = state.clone();
        let worker = thread::spawn(move || {
            let result = work(worker_state.clone());
            let event = if worker_state.stop.load(Ordering::Relaxed) {
                Event::Clear
            } else {
                match &result {
                    Ok(Output::Batch(batch)) if !batch.failed.is_empty() => Event::Failed,
                    Ok(Output::Saved(_) | Output::Batch(_)) => Event::Done(notify),
                    Ok(Output::Playlist(_) | Output::Loaded(_)) => Event::Clear,
                    Err(_) => Event::Failed,
                }
            };
            desktop.send(event);
            result
        });
        Self {
            state,
            started,
            worker,
        }
    }
    pub(super) fn cancel(&self) {
        self.state.stop.store(true, Ordering::Relaxed);
    }
    pub(super) fn cancelled(&self) -> bool {
        self.state.stop.load(Ordering::Relaxed)
    }
    pub(super) fn progress(&self) -> (String, f32) {
        self.state.progress_state.lock().unwrap().clone()
    }
    pub(super) fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }
}
impl App {
    pub(super) fn reset(&mut self) {
        self.desktop.clear();
        self.selection = Default::default();
        self.local = None;
        self.info = None;
        self.poster = None;
        self.quality = 0;
        self.err.clear();
        self.status = String::new();
    }
    pub(super) fn load(&mut self) {
        if self.blocked || self.job.is_some() {
            return;
        }
        let url = self.url.trim().to_owned();
        self.reset();
        match playlist_link(&url) {
            Some((link, true)) => self.selection.mixed = Some(link),
            Some((link, false)) => self.lookup(link, true),
            None => self.lookup(url, false),
        }
    }
    pub(super) fn lookup(&mut self, url: String, playlist: bool) {
        let Ok(proxy) = self.network.value() else {
            self.err = "Проверьте настройки прокси".into();
            return;
        };
        let message = if playlist {
            "Получаю список видео…"
        } else {
            "Получаю доступные форматы…"
        };
        self.job = Some(Job::spawn(
            &self.desktop,
            self.notify,
            message,
            move |state| {
                if playlist {
                    list(&url, &proxy, &state).map(Output::Playlist)
                } else {
                    inspect(&url, &proxy, true, &state).map(Output::Loaded)
                }
            },
        ));
    }
    pub(super) fn update_job(&mut self, context: &Context) {
        if let Some(job) = &self.job {
            if !job.worker.is_finished() {
                context.request_repaint_after(Duration::from_millis(125));
                return;
            }
            let job = self.job.take().unwrap();
            let cancelled = job.cancelled();
            let res = job
                .worker
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Ошибка фоновой операции")));
            if cancelled {
                self.status = "Остановлено".into();
                return;
            }
            match res {
                Ok(Output::Loaded(metadata)) => {
                    self.poster = texture(context, &metadata.poster);
                    self.info = Some(metadata);
                    self.status.clear();
                    self.restore_quality();
                }
                Ok(Output::Playlist(catalog)) => {
                    self.selection.open(catalog, self.preferred);
                    self.status.clear();
                }
                Ok(Output::Batch(result)) => {
                    self.preview = None;
                    self.status = format!(
                        "Готово видео: {}   Файлов: {}",
                        result.completed,
                        result.files.len()
                    );
                    if !result.failed.is_empty() {
                        self.err = format!(
                            "Готово: {}   Пропущено: {}\n{}",
                            result.completed,
                            result.failed.len(),
                            result.failed.join("\n")
                        );
                    }
                }
                Ok(Output::Saved(files)) => {
                    self.preview = None;
                    self.status = format!(
                        "Сохранено ({})  {}",
                        files.len(),
                        files[0].file_name().unwrap().to_string_lossy()
                    );
                }
                Err(error) => {
                    self.err = if self.network.kind > 0
                        && self.local.is_none()
                        && !self.network.password.is_empty()
                        && error.to_string().contains("://")
                    {
                        "Ошибка при обращении к сети. Проверьте прокси и доступность ссылки.".into()
                    } else {
                        error.to_string()
                    };
                    self.status = "Не удалось завершить операцию".into();
                }
            }
        }
    }
    pub(super) fn start(&mut self, parts: Vec<usize>, formats: Vec<String>, name: String) {
        self.err.clear();
        let Ok(proxy) = self.network.value() else {
            self.err = "Проверьте настройки прокси".into();
            return;
        };
        let local = self.local.clone();
        let info = self.info.clone();
        let task = ExportOptions {
            speech: self.speech,
            formats,
            name,
            folder: self.folder.clone(),
            lang: self.lang,
            model: self.model,
            translate: self.translate,
        };
        let episodes: Vec<_> = self.selection.selected().cloned().collect();
        let limit = self.selection.limit;
        self.job = Some(Job::spawn(
            &self.desktop,
            self.notify,
            "Подготовка…",
            move |state| {
                if episodes.is_empty() {
                    let source = if let Some(path) = &local {
                        Source::Local(path)
                    } else {
                        Source::Remote {
                            info: info
                                .as_deref()
                                .ok_or_else(|| anyhow::anyhow!("Получите список форматов"))?,
                            parts: &parts,
                            proxy: &proxy,
                        }
                    };
                    export(source, &task, &state).map(Output::Saved)
                } else {
                    batch(episodes, task, &proxy, limit, state).map(Output::Batch)
                }
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_jobs_do_not_inherit_cancellation_or_progress() {
        let desktop = Desktop::default();
        let first = Job::spawn(&desktop, false, "first", |_| Ok(Output::Saved(vec![])));
        first.cancel();
        let second = Job::spawn(&desktop, false, "second", |state| {
            assert!(!state.stop.load(Ordering::Relaxed));
            Ok(Output::Saved(vec![]))
        });
        assert!(first.cancelled());
        assert!(!second.cancelled());
        assert_eq!(second.progress(), ("second".into(), -1.));
        assert!(first.worker.join().unwrap().is_ok());
        assert!(second.worker.join().unwrap().is_ok());
    }
}
