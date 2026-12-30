use super::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::mpsc::{self, Sender};
use windows::Win32::{
    Foundation::HWND,
    System::Com::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};

pub(super) fn window(creation: &eframe::CreationContext) -> Option<isize> {
    if let RawWindowHandle::Win32(handle) = creation.window_handle().ok()?.as_raw() {
        Some(handle.hwnd.get())
    } else {
        None
    }
}

enum Event {
    Progress(f32),
    Done(bool),
    Failed,
    Clear,
}
#[derive(Default)]
pub(super) struct Desktop(Option<Sender<Event>>);
impl Desktop {
    pub fn new(handle: Option<isize>) -> Self {
        let Some(handle) = handle else {
            return Self::default();
        };
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            // The apartment and the taskbar COM interface live on this thread only.
            unsafe {
                if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
                    return;
                }
                let hwnd = HWND(handle as *mut _);
                if let Ok(taskbar) =
                    CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
                {
                    let _ = taskbar.HrInit();
                    let mut last = None;
                    let mut balloon: Option<NOTIFYICONDATAW> = None;
                    loop {
                        let event = if balloon.is_some() {
                            match receiver.recv_timeout(Duration::from_secs(10)) {
                                Ok(event) => event,
                                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                                Err(_) => {
                                    if let Some(icon) = balloon.take() {
                                        let _ = Shell_NotifyIconW(NIM_DELETE, &icon);
                                    }
                                    continue;
                                }
                            }
                        } else if let Ok(event) = receiver.recv() {
                            event
                        } else {
                            break;
                        };
                        if let Some(icon) = balloon.take() {
                            let _ = Shell_NotifyIconW(NIM_DELETE, &icon);
                        }
                        let (mode, amount) = match event {
                            Event::Progress(value) if value < 0. => (TBPF_INDETERMINATE, 0),
                            Event::Progress(value) => {
                                (TBPF_NORMAL, (value.clamp(0., 1.) * 1000.) as u64)
                            }
                            Event::Failed => (TBPF_ERROR, 1000),
                            Event::Done(notify) => {
                                if notify && GetForegroundWindow() != hwnd {
                                    let mut icon = NOTIFYICONDATAW {
                                        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                                        hWnd: hwnd,
                                        uID: 1,
                                        uFlags: NIF_ICON | NIF_INFO,
                                        hIcon: LoadIconW(None, IDI_INFORMATION).unwrap_or_default(),
                                        dwInfoFlags: NIIF_INFO,
                                        ..Default::default()
                                    };
                                    for (target, ch) in
                                        icon.szInfoTitle.iter_mut().zip("Sonora".encode_utf16())
                                    {
                                        *target = ch;
                                    }
                                    for (target, ch) in icon
                                        .szInfo
                                        .iter_mut()
                                        .zip("Обработка завершена. Файлы сохранены.".encode_utf16())
                                    {
                                        *target = ch;
                                    }
                                    if Shell_NotifyIconW(NIM_ADD, &icon).as_bool() {
                                        balloon = Some(icon);
                                    }
                                }
                                (TBPF_NOPROGRESS, 0)
                            }
                            Event::Clear => (TBPF_NOPROGRESS, 0),
                        };
                        if last == Some((mode, amount)) {
                            continue;
                        }
                        if mode == TBPF_NORMAL || mode == TBPF_ERROR {
                            let _ = taskbar.SetProgressValue(hwnd, amount, 1000);
                        }
                        if taskbar.SetProgressState(hwnd, mode).is_ok() {
                            last = Some((mode, amount));
                        }
                    }
                    if let Some(icon) = balloon {
                        let _ = Shell_NotifyIconW(NIM_DELETE, &icon);
                    }
                }
                CoUninitialize();
            }
        });
        Self(Some(sender))
    }
    pub fn watch(&self, state: &mut State) {
        if let Some(sender) = self.0.clone() {
            state.report = Some(Arc::new(move |value| {
                let _ = sender.send(Event::Progress(value));
            }));
        }
    }
    pub fn wrap(
        &self,
        state: State,
        notify: bool,
        work: impl FnOnce() -> anyhow::Result<Output> + Send + 'static,
    ) -> thread::JoinHandle<anyhow::Result<Output>> {
        let sender = self.0.clone();
        thread::spawn(move || {
            let result = work();
            if let Some(sender) = sender {
                let event = if state.stop.load(Ordering::Relaxed) {
                    Event::Clear
                } else {
                    match &result {
                        Ok(Output::Saved(_)) => Event::Done(notify),
                        Ok(Output::Batch(result)) if !result.failed.is_empty() => Event::Failed,
                        Ok(Output::Batch(_)) => Event::Done(notify),
                        Ok(Output::Playlist(_) | Output::Loaded(_)) => Event::Clear,
                        Err(_) => Event::Failed,
                    }
                };
                let _ = sender.send(event);
            }
            result
        })
    }
    pub fn clear(&self) {
        if let Some(sender) = &self.0 {
            let _ = sender.send(Event::Clear);
        }
    }
}
